use anyhow::{bail, Context, Result};
use regex::Regex;
use retubed_core::config::{AssembliesDesc, AssemblyEntry};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Condvar, LazyLock, Mutex};
use std::thread;
use std::time::Instant;
use walkdir::WalkDir;

static ERR_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(.+?)\((\d+),(\d+)\): error ([A-Z]+\d+): (.*)$").unwrap());

const CORE_REFS: &[&str] = &["mscorlib", "netstandard", "System", "System.Core"];

const GEN_UNITY: &[&str] = &[
    "Unity.Properties.SourceGenerator.dll",
    "Unity.SourceGenerators.dll",
    "Unity.UIToolkit.SourceGenerator.dll",
];
const GEN_ENTITIES: &[&str] = &[
    "AspectGenerator.dll",
    "Common.dll",
    "JobEntityGenerator.dll",
    "SystemGenerator.Common.dll",
    "SystemGenerator.dll",
    "SystemGenerator.EntityQueryBulkOperations.dll",
    "SystemGenerator.LambdaJobs.dll",
    "SystemGenerator.SystemAPI.dll",
    "SystemGenerator.SystemAPI.Query.dll",
    "SystemGenerator.SystemAPI.QueryBuilder.dll",
    "Unity.Entities.Analyzer.CodeFixes.dll",
    "Unity.Entities.Analyzer.dll",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedRef {
    pub name: String,
    pub path: Option<PathBuf>,
    pub origin: &'static str, // "compiled" | "extra" | "core" | "player" | "facade" | "missing"
}

#[derive(Debug, Clone, Serialize)]
pub struct CompileResult {
    pub rc: i32,
    pub errors: usize,
    pub seconds: f64,
    pub sources: usize,
    pub missing_refs: Vec<String>,
}

pub fn unity_generated(path: &str) -> bool {
    let norm = path.replace('\\', "/");
    let fname = norm.rsplit('/').next().unwrap_or(&norm);
    fname == "UnitySourceGeneratedAssemblyMonoScriptTypes_v1.cs"
        || fname.starts_with("__UnmanagedPostProcessorOutput__")
        || fname.starts_with("__JobReflectionRegistrationOutput__")
        || (fname == "AssemblyTypeRegistry.cs"
            && norm.ends_with("Unity/Entities/CodeGeneratedRegistry/AssemblyTypeRegistry.cs"))
}

pub fn sources(tree: &Path, asm: &str) -> Vec<PathBuf> {
    let root = if asm.is_empty() {
        tree.to_path_buf()
    } else {
        tree.join(asm)
    };
    if !root.is_dir() {
        return Vec::new();
    }
    let mut res = Vec::new();
    for entry in WalkDir::new(&root).into_iter().filter_map(|e| e.ok()) {
        if !entry.file_type().is_file() {
            continue;
        }
        let fname = entry.file_name().to_string_lossy();
        if !fname.ends_with(".cs") {
            continue;
        }
        let p = entry.into_path();
        if !unity_generated(&p.to_string_lossy()) {
            res.push(p);
        }
    }
    res.sort_by_key(|p| {
        p.strip_prefix(&root)
            .unwrap_or(p)
            .to_string_lossy()
            .replace('\\', "/")
            .to_uppercase()
    });
    res
}

pub fn is_facade(name: &str) -> bool {
    name.starts_with("System.")
        || name.starts_with("Microsoft.Win32.")
        || matches!(name, "System" | "mscorlib" | "netstandard")
}

pub fn resolve_refs(
    entry: &AssemblyEntry,
    compiled: &BTreeMap<String, PathBuf>,
    extra_dirs: &[PathBuf],
    player: &Path,
    core_dirs: &[PathBuf],
) -> Vec<ResolvedRef> {
    let first: &[&str] = if core_dirs.is_empty() {
        CORE_REFS
    } else {
        &["netstandard"]
    };
    let mut out = Vec::new();
    let mut seen = BTreeSet::new();
    for n in first
        .iter()
        .copied()
        .chain(entry.references.iter().map(String::as_str))
    {
        if n == entry.name || !seen.insert(n.to_string()) {
            continue;
        }
        if let Some(p) = compiled.get(n) {
            out.push(ResolvedRef {
                name: n.to_string(),
                path: Some(p.clone()),
                origin: "compiled",
            });
            continue;
        }
        let dll_name = format!("{n}.dll");
        if let Some(p) = extra_dirs.iter().map(|d| d.join(&dll_name)).find(|p| p.is_file()) {
            out.push(ResolvedRef {
                name: n.to_string(),
                path: Some(p),
                origin: "extra",
            });
            continue;
        }
        if let Some(p) = core_dirs.iter().map(|d| d.join(&dll_name)).find(|p| p.is_file()) {
            out.push(ResolvedRef {
                name: n.to_string(),
                path: Some(p),
                origin: "core",
            });
            continue;
        }
        let pp = player.join(&dll_name);
        if pp.is_file() {
            out.push(ResolvedRef {
                name: n.to_string(),
                path: Some(pp),
                origin: "player",
            });
            continue;
        }
        out.push(ResolvedRef {
            name: n.to_string(),
            path: None,
            origin: if is_facade(n) { "facade" } else { "missing" },
        });
    }
    out
}

pub fn analyzers(
    entry: &AssemblyEntry,
    gen_entities: Option<&Path>,
    gen_unity: Option<&Path>,
) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for g in &entry.generators {
        let (dir_opt, files) = match g.as_str() {
            "entities" => (gen_entities, GEN_ENTITIES),
            "unity" => (gen_unity, GEN_UNITY),
            _ => continue,
        };
        let Some(d) = dir_opt else { continue };
        for f in files {
            let p = d.join(f);
            if p.is_file() {
                out.push(p);
            }
        }
    }
    out
}

pub fn response_file(
    desc: &AssembliesDesc,
    entry: &AssemblyEntry,
    srcs: &[String],
    out_dll: &Path,
    refs: &[ResolvedRef],
    analyzer_paths: &[PathBuf],
    extra_options: &[String],
) -> String {
    let defines: Vec<&str> = desc
        .defines
        .iter()
        .map(String::as_str)
        .filter(|d| !entry.defines_remove.iter().any(|r| r == d))
        .chain(entry.defines_add.iter().map(String::as_str))
        .collect();
    let options: Vec<&str> = desc
        .options
        .iter()
        .map(String::as_str)
        .filter(|o| !entry.options_remove.iter().any(|r| r == o))
        .chain(entry.options_add.iter().map(String::as_str))
        .collect();

    let mut lines = vec![
        "-target:library".to_string(),
        format!("-out:\"{}\"", out_dll.display()),
        "-nostdlib+".to_string(),
    ];
    for d in defines {
        lines.push(format!("-define:{d}"));
    }
    for r in refs {
        if let Some(p) = &r.path {
            lines.push(format!("-r:\"{}\"", p.display()));
        }
    }
    for a in analyzer_paths {
        lines.push(format!("-analyzer:\"{}\"", a.display()));
    }
    for o in options {
        lines.push(o.to_string());
    }
    for eo in extra_options {
        lines.push(eo.clone());
    }
    for s in srcs {
        lines.push(format!("\"{s}\""));
    }
    lines.join("\n") + "\n"
}

pub type CscError = (String, String, String, String, String);

pub fn run_csc(csc: &Path, rsp_path: &Path, log_path: &Path, cwd: &Path) -> Result<(i32, Vec<CscError>)> {
    let out = Command::new("dotnet")
        .arg(csc)
        .arg("-noconfig")
        .arg(format!("@{}", rsp_path.display()))
        .current_dir(cwd)
        .output()
        .with_context(|| format!("run dotnet csc on {}", rsp_path.display()))?;
    let mut combined = out.stdout;
    combined.extend_from_slice(&out.stderr);
    let text = String::from_utf8_lossy(&combined);
    fs::write(log_path, text.as_bytes())?;

    let mut errs = BTreeSet::new();
    for line in text.lines() {
        if let Some(c) = ERR_RE.captures(line.trim()) {
            errs.insert((
                c[1].to_string(),
                c[2].to_string(),
                c[3].to_string(),
                c[4].to_string(),
                c[5].to_string(),
            ));
        }
    }
    let rc = out.status.code().unwrap_or(1);
    if rc != 0 && errs.is_empty() {
        errs.insert((
            "(compiler)".to_string(),
            "0".to_string(),
            "0".to_string(),
            "FAIL".to_string(),
            format!("csc exit {rc} without CS errors - see {}", log_path.display()),
        ));
    }
    Ok((rc, errs.into_iter().collect()))
}

struct Semaphore {
    state: Mutex<usize>,
    cv: Condvar,
}

impl Semaphore {
    fn new(permits: usize) -> Self {
        Self {
            state: Mutex::new(permits),
            cv: Condvar::new(),
        }
    }

    fn acquire(&self) {
        let mut g = self.state.lock().unwrap();
        while *g == 0 {
            g = self.cv.wait(g).unwrap();
        }
        *g -= 1;
    }

    fn release(&self) {
        let mut g = self.state.lock().unwrap();
        *g += 1;
        self.cv.notify_one();
    }
}

struct DagState {
    done: BTreeMap<String, Option<PathBuf>>,
    results: BTreeMap<String, CompileResult>,
    failed: bool,
}

#[allow(clippy::too_many_arguments)]
pub fn compile_tree(
    tree: &Path,
    outd: &Path,
    csc: &Path,
    player: &Path,
    extra_dirs: &[PathBuf],
    gen_entities: Option<&Path>,
    gen_unity: Option<&Path>,
    core_dirs: &[PathBuf],
    project: &Path,
    desc: &AssembliesDesc,
    jobs: usize,
    stop_on_error: bool,
    log: &dyn Fn(&str),
) -> Result<(BTreeMap<String, PathBuf>, BTreeMap<String, CompileResult>)> {
    fs::create_dir_all(outd)?;
    let max_jobs = jobs.max(1);
    let sem = Arc::new(Semaphore::new(max_jobs));
    let pair = Arc::new((
        Mutex::new(DagState {
            done: BTreeMap::new(),
            results: BTreeMap::new(),
            failed: false,
        }),
        Condvar::new(),
    ));

    let mut plan: Vec<(AssemblyEntry, Vec<PathBuf>)> = Vec::new();
    let mut active_names = BTreeSet::new();
    for entry in &desc.assemblies {
        let srcs = if let Some(ref d) = entry.dir {
            let mut p = project.to_path_buf();
            for seg in d.split('/') {
                p.push(seg);
            }
            sources(&p, "")
        } else {
            sources(tree, &entry.name)
        };
        if srcs.is_empty() {
            log(&format!("compile: {}: not in the tree, skipped", entry.name));
            continue;
        }
        active_names.insert(entry.name.clone());
        plan.push((entry.clone(), srcs));
    }

    let order: Vec<String> = plan.iter().map(|(e, _)| e.name.clone()).collect();
    let mut handles = Vec::with_capacity(plan.len());

    for (entry, srcs) in plan {
        let asm = entry.name.clone();
        let deps: Vec<String> = entry
            .references
            .iter()
            .filter(|d| active_names.contains(*d) && **d != asm)
            .cloned()
            .collect();

        let pair = Arc::clone(&pair);
        let sem = Arc::clone(&sem);
        let desc = desc.clone();
        let outd = outd.to_path_buf();
        let csc = csc.to_path_buf();
        let player = player.to_path_buf();
        let extra_dirs = extra_dirs.to_vec();
        let core_dirs = core_dirs.to_vec();
        let gen_entities = gen_entities.map(Path::to_path_buf);
        let gen_unity = gen_unity.map(Path::to_path_buf);
        let project = project.to_path_buf();

        let h = thread::spawn(move || -> Result<()> {
            // Wait for every upstream dependency to finish.
            let compiled_deps = {
                let (lock, cv) = &*pair;
                let mut st = lock.lock().unwrap();
                loop {
                    if stop_on_error && st.failed {
                        return Ok(());
                    }
                    if deps.iter().all(|d| st.done.contains_key(d)) {
                        let mut m = BTreeMap::new();
                        for d in &deps {
                            if let Some(Some(p)) = st.done.get(d) {
                                m.insert(d.clone(), p.clone());
                            }
                        }
                        break m;
                    }
                    st = cv.wait(st).unwrap();
                }
            };

            sem.acquire();
            let res = (|| -> Result<(Option<PathBuf>, CompileResult)> {
                let refs = resolve_refs(&entry, &compiled_deps, &extra_dirs, &player, &core_dirs);
                let missing: Vec<String> = refs
                    .iter()
                    .filter(|r| r.origin == "missing")
                    .map(|r| r.name.clone())
                    .collect();
                let rel_srcs: Vec<String> = srcs
                    .iter()
                    .map(|s| {
                        s.strip_prefix(&project)
                            .unwrap_or(s)
                            .to_string_lossy()
                            .replace('\\', "/")
                    })
                    .collect();
                let dll = outd.join(format!("{asm}.dll"));
                let mut extra = vec![format!(
                    "\"-pathmap:{}=/recomp/project,{}=/recomp/out\"",
                    project.display(),
                    outd.display()
                )];
                if gen_unity.is_some() && entry.generators.iter().any(|g| g == "unity") {
                    let af = outd.join(format!("{asm}.UnityAdditionalFile.txt"));
                    fs::write(&af, project.to_string_lossy().as_bytes())?;
                    extra.push(format!("/additionalfile:\"{}\"", af.display()));
                }
                let rsp = outd.join(format!("{asm}.rsp"));
                let rsp_text = response_file(
                    &desc,
                    &entry,
                    &rel_srcs,
                    &dll,
                    &refs,
                    &analyzers(&entry, gen_entities.as_deref(), gen_unity.as_deref()),
                    &extra,
                );
                fs::write(&rsp, rsp_text)?;
                let t0 = Instant::now();
                let (rc, errs) = run_csc(&csc, &rsp, &outd.join(format!("{asm}.log")), &project)?;
                let seconds = (t0.elapsed().as_secs_f64() * 10.0).round() / 10.0;
                let ok_dll = if rc == 0 && errs.is_empty() {
                    Some(dll)
                } else {
                    None
                };
                Ok((
                    ok_dll,
                    CompileResult {
                        rc,
                        errors: errs.len(),
                        seconds,
                        sources: srcs.len(),
                        missing_refs: missing,
                    },
                ))
            })();
            sem.release();

            let (lock, cv) = &*pair;
            let mut st = lock.lock().unwrap();
            match res {
                Ok((ok_dll, cr)) => {
                    if ok_dll.is_none() {
                        st.failed = true;
                    }
                    st.done.insert(asm.clone(), ok_dll);
                    st.results.insert(asm, cr);
                    cv.notify_all();
                    Ok(())
                }
                Err(e) => {
                    st.failed = true;
                    st.done.insert(asm, None);
                    cv.notify_all();
                    Err(e)
                }
            }
        });
        handles.push(h);
    }

    for h in handles {
        h.join().map_err(|_| anyhow::anyhow!("compile worker panicked"))??;
    }

    let (lock, _) = &*pair;
    let st = lock.lock().unwrap();
    let mut compiled = BTreeMap::new();
    let mut results = BTreeMap::new();
    for asm in &order {
        if let Some(cr) = st.results.get(asm) {
            let mut line = format!("compile: {asm:<36} errors {:4}  {:5.1}s", cr.errors, cr.seconds);
            if !cr.missing_refs.is_empty() {
                line.push_str(&format!("  missing refs: {}", cr.missing_refs.join(", ")));
            }
            log(&line);
            results.insert(asm.clone(), cr.clone());
            match st.done.get(asm).and_then(|o| o.as_ref()) {
                Some(p) => {
                    compiled.insert(asm.clone(), p.clone());
                }
                None if stop_on_error => {
                    bail!(
                        "compile of {asm} failed, see {}",
                        outd.join(format!("{asm}.log")).display()
                    );
                }
                None => {}
            }
        }
    }
    Ok((compiled, results))
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn unity_generated_rules() {
        assert!(unity_generated("x/UnitySourceGeneratedAssemblyMonoScriptTypes_v1.cs"));
        assert!(unity_generated("x/__JobReflectionRegistrationOutput__123.cs"));
        assert!(unity_generated("A/Unity/Entities/CodeGeneratedRegistry/AssemblyTypeRegistry.cs"));
        assert!(!unity_generated("x/AssemblyTypeRegistry.cs"));
        assert!(!unity_generated("x/Footlong.cs"));
    }

    #[test]
    fn sources_use_unitys_ordinal_ignore_case_order() {
        let td = tempdir().unwrap();
        let asm = td.path().join("Asm");
        fs::create_dir_all(asm.join("sub")).unwrap();
        for n in ["eLanguage.cs", "EventCallback.cs", "_Private.cs", "Zeta.cs", "sub/a.cs"] {
            fs::write(asm.join(n), "").unwrap();
        }
        let got: Vec<String> = sources(td.path(), "Asm")
            .into_iter()
            .map(|p| {
                p.strip_prefix(&asm)
                    .unwrap()
                    .to_string_lossy()
                    .replace('\\', "/")
            })
            .collect();
        assert_eq!(
            got,
            vec!["eLanguage.cs", "EventCallback.cs", "sub/a.cs", "Zeta.cs", "_Private.cs"]
        );
    }

    #[test]
    fn resolve_refs_priority() {
        let td = tempdir().unwrap();
        let player = td.path().join("player");
        let extra = td.path().join("extra");
        let core = td.path().join("core");
        for d in [&player, &extra, &core] {
            fs::create_dir_all(d).unwrap();
        }
        for n in ["Stub", "UnityEngine", "mscorlib", "netstandard", "System", "System.Core"] {
            fs::write(player.join(format!("{n}.dll")), "x").unwrap();
        }
        fs::write(extra.join("Stub.dll"), "x").unwrap();
        for n in ["netstandard", "System.Runtime"] {
            fs::write(core.join(format!("{n}.dll")), "x").unwrap();
        }
        let entry = AssemblyEntry {
            name: "Me".into(),
            generators: vec![],
            references: vec![
                "Dep".into(),
                "Stub".into(),
                "UnityEngine".into(),
                "System.Runtime".into(),
                "System.Collections".into(),
                "Nowhere".into(),
                "Me".into(),
            ],
            dir: None,
            repo_dir: None,
            defines_add: vec![],
            defines_remove: vec![],
            options_add: vec![],
            options_remove: vec![],
        };
        let mut compiled = BTreeMap::new();
        compiled.insert("Dep".into(), PathBuf::from("/out/Dep.dll"));
        let refs = resolve_refs(&entry, &compiled, &[extra.clone()], &player, &[]);
        let by_name: BTreeMap<&str, &str> = refs.iter().map(|r| (r.name.as_str(), r.origin)).collect();
        assert_eq!(by_name["Dep"], "compiled");
        assert_eq!(by_name["Stub"], "extra");
        assert_eq!(by_name["UnityEngine"], "player");
        assert_eq!(by_name["System.Collections"], "facade");
        assert_eq!(by_name["Nowhere"], "missing");
        assert!(!by_name.contains_key("Me"));

        let refs2 = resolve_refs(&entry, &BTreeMap::new(), &[extra], &player, &[core]);
        let by_name2: BTreeMap<&str, &str> = refs2.iter().map(|r| (r.name.as_str(), r.origin)).collect();
        assert_eq!(by_name2["netstandard"], "core");
        assert_eq!(by_name2["System.Runtime"], "core");
        assert!(!by_name2.contains_key("mscorlib"));
    }
}
