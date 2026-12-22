use crate::vfs::SourceTree;
use anyhow::{Context, Result};
use retubed_compile::compile::{self, CscError, ResolvedRef};
use retubed_core::config::AssembliesDesc;
use retubed_core::util::{copy_dir_recursive, empty_dir};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex};
use std::thread;
use std::time::SystemTime;

/// `(file, line_1based, col_1based, code, message)`.
pub type Diag = (String, usize, usize, String, String);

/// Result of compiling one assembly in a guided pass: `(asm, rc, diags, fallback_deps)`.
pub type PassAsmResult = (String, i32, Vec<Diag>, Vec<String>);

pub trait GateBackend: Send {
    fn order(&self) -> &[String];
    fn run_pass(&mut self, tree: &mut SourceTree, pass_name: &str) -> Result<Vec<PassAsmResult>>;
}

/// Callback-based mock compile gate for unit tests and cross-language parity tests.
pub struct MockGate {
    order: Vec<String>,
    #[allow(clippy::type_complexity)]
    cb: Box<dyn FnMut(&SourceTree, &str, &str) -> (i32, Vec<Diag>) + Send>,
}

impl MockGate {
    pub fn new<F>(order: Vec<String>, cb: F) -> Self
    where
        F: FnMut(&SourceTree, &str, &str) -> (i32, Vec<Diag>) + Send + 'static,
    {
        Self {
            order,
            cb: Box::new(cb),
        }
    }
}

impl GateBackend for MockGate {
    fn order(&self) -> &[String] {
        &self.order
    }

    fn run_pass(&mut self, tree: &mut SourceTree, pass_name: &str) -> Result<Vec<PassAsmResult>> {
        let mut results = Vec::with_capacity(self.order.len());
        for asm in &self.order {
            let (rc, diags) = (self.cb)(tree, pass_name, asm);
            results.push((asm.clone(), rc, diags, Vec::new()));
        }
        Ok(results)
    }
}

#[derive(Debug, Clone)]
pub struct GateStats {
    pub compiled: usize,
    pub cached: usize,
}

#[derive(Serialize, Deserialize)]
struct CacheRecord {
    rc: i32,
    errs: Vec<Vec<String>>,
    out: String,
    dll: bool,
}

type CscRunner = Arc<dyn Fn(&Path, &Path, &Path, &Path) -> Result<(i32, Vec<CscError>)> + Send + Sync>;

struct Semaphore {
    permits: Mutex<usize>,
    cv: Condvar,
}

impl Semaphore {
    fn new(n: usize) -> Self {
        Self {
            permits: Mutex::new(n.max(1)),
            cv: Condvar::new(),
        }
    }
    fn acquire(&self) {
        let mut g = self.permits.lock().unwrap();
        while *g == 0 {
            g = self.cv.wait(g).unwrap();
        }
        *g -= 1;
    }
    fn release(&self) {
        let mut g = self.permits.lock().unwrap();
        *g += 1;
        self.cv.notify_one();
    }
}

/// Persistent editor-free compile gate matching `recomp/recomplib/ugate_shim.py`,
/// sharing the same on-disk `<tmp>/gc/<key>` cache format and keeping an in-memory
/// DLL hash memo across all 11 compiler-guided patches.
pub struct RoslynGate {
    order: Vec<String>,
    desc: AssembliesDesc,
    csc: PathBuf,
    player: PathBuf,
    fallback_dir: PathBuf,
    extra_refs: Vec<PathBuf>,
    core_dirs: Vec<PathBuf>,
    gen_entities: Option<PathBuf>,
    gen_unity: Option<PathBuf>,
    tmp_root: PathBuf,
    cache_dir: PathBuf,
    cache_on: bool,
    jobs: usize,
    dll_hashes: Arc<Mutex<HashMap<(PathBuf, u64, Option<SystemTime>), String>>>,
    stats: Arc<Mutex<GateStats>>,
    csc_runner: CscRunner,
}

impl RoslynGate {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        order: Vec<String>,
        desc: AssembliesDesc,
        csc: PathBuf,
        player: PathBuf,
        fallback_dir: PathBuf,
        extra_refs: Vec<PathBuf>,
        core_dirs: Vec<PathBuf>,
        gen_entities: Option<PathBuf>,
        gen_unity: Option<PathBuf>,
        tmp_root: PathBuf,
        cache_on: bool,
        jobs: usize,
    ) -> Self {
        let mut all_extra = extra_refs;
        if !fallback_dir.as_os_str().is_empty() {
            all_extra.push(fallback_dir.clone());
        }
        let cache_dir = tmp_root.join("gc");
        Self {
            order,
            desc,
            csc,
            player,
            fallback_dir,
            extra_refs: all_extra,
            core_dirs,
            gen_entities,
            gen_unity,
            tmp_root,
            cache_dir,
            cache_on,
            jobs: jobs.max(1),
            dll_hashes: Arc::new(Mutex::new(HashMap::new())),
            stats: Arc::new(Mutex::new(GateStats {
                compiled: 0,
                cached: 0,
            })),
            csc_runner: Arc::new(compile::run_csc),
        }
    }

    pub fn from_env(
        env: &BTreeMap<String, String>,
        desc: AssembliesDesc,
        default_order: &[String],
    ) -> Option<Self> {
        let csc = env.get("RECOMP_CSC").filter(|s| !s.is_empty())?;
        let player = env.get("RECOMP_PLAYER").filter(|s| !s.is_empty())?;
        let fallback = env
            .get("RECOMP_FALLBACK")
            .cloned()
            .unwrap_or_default();
        let sep = if cfg!(windows) { ';' } else { ':' };
        let extra_refs: Vec<PathBuf> = env
            .get("RECOMP_EXTRA_REFS")
            .map(|s| {
                s.split(sep)
                    .filter(|p| !p.is_empty())
                    .map(PathBuf::from)
                    .collect()
            })
            .unwrap_or_default();
        let core_dirs: Vec<PathBuf> = env
            .get("RECOMP_CORE_REFS")
            .map(|s| {
                s.split(sep)
                    .filter(|p| !p.is_empty())
                    .map(PathBuf::from)
                    .collect()
            })
            .unwrap_or_default();
        let gen_entities = env
            .get("RECOMP_GEN_ENTITIES")
            .filter(|s| !s.is_empty())
            .map(PathBuf::from);
        let gen_unity = env
            .get("RECOMP_GEN_UNITY")
            .filter(|s| !s.is_empty())
            .map(PathBuf::from);
        let order: Vec<String> = match env.get("RECOMP_GUIDED_ORDER").filter(|s| !s.is_empty()) {
            Some(s) => s.split(',').map(str::to_string).collect(),
            None => default_order.to_vec(),
        };
        let cache_on = env
            .get("RECOMP_GATE_CACHE")
            .map(|v| v != "0")
            .unwrap_or(true);
        let jobs = env
            .get("RECOMP_GATE_JOBS")
            .and_then(|s| s.parse::<usize>().ok())
            .filter(|&n| n > 0)
            .unwrap_or_else(|| thread::available_parallelism().map(|n| n.get()).unwrap_or(2));
        let tmp_root = env
            .get("TMP")
            .or_else(|| env.get("TEMP"))
            .or_else(|| env.get("TMPDIR"))
            .map(PathBuf::from)
            .unwrap_or_else(std::env::temp_dir);

        Some(Self::new(
            order,
            desc,
            PathBuf::from(csc),
            PathBuf::from(player),
            PathBuf::from(fallback),
            extra_refs,
            core_dirs,
            gen_entities,
            gen_unity,
            tmp_root,
            cache_on,
            jobs,
        ))
    }

    pub fn stats(&self) -> GateStats {
        self.stats.lock().unwrap().clone()
    }

    pub fn set_cache_on(&mut self, on: bool) {
        self.cache_on = on;
    }

    #[cfg(test)]
    fn with_runner<F>(mut self, f: F) -> Self
    where
        F: Fn(&Path, &Path, &Path, &Path) -> Result<(i32, Vec<CscError>)> + Send + Sync + 'static,
    {
        self.csc_runner = Arc::new(f);
        self
    }

    fn sha_file_cached(&self, path: &Path, use_memo: bool) -> String {
        let meta = match fs::metadata(path) {
            Ok(m) => m,
            Err(_) => return "absent".to_string(),
        };
        let key = (path.to_path_buf(), meta.len(), meta.modified().ok());
        if use_memo {
            if let Some(h) = self.dll_hashes.lock().unwrap().get(&key) {
                return h.clone();
            }
        }
        let mut f = match File::open(path) {
            Ok(f) => f,
            Err(_) => return "absent".to_string(),
        };
        let mut hasher = Sha256::new();
        let mut buf = vec![0u8; 64 * 1024];
        loop {
            match f.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => hasher.update(&buf[..n]),
                Err(_) => return "absent".to_string(),
            }
        }
        let h = hex::encode(hasher.finalize());
        if use_memo {
            self.dll_hashes.lock().unwrap().insert(key, h.clone());
        }
        h
    }

    fn compute_key(
        &self,
        out_str: &str,
        rsp_text: &str,
        src_hashes: &[String],
        refs: &[ResolvedRef],
    ) -> String {
        let mut h = Sha256::new();
        h.update(rsp_text.replace(out_str, "<out>").as_bytes());
        h.update(self.csc.to_string_lossy().as_bytes());
        for sh in src_hashes {
            h.update(sh.as_bytes());
        }
        for r in refs {
            if let Some(ref p) = r.path {
                let rh = self.sha_file_cached(p, true);
                h.update(rh.as_bytes());
            }
        }
        hex::encode(h.finalize())[..24].to_string()
    }

    fn restore_slot(&self, slot: &Path, asm: &str, out: &Path, gen_dir: &Path) -> Option<(i32, Vec<CscError>)> {
        let rec_bytes = fs::read_to_string(slot.join("result.json")).ok()?;
        let rec: CacheRecord = serde_json::from_str(&rec_bytes).ok()?;
        let dll = out.join(format!("{asm}.dll"));
        let log = out.join(format!("{asm}.log"));
        if rec.dll {
            let want = fs::read(slot.join("dll")).ok()?;
            let have = fs::read(&dll).ok();
            if have.as_deref() != Some(want.as_slice()) {
                let part = out.join(format!("{asm}.dll.{:?}.part", thread::current().id()));
                fs::write(&part, &want).ok()?;
                fs::rename(&part, &dll).ok()?;
            }
        } else if dll.exists() {
            let _ = fs::remove_file(&dll);
        }
        let out_str = out.to_string_lossy();
        let text = fs::read_to_string(slot.join("log")).ok()?;
        fs::write(&log, text.replace(&rec.out, &out_str)).ok()?;
        let _ = fs::remove_dir_all(gen_dir);
        let gslot = slot.join("g");
        if gslot.is_dir() {
            copy_dir_recursive(&gslot, gen_dir).ok()?;
        } else {
            fs::create_dir_all(gen_dir).ok()?;
        }
        let mut errs: Vec<CscError> = rec
            .errs
            .into_iter()
            .filter_map(|e| {
                if e.len() == 5 {
                    Some((
                        e[0].replace(&rec.out, &out_str),
                        e[1].replace(&rec.out, &out_str),
                        e[2].replace(&rec.out, &out_str),
                        e[3].replace(&rec.out, &out_str),
                        e[4].replace(&rec.out, &out_str),
                    ))
                } else {
                    None
                }
            })
            .collect();
        errs.sort();
        Some((rec.rc, errs))
    }

    fn store_slot(&self, slot: &Path, asm: &str, out: &Path, gen_dir: &Path, rc: i32, errs: &[CscError]) {
        let tmp = slot.with_file_name(format!(
            "{}.{}.{:?}",
            slot.file_name().unwrap_or_default().to_string_lossy(),
            std::process::id(),
            thread::current().id()
        ));
        let _ = fs::remove_dir_all(&tmp);
        let res = (|| -> Result<()> {
            fs::create_dir_all(&tmp)?;
            let dll = out.join(format!("{asm}.dll"));
            let has = dll.is_file();
            if has {
                fs::copy(&dll, tmp.join("dll"))?;
            }
            fs::copy(out.join(format!("{asm}.log")), tmp.join("log"))?;
            if gen_dir.is_dir() && fs::read_dir(gen_dir)?.next().is_some() {
                copy_dir_recursive(gen_dir, &tmp.join("g"))?;
            }
            let rec = CacheRecord {
                rc,
                errs: errs
                    .iter()
                    .map(|e| vec![e.0.clone(), e.1.clone(), e.2.clone(), e.3.clone(), e.4.clone()])
                    .collect(),
                out: out.to_string_lossy().into_owned(),
                dll: has,
            };
            fs::write(tmp.join("result.json"), serde_json::to_string(&rec)?)?;
            if let Some(p) = slot.parent() {
                fs::create_dir_all(p)?;
            }
            fs::rename(&tmp, slot)?;
            Ok(())
        })();
        if res.is_err() {
            let _ = fs::remove_dir_all(&tmp);
        }
    }
}

fn parse_diags(errs: Vec<CscError>) -> Vec<Diag> {
    errs.into_iter()
        .map(|(f, ln, col, code, msg)| {
            (
                f,
                ln.parse::<usize>().unwrap_or(0),
                col.parse::<usize>().unwrap_or(0),
                code,
                msg,
            )
        })
        .collect()
}

impl GateBackend for RoslynGate {
    fn order(&self) -> &[String] {
        &self.order
    }

    fn run_pass(&mut self, tree: &mut SourceTree, pass_name: &str) -> Result<Vec<PassAsmResult>> {
        if tree.has_dirty() {
            tree.flush_dirty()?;
        }
        let out = self.tmp_root.join(pass_name);
        empty_dir(&out)?;
        let out_str = out.to_string_lossy().into_owned();
        let src_root = tree.root.clone();

        // Snapshot source lists and in-memory SHA-256 hashes per assembly once for the whole pass.
        let mut asm_srcs: BTreeMap<String, Vec<PathBuf>> = BTreeMap::new();
        let mut asm_hashes: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for asm in &self.order {
            let srcs = compile::sources(&src_root, asm);
            let hashes: Vec<String> = srcs
                .iter()
                .map(|p| {
                    if let Some(rel) = tree.abs_to_rel(p) {
                        if let Some(txt) = tree.get(&rel) {
                            let mut h = Sha256::new();
                            h.update(txt.as_bytes());
                            return hex::encode(h.finalize());
                        }
                    }
                    self.sha_file_cached(p, false)
                })
                .collect();
            asm_srcs.insert(asm.clone(), srcs);
            asm_hashes.insert(asm.clone(), hashes);
        }

        let by_name: BTreeMap<String, _> = self
            .desc
            .assemblies
            .iter()
            .map(|a| (a.name.clone(), a.clone()))
            .collect();
        let order_set: BTreeSet<String> = self.order.iter().cloned().collect();

        let state: Arc<(Mutex<BTreeMap<String, bool>>, Condvar)> =
            Arc::new((Mutex::new(BTreeMap::new()), Condvar::new()));
        let sem = Arc::new(Semaphore::new(self.jobs));

        let gate_ref = &*self;
        let out_ref = &out;
        let out_str_ref = out_str.as_str();
        let by_name_ref = &by_name;
        let order_set_ref = &order_set;
        let asm_srcs_ref = &asm_srcs;
        let asm_hashes_ref = &asm_hashes;

        let results: Vec<Result<PassAsmResult>> = thread::scope(|s| {
            let mut handles = Vec::with_capacity(self.order.len());
            for (idx, asm) in self.order.iter().enumerate() {
                let entry = by_name_ref.get(asm).cloned();
                let deps: Vec<String> = entry
                    .as_ref()
                    .map(|e| {
                        e.references
                            .iter()
                            .filter(|d| self.order[..idx].contains(*d) && *d != asm)
                            .cloned()
                            .collect()
                    })
                    .unwrap_or_default();
                let state = Arc::clone(&state);
                let sem = Arc::clone(&sem);
                let asm_name = asm.clone();

                handles.push(s.spawn(move || -> Result<PassAsmResult> {
                    // Wait for upstream guided assemblies.
                    let ok_deps: BTreeSet<String> = {
                        let (lock, cv) = &*state;
                        let mut st = lock.lock().unwrap();
                        loop {
                            if deps.iter().all(|d| st.contains_key(d)) {
                                break deps
                                    .iter()
                                    .filter(|d| st.get(*d).copied().unwrap_or(false))
                                    .cloned()
                                    .collect();
                            }
                            st = cv.wait(st).unwrap();
                        }
                    };

                    let res = (|| -> Result<PassAsmResult> {
                        let entry = entry
                            .with_context(|| format!("assembly {asm_name} missing from assemblies.json"))?;
                        let srcs = &asm_srcs_ref[&asm_name];
                        if srcs.len() < 2 {
                            return Ok((
                                asm_name.clone(),
                                1,
                                vec![(
                                    "(sources)".to_string(),
                                    0,
                                    0,
                                    "FAIL".to_string(),
                                    format!("no source files under port/src/{asm_name}"),
                                )],
                                Vec::new(),
                            ));
                        }
                        let mut compiled_map = BTreeMap::new();
                        let mut fallback = Vec::new();
                        for dep in &entry.references {
                            if order_set_ref.contains(dep) && dep != &asm_name {
                                if ok_deps.contains(dep) {
                                    compiled_map.insert(dep.clone(), out_ref.join(format!("{dep}.dll")));
                                } else {
                                    compiled_map.insert(
                                        dep.clone(),
                                        gate_ref.fallback_dir.join(format!("{dep}.dll")),
                                    );
                                    fallback.push(dep.clone());
                                }
                            }
                        }
                        let refs = compile::resolve_refs(
                            &entry,
                            &compiled_map,
                            &gate_ref.extra_refs,
                            &gate_ref.player,
                            &gate_ref.core_dirs,
                        );
                        let gen_dir = out_ref.join("generated").join(&asm_name);
                        let extra_opts = vec![format!("-generatedfilesout:\"{}\"", gen_dir.display())];
                        let src_strings: Vec<String> =
                            srcs.iter().map(|p| p.to_string_lossy().into_owned()).collect();
                        let out_dll = out_ref.join(format!("{asm_name}.dll"));
                        let analyzers = compile::analyzers(
                            &entry,
                            gate_ref.gen_entities.as_deref(),
                            gate_ref.gen_unity.as_deref(),
                        );
                        let rsp_text = compile::response_file(
                            &gate_ref.desc,
                            &entry,
                            &src_strings,
                            &out_dll,
                            &refs,
                            &analyzers,
                            &extra_opts,
                        );
                        let rsp_path = out_ref.join(format!("{asm_name}.rsp"));
                        fs::write(&rsp_path, &rsp_text)?;

                        let slot = if gate_ref.cache_on {
                            let key = gate_ref.compute_key(
                                out_str_ref,
                                &rsp_text,
                                &asm_hashes_ref[&asm_name],
                                &refs,
                            );
                            Some(gate_ref.cache_dir.join(key))
                        } else {
                            None
                        };

                        sem.acquire();
                        let compile_out = (|| -> Result<(i32, Vec<CscError>)> {
                            if let Some(ref sl) = slot {
                                if sl.is_dir() {
                                    if let Some(got) = gate_ref.restore_slot(sl, &asm_name, out_ref, &gen_dir) {
                                        gate_ref.stats.lock().unwrap().cached += 1;
                                        return Ok(got);
                                    }
                                }
                            }
                            let _ = fs::remove_dir_all(&gen_dir);
                            fs::create_dir_all(&gen_dir)?;
                            let log_path = out_ref.join(format!("{asm_name}.log"));
                            let (rc, errs) = (gate_ref.csc_runner)(&gate_ref.csc, &rsp_path, &log_path, out_ref)?;
                            gate_ref.stats.lock().unwrap().compiled += 1;
                            if let Some(ref sl) = slot {
                                if !sl.is_dir() {
                                    gate_ref.store_slot(sl, &asm_name, out_ref, &gen_dir, rc, &errs);
                                }
                            }
                            Ok((rc, errs))
                        })();
                        sem.release();

                        let (rc, errs) = compile_out?;
                        Ok((asm_name.clone(), rc, parse_diags(errs), fallback))
                    })();

                    let ok = matches!(&res, Ok((_, 0, diags, _)) if diags.is_empty());
                    let (lock, cv) = &*state;
                    lock.lock().unwrap().insert(asm_name, ok);
                    cv.notify_all();
                    res
                }));
            }
            handles.into_iter().map(|h| h.join().unwrap()).collect()
        });

        results.into_iter().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use tempfile::tempdir;

    fn make_fake_gate(root: &Path, tmp: &Path, calls: Arc<Mutex<Vec<String>>>) -> RoslynGate {
        let desc = AssembliesDesc {
            about: None,
            unity: None,
            defines: vec![],
            options: vec![],
            assemblies: vec![
                retubed_core::config::AssemblyEntry {
                    name: "DOTween".into(),
                    generators: vec![],
                    references: vec![],
                    dir: None,
                    repo_dir: None,
                    defines_add: vec![],
                    defines_remove: vec![],
                    options_add: vec![],
                    options_remove: vec![],
                },
                retubed_core::config::AssemblyEntry {
                    name: "DOTween.Modules".into(),
                    generators: vec![],
                    references: vec!["DOTween".into()],
                    dir: None,
                    repo_dir: None,
                    defines_add: vec![],
                    defines_remove: vec![],
                    options_add: vec![],
                    options_remove: vec![],
                },
            ],
        };
        let refs = root.join("refs");
        fs::create_dir_all(&refs).unwrap();
        for a in ["DOTween", "DOTween.Modules"] {
            fs::write(refs.join(format!("{a}.dll")), format!("rebuilt {a}")).unwrap();
        }
        let seq = Arc::new(AtomicUsize::new(0));
        RoslynGate::new(
            vec!["DOTween".into(), "DOTween.Modules".into()],
            desc,
            PathBuf::from("csc.dll"),
            refs.clone(),
            refs,
            vec![],
            vec![],
            None,
            None,
            tmp.to_path_buf(),
            true,
            2,
        )
        .with_runner(move |_csc, rsp, log, cwd| {
            let _ = seq.fetch_add(1, Ordering::Relaxed);
            let text = fs::read_to_string(rsp)?;
            let out_dll = text
                .lines()
                .find_map(|l| l.strip_prefix("-out:\"").and_then(|r| r.strip_suffix('"')))
                .unwrap();
            let bn = Path::new(out_dll).file_name().unwrap().to_string_lossy().into_owned();
            calls.lock().unwrap().push(bn.clone());
            let mut h = Sha256::new();
            let mut errs = Vec::new();
            for line in text.lines() {
                if let Some(rp) = line.strip_prefix("-r:\"").and_then(|r| r.strip_suffix('"')) {
                    h.update(fs::read(rp)?);
                } else if line.starts_with('"') && line.ends_with(".cs\"") {
                    let p = &line[1..line.len() - 1];
                    let path = if Path::new(p).is_absolute() {
                        PathBuf::from(p)
                    } else {
                        cwd.join(p)
                    };
                    let src = fs::read_to_string(&path)?;
                    h.update(src.as_bytes());
                    if src.contains("ERROR") {
                        errs.push((
                            path.to_string_lossy().into_owned(),
                            "1".into(),
                            "1".into(),
                            "CS0001".into(),
                            "made-up error".into(),
                        ));
                    }
                }
            }
            let mut log_s = String::new();
            for e in &errs {
                log_s.push_str(&format!("{}({},{}): error {}: {}\n", e.0, e.1, e.2, e.3, e.4));
            }
            log_s.push_str(&format!("out {out_dll}\n"));
            fs::write(log, log_s)?;
            if errs.is_empty() {
                fs::write(out_dll, h.finalize())?;
                Ok((0, vec![]))
            } else {
                Ok((1, errs))
            }
        })
    }

    #[test]
    fn gate_cache_hits_and_invalidates_properly() {
        let td = tempdir().unwrap();
        let src = td.path().join("src");
        let tmp = td.path().join("tmp");
        for asm in ["DOTween", "DOTween.Modules"] {
            let d = src.join(asm);
            fs::create_dir_all(&d).unwrap();
            fs::write(d.join("A.cs"), format!("class A_{} {{}}", asm.replace('.', "_"))).unwrap();
            fs::write(d.join("B.cs"), "class B {}").unwrap();
        }
        let calls = Arc::new(Mutex::new(Vec::new()));
        let mut gate = make_fake_gate(td.path(), &tmp, Arc::clone(&calls));
        let mut tree = SourceTree::load_from_disk(&src).unwrap();

        let r1 = gate.run_pass(&mut tree, "port001_gate").unwrap();
        assert_eq!(calls.lock().unwrap().len(), 2);

        let r2 = gate.run_pass(&mut tree, "port002_gate").unwrap();
        assert_eq!(calls.lock().unwrap().len(), 2, "second pass must hit cache");
        assert_eq!(r1, r2);

        // Editing dependency invalidates both dependency and dependent.
        tree.set("DOTween/B.cs", "class B { int changed; }".into());
        gate.run_pass(&mut tree, "port003_gate").unwrap();
        assert_eq!(calls.lock().unwrap().len(), 4);

        // Editing only leaf invalidates only leaf.
        tree.set("DOTween.Modules/B.cs", "class B { int leaf; }".into());
        gate.run_pass(&mut tree, "port004_gate").unwrap();
        let last = calls.lock().unwrap()[4..].to_vec();
        assert_eq!(last, vec!["DOTween.Modules.dll"]);

        // Error caching & fallback reporting.
        tree.set("DOTween/B.cs", "ERROR".into());
        let re1 = gate.run_pass(&mut tree, "port005_gate").unwrap();
        assert_eq!(re1[0].1, 1);
        assert_eq!(re1[1].3, vec!["DOTween".to_string()]);
        let re2 = gate.run_pass(&mut tree, "port006_gate").unwrap();
        assert_eq!(re1, re2);
        assert_eq!(calls.lock().unwrap().len(), 7);

        // Cache off compiles every time.
        gate.set_cache_on(false);
        gate.run_pass(&mut tree, "port007_gate").unwrap();
        assert_eq!(calls.lock().unwrap().len(), 9);
    }
}
