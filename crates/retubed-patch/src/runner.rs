use crate::native::{self, NativeCtx};
use crate::py_worker::{
    default_patchrun_script, default_worker_script, run_patch_subprocess, PyWorker,
};
use crate::ugate::{GateBackend, RoslynGate};
use crate::vfs::SourceTree;
use anyhow::{bail, Context, Result};
use regex::Regex;
use retubed_core::config::{AssembliesDesc, Supported};
use retubed_core::effects::PatchEffects;
use retubed_core::progress::{CancelToken, ProgressEvent, ProgressSink};
use retubed_core::util::log_line;
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use std::time::Instant;

static PATCH_FILE_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[0-9]{3}_.*\.py$").unwrap());

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PatchMode {
    Hybrid,
    NativeOnly,
    PythonWorker,
    PythonSubprocess,
}

impl PatchMode {
    pub fn parse(s: &str) -> Result<Self> {
        match s {
            "hybrid" => Ok(Self::Hybrid),
            "native-only" => Ok(Self::NativeOnly),
            "python-worker" => Ok(Self::PythonWorker),
            "python-subprocess" => Ok(Self::PythonSubprocess),
            other => bail!("unknown patch mode {other:?}; expected hybrid|native-only|python-worker|python-subprocess"),
        }
    }
}

#[derive(Clone)]
pub struct PatchOptions {
    pub src_tree: PathBuf,
    pub port_root: PathBuf,
    pub patches_dir: PathBuf,
    pub reports_dir: PathBuf,
    pub log_path: PathBuf,
    pub effects_path: Option<PathBuf>,
    pub game_version: String,
    pub keep_going: bool,
    pub mode: PatchMode,
    pub ugate_mode: String,
    pub python_exe: String,
    pub env: BTreeMap<String, String>,
    pub progress: Option<ProgressSink>,
    pub cancel: Option<CancelToken>,
}

#[derive(Debug, Clone)]
pub struct PatchReport {
    pub patches: usize,
    pub native_ran: usize,
    pub python_ran: usize,
    pub patch_seconds: BTreeMap<String, f64>,
    pub failed: Vec<String>,
}

pub fn discover_patches(patches_dir: &Path) -> Result<Vec<PathBuf>> {
    let mut list = Vec::new();
    for entry in fs::read_dir(patches_dir)
        .with_context(|| format!("read patches dir {}", patches_dir.display()))?
    {
        let e = entry?;
        let fname = e.file_name().to_string_lossy().into_owned();
        if PATCH_FILE_RE.is_match(&fname) && e.file_type()?.is_file() {
            list.push(e.path());
        }
    }
    list.sort_by(|a, b| a.file_name().cmp(&b.file_name()));
    Ok(list)
}

pub fn run_patch_stage(opts: &PatchOptions) -> Result<PatchReport> {
    let plist: Vec<PathBuf> = match opts.mode {
        PatchMode::NativeOnly => native::ALL_PATCH_NAMES
            .iter()
            .map(|name| opts.patches_dir.join(name))
            .collect(),
        PatchMode::Hybrid => {
            let found = discover_patches(&opts.patches_dir)?;
            if found.is_empty() {
                native::ALL_PATCH_NAMES
                    .iter()
                    .map(|name| opts.patches_dir.join(name))
                    .collect()
            } else {
                found
            }
        }
        PatchMode::PythonWorker | PatchMode::PythonSubprocess => {
            let found = discover_patches(&opts.patches_dir)?;
            if found.is_empty() {
                bail!(
                    "no numbered .py patch scripts found in {} (mode {:?} requires Python patch scripts; use --patch-mode native-only)",
                    opts.patches_dir.display(),
                    opts.mode
                );
            }
            found
        }
    };
    let port_dir = opts.port_root.join("port");
    let worker_script = default_worker_script(&opts.port_root);
    let patchrun_script = default_patchrun_script(&opts.port_root);

    if let Some(p) = opts.log_path.parent() {
        fs::create_dir_all(p)?;
    }
    let mut lf = File::create(&opts.log_path)
        .with_context(|| format!("create patch log {}", opts.log_path.display()))?;

    let mut tree = if matches!(opts.mode, PatchMode::Hybrid | PatchMode::NativeOnly) {
        Some(SourceTree::load_from_disk(&opts.src_tree)?)
    } else {
        None
    };

    let mut effects = match &opts.effects_path {
        Some(_) => Some(PatchEffects::new(&opts.src_tree)?),
        None => None,
    };

    let mut worker: Option<PyWorker> = None;
    let mut gate: Option<RoslynGate> = if opts.ugate_mode == "shim"
        && matches!(opts.mode, PatchMode::Hybrid | PatchMode::NativeOnly)
    {
        let recomp = retubed_core::util::runtime_dir(&opts.port_root);
        let desc = AssembliesDesc::load(&recomp.join("assemblies.json")).ok();
        let sup = Supported::load(&recomp.join("supported.json")).ok();
        match (desc, sup) {
            (Some(d), Some(s)) => RoslynGate::from_env(&opts.env, d, &s.patch.guided_order),
            _ => None,
        }
    } else {
        None
    };
    let mut disk_ahead_of_vfs = false;
    let mut native_ran = 0usize;
    let mut python_ran = 0usize;
    let mut failed = Vec::new();
    let mut times: BTreeMap<String, f64> = BTreeMap::new();

    let derived_dir = opts
        .env
        .get("RECOMP_DERIVED")
        .filter(|s| !s.is_empty())
        .map(PathBuf::from);
    let libil2cpp_path = opts
        .env
        .get("RECOMP_LIBIL2CPP")
        .filter(|s| !s.is_empty())
        .map(PathBuf::from);
    let rewrite_pcvr = opts
        .env
        .get("PORT_REWRITE_PCVR")
        .map(|s| s == "1")
        .unwrap_or(false);
    let total_patches = plist.len().max(1);

    for (idx, p) in plist.iter().enumerate() {
        if opts.cancel.as_ref().map_or(false, |c| c.is_cancelled()) {
            if let Some(w) = worker.take() {
                let _ = w.shutdown();
            }
            if let Some(ref mut tr) = tree {
                if tr.has_dirty() {
                    tr.flush_dirty()?;
                }
            }
            bail!("patch stage cancelled");
        }
        let name = p.file_name().unwrap().to_string_lossy().into_owned();
        if let Some(ref sink) = opts.progress {
            sink(ProgressEvent::StageProgress {
                stage: "patch".into(),
                fraction: Some(idx as f32 / total_patches as f32),
                detail: format!("({}/{}) {name}", idx + 1, plist.len()),
            });
        }
        writeln!(lf, "== {name}")?;
        lf.flush()?;
        let t0 = Instant::now();

        let native_entry = match opts.mode {
            PatchMode::Hybrid | PatchMode::NativeOnly => native::lookup_entry(&name),
            PatchMode::PythonWorker | PatchMode::PythonSubprocess => None,
        };
        let use_native = native_entry.as_ref().map_or(false, |e| {
            !e.needs_gate || opts.ugate_mode == "shim"
        });

        let (rc, output) = if use_native {
            let entry = native_entry.unwrap();
            let tr = tree.as_mut().unwrap();
            if disk_ahead_of_vfs {
                tr.sync_from_disk()?;
                disk_ahead_of_vfs = false;
            }
            let gate_ref: Option<&mut dyn GateBackend> = if entry.needs_gate {
                gate.as_mut().map(|g| g as &mut dyn GateBackend)
            } else {
                None
            };
            let mut ctx = NativeCtx {
                patches_dir: &opts.patches_dir,
                game_version: &opts.game_version,
                keep_going: opts.keep_going,
                report_dir: Some(&opts.reports_dir),
                derived_dir: derived_dir.as_deref(),
                libil2cpp_path: libil2cpp_path.as_deref(),
                rewrite_pcvr,
                gate: gate_ref,
            };
            native_ran += 1;
            match (entry.func)(tr, &mut ctx) {
                Ok(res) => res,
                Err(e) if opts.keep_going => (1, format!("ERROR: {e:#}\n")),
                Err(e) => return Err(e),
            }
        } else {
            if opts.mode == PatchMode::NativeOnly {
                bail!("patch {name} has no native Rust implementation (mode=native-only)");
            }
            // Flush in-memory edits once before transitioning to Python.
            if let Some(ref mut tr) = tree {
                if tr.has_dirty() {
                    tr.flush_dirty()?;
                }
            }
            python_ran += 1;
            let res = if opts.mode == PatchMode::PythonSubprocess {
                run_patch_subprocess(&opts.python_exe, &patchrun_script, p, &opts.port_root, &opts.env)?
            } else {
                if worker.is_none() {
                    worker = Some(PyWorker::spawn(
                        &opts.python_exe,
                        &worker_script,
                        &port_dir,
                        &opts.port_root,
                        &opts.env,
                    )?);
                }
                worker.as_mut().unwrap().run_patch(p)?
            };
            disk_ahead_of_vfs = true;
            res
        };

        let secs = (t0.elapsed().as_secs_f64() * 10.0).round() / 10.0;
        let key: String = name.chars().take(3).collect();
        times.insert(key, secs);

        if !output.is_empty() {
            lf.write_all(output.as_bytes())?;
            if !output.ends_with('\n') {
                writeln!(lf)?;
            }
            lf.flush()?;
        }

        if let Some(ref mut eff) = effects {
            if let Some(ref mut tr) = tree {
                if tr.has_dirty() {
                    tr.flush_dirty()?;
                }
            }
            let lines: Vec<String> = output.lines().map(str::to_string).collect();
            eff.after(&name, rc, &lines)?;
        }

        if rc != 0 {
            writeln!(lf, "!! {name} exit {rc}")?;
            lf.flush()?;
            failed.push(name.clone());
            if !opts.keep_going {
                if let Some(w) = worker.take() {
                    let _ = w.shutdown();
                }
                if let Some(ref mut tr) = tree {
                    if tr.has_dirty() {
                        tr.flush_dirty()?;
                    }
                }
                bail!(
                    "patch {name} failed (exit {rc}); see {}",
                    opts.log_path.display()
                );
            }
        }
    }

    if let Some(w) = worker.take() {
        let _ = w.shutdown();
    }

    if let Some(ref mut tr) = tree {
        if tr.has_dirty() {
            tr.flush_dirty()?;
        }
    }

    if let (Some(eff), Some(ep)) = (effects, &opts.effects_path) {
        eff.save(ep, &opts.game_version)?;
        log_line(&format!("patch: what each patch changed is in {}", ep.display()));
    }

    if !failed.is_empty() {
        bail!(
            "{} patches failed: {}; see {}",
            failed.len(),
            failed.join(", "),
            opts.log_path.display()
        );
    }

    let mut slow: Vec<(&String, &f64)> = times.iter().collect();
    slow.sort_by(|a, b| b.1.partial_cmp(a.1).unwrap_or(std::cmp::Ordering::Equal));
    slow.truncate(8);
    let slow_s: Vec<String> = slow.iter().map(|(k, v)| format!("{k} {v}s")).collect();
    log_line(&format!(
        "patch: done ({native_ran} native, {python_ran} python); slowest: {}",
        slow_s.join(", ")
    ));

    Ok(PatchReport {
        patches: plist.len(),
        native_ran,
        python_ran,
        patch_seconds: times,
        failed,
    })
}
