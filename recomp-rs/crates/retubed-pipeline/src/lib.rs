//! Shared 12-stage native RETUBED conversion pipeline with structured progress events.

pub mod preflight;

pub use preflight::{
    discover_base_hdog, discover_empty_player, discover_port_root, discover_preorder_hdog,
    discover_tools_json, run_preflight, LockGuard, PreflightReport, LOW_MEMORY_WARNING,
};
pub use retubed_content::{
    run_content_stage, run_textures_stage, ContentBackend, ContentOptions, ContentReport,
    TexturesReport,
};

use anyhow::{bail, Context, Result};
use rayon::prelude::*;
use regex::Regex;
use retubed_assemble::{assemble, AssembleOptions};
use retubed_compile::{burst, compile, ilpp, stubs};
use retubed_core::config::{AssembliesDesc, Supported, ToolsJson};
use retubed_core::dotnet;
use retubed_core::manifest::{file_sha256, text_digest, tree_digest, Manifest};
use retubed_core::procmon::{self, WatchRule};
use retubed_core::progress::{CancelToken, ProgressEvent, ProgressSink};
use retubed_core::util::{copy_dir_recursive, empty_dir};
use retubed_derive::derive as run_derive;
use retubed_patch::{run_patch_stage, PatchMode, PatchOptions};
use retubed_sanitize::{format_log as sanitize_format_log, sanitize_tree};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File};
use std::io::{self, BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::LazyLock;
use std::thread::{self, JoinHandle};
use std::time::{Instant, UNIX_EPOCH};
use walkdir::WalkDir;
use zip::ZipArchive;

pub const STAGES: &[&str] = &[
    "verify",
    "unpack",
    "recover",
    "sanitize",
    "derive",
    "patch",
    "compile",
    "ilpp",
    "stubs",
    "content",
    "textures",
    "assemble",
];

const VENDOR_MANAGED: &[&str] = &["FMODUnity", "FMODUnityHaptics", "FMODUnityResonance"];
const CONTENT_BESIDE_GB: u64 = 24;
const RECOVER_GB_PER_RUN: f64 = 6.0;
const RECOVER_GB_RESERVE: f64 = 4.0;
const BESIDE_AFTER: &str = "recover";
const TEXTURES_RUNNING: &str = "textures.running";

static MIP_PCT_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\[mipgroups\] (\d+) %$").unwrap());

/// Configuration for the 12-stage native conversion pipeline.
#[derive(Debug, Clone)]
pub struct ConvertConfig {
    pub apk: PathBuf,
    pub work: PathBuf,
    pub out: PathBuf,
    pub stages: Option<String>,
    pub force: String,
    pub rewind: Option<PathBuf>,
    pub threads: Option<usize>,
    pub recover_jobs: Option<usize>,
    pub min_free_gb: Option<f64>,
    pub keep_runs: bool,
    pub player: Option<PathBuf>,
    pub roslyn: Option<PathBuf>,
    pub gen_entities: Option<PathBuf>,
    pub gen_unity: Option<PathBuf>,
    pub netstandard: Vec<PathBuf>,
    pub ilpp_codegen: Option<PathBuf>,
    pub ilpp_probe: Vec<PathBuf>,
    pub ilpp_burst: String,
    pub burst_aot: String,
    pub cecil: Option<PathBuf>,
    pub unity_packages: Option<PathBuf>,
    pub tools: Option<PathBuf>,
    pub ugate: String,
    pub keep_going: bool,
    pub patch_effects: bool,
    pub patch_mode: String,
    pub port_root: Option<PathBuf>,
    pub data: Option<PathBuf>,
    pub empty_player: Option<PathBuf>,
    pub vendor: Option<PathBuf>,
    pub settings_from_apk: bool,
    pub content_jobs: Option<usize>,
    pub content_beside: String,
    pub content_mode: String,
    pub content_backend: String,
    pub textures_backend: String,
    pub allow_unknown: bool,
    pub addons: Vec<PathBuf>,
    pub no_xr_layer: bool,
    pub python: String,
}

impl Default for ConvertConfig {
    fn default() -> Self {
        Self {
            apk: PathBuf::new(),
            work: PathBuf::new(),
            out: PathBuf::new(),
            stages: None,
            force: String::new(),
            rewind: None,
            threads: None,
            recover_jobs: None,
            min_free_gb: None,
            keep_runs: false,
            player: None,
            roslyn: None,
            gen_entities: None,
            gen_unity: None,
            netstandard: Vec::new(),
            ilpp_codegen: None,
            ilpp_probe: Vec::new(),
            ilpp_burst: "off".into(),
            burst_aot: "auto".into(),
            cecil: None,
            unity_packages: None,
            tools: None,
            ugate: "shim".into(),
            keep_going: false,
            patch_effects: false,
            patch_mode: "native-only".into(),
            port_root: None,
            data: None,
            empty_player: None,
            vendor: None,
            settings_from_apk: false,
            content_jobs: None,
            content_beside: "auto".into(),
            content_mode: "link".into(),
            content_backend: "native".into(),
            textures_backend: "native".into(),
            allow_unknown: false,
            addons: Vec::new(),
            no_xr_layer: false,
            python: "python".into(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StageSummaryRow {
    pub stage: String,
    pub seconds: Option<f64>,
    pub skipped: bool,
    pub output: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PipelineSummary {
    pub total_seconds: f64,
    pub out_dir: PathBuf,
    pub summary_path: PathBuf,
    pub apk_sha256: Option<String>,
    pub stages: Vec<StageSummaryRow>,
}

struct Ctx {
    a: ConvertConfig,
    apk: PathBuf,
    work: PathBuf,
    out: PathBuf,
    root: PathBuf,
    recomp: PathBuf,
    patches: PathBuf,
    sanitize_py: PathBuf,
    supported: Supported,
    desc: AssembliesDesc,
    manifest: Manifest,
    low_memory: bool,
    watch: WatchRule,
}

impl Ctx {
    fn new(mut a: ConvertConfig) -> Result<Self> {
        let root = strip_verbatim(
            a.port_root
                .clone()
                .unwrap_or_else(|| PathBuf::from("."))
                .canonicalize()
                .unwrap_or_else(|_| a.port_root.clone().unwrap_or_else(|| PathBuf::from("."))),
        );
        if a.python == "python" {
            if let Some(bundled) = discover_bundled_python() {
                a.python = bundled.to_string_lossy().into_owned();
            }
        }
        let recomp = root.join("recomp");
        let supported = Supported::load(&recomp.join("supported.json"))?;
        let desc = AssembliesDesc::load(&recomp.join("assemblies.json"))?;

        if a.player.is_none() {
            if let Some(ref ep) = a.empty_player {
                let datas: Vec<PathBuf> = fs::read_dir(ep)
                    .ok()
                    .into_iter()
                    .flatten()
                    .filter_map(|e| e.ok().map(|e| e.path()))
                    .filter(|p| {
                        p.is_dir()
                            && p.file_name()
                                .unwrap_or_default()
                                .to_string_lossy()
                                .ends_with("_Data")
                    })
                    .collect();
                if datas.len() == 1 {
                    a.player = Some(datas[0].join("Managed"));
                }
            }
        }
        if let Some(ref tf) = a.tools {
            let t = ToolsJson::load(tf)?;
            if a.rewind.is_none() {
                a.rewind = t.rewind.map(PathBuf::from);
            }
            if a.roslyn.is_none() {
                a.roslyn = t.roslyn.map(PathBuf::from);
            }
            if a.unity_packages.is_none() {
                a.unity_packages = t.unity_packages.map(PathBuf::from);
            }
            if a.netstandard.is_empty() && !t.netstandard.is_empty() {
                a.netstandard = t.netstandard.into_iter().map(PathBuf::from).collect();
            }
        }
        if a.ugate.starts_with("file:") {
            let p = PathBuf::from(&a.ugate[5..]);
            let abs = fs::canonicalize(&p).unwrap_or(p);
            a.ugate = format!("file:{}", abs.display());
        } else if a.ugate != "shim" && a.ugate != "real" {
            bail!("--ugate must be shim, real or file:<path>");
        }
        if a.content_backend != "native" && a.content_backend != "python" {
            bail!(
                "--content-backend must be native or python (got {})",
                a.content_backend
            );
        }
        if a.textures_backend != "native" && a.textures_backend != "python" {
            bail!(
                "--textures-backend must be native or python (got {})",
                a.textures_backend
            );
        }
        if !matches!(a.burst_aot.as_str(), "auto" | "on" | "off") {
            bail!(
                "--burst-aot must be auto, on, or off (got {})",
                a.burst_aot
            );
        }
        if let Some(ref ep) = a.empty_player {
            let bt = PathBuf::from(format!(
                "{}_buildtools",
                ep.to_string_lossy().trim_end_matches(['\\', '/'])
            ));
            if bt.is_dir() && a.unity_packages.is_none() {
                if a.gen_entities.is_none() && bt.join("gen-entities").is_dir() {
                    a.gen_entities = Some(bt.join("gen-entities"));
                }
                if a.ilpp_codegen.is_none() && bt.join("ilpp-codegen").is_dir() {
                    a.ilpp_codegen = Some(bt.join("ilpp-codegen"));
                }
                if a.ilpp_probe.is_empty() && bt.join("ilpp-probe").is_dir() {
                    a.ilpp_probe = vec![bt.join("ilpp-probe")];
                }
            }
        }

        let work = abs_path(&a.work)?;
        fs::create_dir_all(&work)?;
        let manifest = Manifest::load(&work)?;
        let apk = abs_path(&a.apk)?;
        let out = abs_path(&a.out)?;
        let patches = root.join("port").join("patches");
        let sanitize_py = root
            .join("_analysis")
            .join("compile_gate")
            .join("sanitize.py");
        let low_memory = procmon::low_memory();
        let watch = procmon::watch_rule(a.min_free_gb);

        Ok(Self {
            a,
            apk,
            work,
            out,
            root,
            recomp,
            patches,
            sanitize_py,
            supported,
            desc,
            manifest,
            low_memory,
            watch,
        })
    }

    fn p(&self, parts: &[&str]) -> PathBuf {
        let mut p = self.work.clone();
        for s in parts {
            p.push(s);
        }
        p
    }

    fn patch_tree(&self) -> PathBuf {
        self.p(&["patch", "project", "Assets", "Recovered"])
    }

    fn need_player(&self) -> Result<PathBuf> {
        self.a
            .player
            .as_ref()
            .map(|p| abs_path(p))
            .transpose()?
            .context("--player is needed for compiling")
    }

    fn csc(&self) -> Result<PathBuf> {
        let roslyn = self
            .a
            .roslyn
            .as_ref()
            .context("--roslyn is needed for compiling")?;
        let csc = dotnet::find_csc(roslyn)?;
        dotnet::check_csc(&csc)?;
        Ok(csc)
    }

    fn core_dirs(&self) -> Vec<PathBuf> {
        self.a
            .netstandard
            .iter()
            .filter_map(|d| abs_path(d).ok())
            .collect()
    }

    fn generators(&self) -> (Option<PathBuf>, Option<PathBuf>) {
        let ent = self.a.gen_entities.clone().or_else(|| {
            self.a.unity_packages.as_ref().map(|pk| {
                pk.join("com.unity.entities")
                    .join("Unity.Entities")
                    .join("SourceGenerators")
            })
        });
        (ent, self.a.gen_unity.clone())
    }

    fn vendor_managed_dir(&self) -> Result<Option<PathBuf>> {
        let player = self.need_player()?;
        if VENDOR_MANAGED
            .iter()
            .all(|n| player.join(format!("{n}.dll")).is_file())
        {
            return Ok(None);
        }
        if let Some(ref v) = self.a.vendor {
            if VENDOR_MANAGED
                .iter()
                .all(|n| v.join(format!("{n}.dll")).is_file())
            {
                return Ok(Some(abs_path(v)?));
            }
        }
        bail!("FMOD for Unity DLLs missing from both player Managed folder and --vendor");
    }

    fn codegen_source(&self) -> bool {
        self.a.ilpp_codegen.is_some() || self.a.unity_packages.is_some()
    }

    fn ilpp_probes(&self) -> Vec<PathBuf> {
        if !self.a.ilpp_probe.is_empty() {
            return self.a.ilpp_probe.clone();
        }
        if let Some(ref pk) = self.a.unity_packages {
            return vec![
                pk.join("com.unity.nuget.mono-cecil"),
                pk.join("com.unity.entities").join("Unity.Entities.CodeGen"),
                pk.join("com.unity.burst").join("Unity.Burst.CodeGen"),
            ];
        }
        Vec::new()
    }

    fn bcl_path(&self) -> Option<PathBuf> {
        burst::find_bcl(self.a.unity_packages.as_deref())
    }

    fn effective_burst_aot(&self) -> Result<Option<PathBuf>> {
        match self.a.burst_aot.as_str() {
            "off" => Ok(None),
            "on" => self
                .bcl_path()
                .context("--burst-aot=on requires com.unity.burst/.Runtime/bcl.exe under --unity-packages")
                .map(Some),
            _ => Ok(self.bcl_path()),
        }
    }

    fn effective_ilpp_burst(&self) -> String {
        if self.a.ilpp_burst != "off" {
            return self.a.ilpp_burst.clone();
        }
        if self.a.burst_aot != "off"
            && self.bcl_path().is_some()
            && burst::has_burst_codegen(
                self.a.ilpp_codegen.as_deref(),
                self.a.unity_packages.as_deref(),
            )
        {
            "fallback".into()
        } else {
            "off".into()
        }
    }

    fn cecil_dir(&self) -> Option<PathBuf> {
        let mut cands = Vec::new();
        if let Some(ref c) = self.a.cecil {
            cands.push(c.clone());
        }
        if self.codegen_source() {
            cands.extend(self.ilpp_probes());
        }
        cands
            .into_iter()
            .find(|d| d.join("Mono.Cecil.dll").is_file())
    }

    fn compile_env(&self) -> Result<BTreeMap<String, String>> {
        let csc = self.csc()?;
        let player = self.need_player()?;
        let vendor = self.vendor_managed_dir()?;
        let (gen_ent, gen_uni) = self.generators();
        let mut extra = vec![self.p(&["recover", "stubs"]).to_string_lossy().into_owned()];
        if let Some(v) = vendor {
            extra.push(v.to_string_lossy().into_owned());
        }
        let sep = if cfg!(windows) { ";" } else { ":" };
        let core: Vec<String> = self
            .core_dirs()
            .into_iter()
            .map(|p| p.to_string_lossy().into_owned())
            .collect();
        let mut env = BTreeMap::new();
        env.insert("RECOMP_CSC".into(), csc.to_string_lossy().into_owned());
        env.insert(
            "RECOMP_PLAYER".into(),
            player.to_string_lossy().into_owned(),
        );
        env.insert(
            "RECOMP_FALLBACK".into(),
            self.p(&["recover", "assemblies"])
                .to_string_lossy()
                .into_owned(),
        );
        env.insert("RECOMP_EXTRA_REFS".into(), extra.join(sep));
        env.insert(
            "RECOMP_GEN_ENTITIES".into(),
            gen_ent
                .map(|p| p.to_string_lossy().into_owned())
                .unwrap_or_default(),
        );
        env.insert(
            "RECOMP_GEN_UNITY".into(),
            gen_uni
                .map(|p| p.to_string_lossy().into_owned())
                .unwrap_or_default(),
        );
        env.insert("RECOMP_CORE_REFS".into(), core.join(sep));
        Ok(env)
    }

    fn player_info(&self) -> Option<serde_json::Value> {
        let ep = self.a.empty_player.as_ref()?;
        let f = ep.join("recomp_empty_player.json");
        let text = fs::read_to_string(f).ok()?;
        serde_json::from_str(&text).ok()
    }

    fn content_jobs(&self) -> Option<usize> {
        if let Some(j) = self.a.content_jobs {
            return Some(j);
        }
        if self.low_memory {
            Some(2)
        } else {
            None
        }
    }

    fn allow_unknown_build(&self) -> bool {
        self.a.allow_unknown
            || std::env::var("RECOMP_ALLOW_UNKNOWN_BUILD").ok().as_deref() == Some("1")
    }

    fn content_backend(&self) -> ContentBackend {
        if self.a.content_backend == "python" {
            ContentBackend::Python
        } else {
            ContentBackend::Native
        }
    }
}

pub fn abs_path(p: &Path) -> Result<PathBuf> {
    if p.is_absolute() {
        Ok(p.to_path_buf())
    } else {
        Ok(std::env::current_dir()?.join(p))
    }
}

fn strip_verbatim(p: PathBuf) -> PathBuf {
    let s = p.to_string_lossy();
    if let Some(rest) = s.strip_prefix(r"\\?\UNC\") {
        PathBuf::from(format!(r"\\{rest}"))
    } else if let Some(rest) = s.strip_prefix(r"\\?\") {
        PathBuf::from(rest)
    } else {
        p
    }
}

fn discover_bundled_python() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let dir = exe.parent()?;
    let name = if cfg!(windows) { "python.exe" } else { "python3" };
    for cand in [
        dir.join("python").join(name),
        dir.join("app").join("python").join(name),
    ] {
        if cand.is_file() {
            return Some(cand);
        }
    }
    None
}

fn file_mtime_ns(p: &Path) -> u128 {
    fs::metadata(p)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_nanos())
        .unwrap_or(0)
}

fn file_size(p: &Path) -> u64 {
    fs::metadata(p).map(|m| m.len()).unwrap_or(0)
}

fn emit_log(progress: Option<&ProgressSink>, msg: impl Into<String>) {
    let s = msg.into();
    if let Some(sink) = progress {
        sink(ProgressEvent::Log(s));
    }
}

fn check_cancelled(cancel: Option<&CancelToken>, stage: &str) -> Result<()> {
    if cancel.map_or(false, |c| c.is_cancelled()) {
        bail!("cancelled during {stage}");
    }
    Ok(())
}

/// Replace absolute Rewind output folder paths with `<rewind-out>` in parallel.
pub fn normalize_paths(folder: &Path, run_dir: &Path) -> Result<usize> {
    let rd = run_dir.to_string_lossy().into_owned();
    let mut needles = BTreeSet::new();
    needles.insert(rd.clone());
    needles.insert(rd.replace('/', "\\"));
    needles.insert(rd.replace('\\', "/"));
    let needles_vec: Vec<String> = needles.into_iter().collect();

    let cs_files: Vec<PathBuf> = WalkDir::new(folder)
        .into_iter()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_file() && e.file_name().to_string_lossy().ends_with(".cs"))
        .map(|e| e.into_path())
        .collect();

    let counts: Vec<usize> = cs_files
        .par_iter()
        .map(|p| -> Result<usize> {
            let s = fs::read_to_string(p)?;
            let mut t = s.clone();
            let mut n = 0usize;
            for nd in &needles_vec {
                let c = t.matches(nd.as_str()).count();
                if c > 0 {
                    t = t.replace(nd.as_str(), "<rewind-out>");
                    n += c;
                }
            }
            if t != s {
                fs::write(p, t)?;
            }
            Ok(n)
        })
        .collect::<Result<Vec<_>>>()?;

    Ok(counts.into_iter().sum())
}

fn recover_jobs(c: &Ctx, n_groups: usize, free_bytes: u64) -> usize {
    if let Some(j) = c.a.recover_jobs {
        return j.clamp(1, n_groups.max(1));
    }
    if c.low_memory {
        return 1;
    }
    let by_mem = if free_bytes > 0 {
        (((free_bytes as f64 / 1073741824.0) - RECOVER_GB_RESERVE) / RECOVER_GB_PER_RUN).floor()
            as isize
    } else {
        1
    };
    let cpus = thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(2) as isize;
    let by_cpu = (cpus - 2).max(1);
    by_mem.max(1).min(by_cpu).min(n_groups.max(1) as isize) as usize
}

// ------------------------------------------------------------------------------- stage impls

fn stage_fp(c: &Ctx, stage: &str) -> Result<String> {
    Ok(match stage {
        "verify" => text_digest(&[
            "verify",
            &c.apk.to_string_lossy(),
            &file_size(&c.apk).to_string(),
            &file_mtime_ns(&c.apk).to_string(),
            &c.supported.game.apk_sha256,
        ]),
        "unpack" => text_digest(&[
            "unpack",
            c.manifest.stage_output("verify").unwrap_or(""),
            &serde_json::to_string(&c.supported.game.unpack)?,
        ]),
        "recover" => text_digest(&[
            "recover",
            "normalise-1",
            "invariant-culture",
            c.manifest.stage_output("verify").unwrap_or(""),
            &c.supported.rewind.exe_sha256,
            &c.supported.rewind.folder_digest,
            &serde_json::to_string(&c.supported.rewind.args)?,
            &serde_json::to_string(&c.supported.rewind.groups)?,
            &serde_json::to_string(&c.supported.rewind.stubs)?,
        ]),
        "sanitize" => text_digest(&[
            "sanitize",
            c.manifest.stage_output("recover").unwrap_or(""),
            &file_sha256(&c.sanitize_py).unwrap_or_default(),
            "rust-sanitize-v1",
        ]),
        "derive" => {
            let derive_dir = c.recomp.join("derive");
            let dd = if derive_dir.is_dir() {
                tree_digest(&derive_dir, Some(&[".py", ".json"]))?.0
            } else {
                "none".to_string()
            };
            let bm = c
                .patches
                .join(format!("000_build_map.{}.tsv", c.supported.game.build));
            text_digest(&[
                "derive",
                c.manifest.stage_output("verify").unwrap_or(""),
                c.manifest.stage_output("recover").unwrap_or(""),
                &dd,
                &file_sha256(&bm).unwrap_or_default(),
                "rust-derive-v1",
            ])
        }
        "patch" => {
            let env = if c.a.ugate == "shim" {
                c.compile_env()?
            } else {
                BTreeMap::new()
            };
            let env_json = serde_json::to_string(
                &env.iter()
                    .filter(|(k, _)| k.as_str() != "RECOMP_FALLBACK")
                    .collect::<BTreeMap<_, _>>(),
            )?;
            text_digest(&[
                "patch",
                c.manifest.stage_output("sanitize").unwrap_or(""),
                c.manifest.stage_output("derive").unwrap_or(""),
                &tree_digest(&c.patches, None)?.0,
                &serde_json::to_string(&c.supported.patch)?,
                &c.a.ugate,
                &c.a.patch_mode,
                &env_json,
            ])
        }
        "compile" => {
            let env = c.compile_env()?;
            let player = Path::new(&env["RECOMP_PLAYER"]);
            let csc = Path::new(&env["RECOMP_CSC"]);
            let (ge, gu) = c.generators();
            let core_digests: Vec<String> = c
                .core_dirs()
                .iter()
                .map(|d| tree_digest(d, Some(&[".dll"])).map(|t| t.0).unwrap_or_default())
                .collect();
            text_digest(&[
                "compile",
                c.manifest.stage_output("patch").unwrap_or(""),
                &file_sha256(&c.recomp.join("assemblies.json"))?,
                &file_sha256(csc)?,
                &tree_digest(player, Some(&[".dll"]))?.0,
                &serde_json::to_string(&(ge, gu))?,
                &serde_json::to_string(&core_digests)?,
                "rust-compile-v1",
            ])
        }
        "ilpp" => {
            if !c.codegen_source() {
                text_digest(&[
                    "ilpp",
                    "skipped",
                    c.manifest.stage_output("compile").unwrap_or(""),
                ])
            } else {
                text_digest(&[
                    "ilpp",
                    c.manifest.stage_output("compile").unwrap_or(""),
                    &c.effective_ilpp_burst(),
                    &tree_digest(&c.recomp.join("tools"), None)?.0,
                    "rust-ilpp-v1",
                ])
            }
        }
        "stubs" => {
            let player = c.need_player()?;
            text_digest(&[
                "stubs",
                c.manifest.stage_output("recover").unwrap_or(""),
                c.manifest.stage_output("ilpp").unwrap_or(""),
                c.manifest.stage_output("compile").unwrap_or(""),
                &c.cecil_dir()
                    .map(|p| p.to_string_lossy().into_owned())
                    .unwrap_or_default(),
                &file_sha256(&c.recomp.join("tools").join("QuietStubs.cs"))?,
                &tree_digest(&player, Some(&[".dll"]))?.0,
            ])
        }
        "content" => match &c.a.data {
            None => text_digest(&["content", "skipped"]),
            Some(data) => {
                let script = c.recomp.join("player").join("convert_content.py");
                let sh = if c.a.content_backend == "python" && script.is_file() {
                    file_sha256(&script)?
                } else {
                    "rust-content-v1".into()
                };
                text_digest(&[
                    "content",
                    c.manifest.stage_output("verify").unwrap_or(""),
                    &abs_path(data)?.to_string_lossy(),
                    &file_size(data).to_string(),
                    &file_mtime_ns(data).to_string(),
                    &c.a.content_backend,
                    &sh,
                    &c.a.content_jobs.map(|j| j.to_string()).unwrap_or_default(),
                ])
            }
        },
        "textures" => {
            let ci = c.manifest.stage_input("content").unwrap_or("");
            let sk = c.manifest.stage_skipped("content");
            text_digest(&[
                "textures",
                ci,
                if sk { "True" } else { "False" },
                &c.a.textures_backend,
                "1",
                "1",
                "RecompWorld",
            ])
        }
        "assemble" => {
            let ep = c
                .a
                .empty_player
                .as_ref()
                .map(|p| abs_path(p).unwrap_or_else(|_| p.clone()));
            let ep_d = ep
                .as_ref()
                .map(|p| tree_digest(p, None).map(|t| t.0).unwrap_or_default())
                .unwrap_or_default();
            let bcl_sha = c
                .bcl_path()
                .and_then(|p| file_sha256(&p).ok())
                .unwrap_or_else(|| "none".to_string());
            text_digest(&[
                "assemble",
                c.manifest.stage_output("stubs").unwrap_or(""),
                c.manifest.stage_output("content").unwrap_or(""),
                c.manifest.stage_output("textures").unwrap_or(""),
                &ep_d,
                &c.out.to_string_lossy(),
                &c.a.content_mode,
                if c.a.settings_from_apk {
                    "True"
                } else {
                    "False"
                },
                if c.a.no_xr_layer { "none" } else { "xr" },
                &c.a.burst_aot,
                &bcl_sha,
                "rust-assemble-v2",
            ])
        }
        _ => bail!("unknown stage {stage}"),
    })
}

fn stage_out(c: &Ctx, stage: &str) -> Result<String> {
    Ok(match stage {
        "verify" => c.manifest.stage_output("verify").unwrap_or("").to_string(),
        "unpack" => tree_digest(&c.p(&["unpack"]), None)?.0,
        "recover" => {
            let s = tree_digest(&c.p(&["recover", "src"]), None)?.0;
            let a = tree_digest(&c.p(&["recover", "assemblies"]), None)?.0;
            let st = tree_digest(&c.p(&["recover", "stubs"]), None)?.0;
            text_digest(&[&s, &a, &st])
        }
        "sanitize" => tree_digest(&c.p(&["sanitize", "src"]), None)?.0,
        "derive" => {
            if c.manifest.stage_skipped("derive") {
                "skipped".into()
            } else {
                tree_digest(&c.p(&["derive"]), None)?.0
            }
        }
        "patch" => tree_digest(&c.patch_tree(), None)?.0,
        "compile" => tree_digest(&c.p(&["compile"]), Some(&[".dll"]))?.0,
        "ilpp" => tree_digest(&c.p(&["ilpp"]), Some(&[".dll"]))?.0,
        "stubs" => {
            let a = tree_digest(&c.p(&["stubs"]), Some(&[".dll"]))?.0;
            let b = tree_digest(&c.p(&["dlls"]), Some(&[".dll"]))?.0;
            text_digest(&[&a, &b])
        }
        "content" => {
            if c.manifest.stage_skipped("content") {
                "skipped".into()
            } else {
                file_sha256(&c.p(&["content", "recomp_content.json"]))?
            }
        }
        "textures" => {
            if c.manifest.stage_skipped("textures") {
                "skipped".into()
            } else {
                let st = c.p(&["content", "recomp_mipgroups.json"]);
                if st.is_file() {
                    file_sha256(&st)?
                } else {
                    "not tagged".into()
                }
            }
        }
        "assemble" => {
            if c.manifest.stage_skipped("assemble") {
                tree_digest(&c.out, Some(&[".dll"]))?.0
            } else {
                let f = c.out.join("recomp_assembly.json");
                if f.is_file() {
                    file_sha256(&f)?
                } else {
                    "missing".into()
                }
            }
        }
        _ => String::new(),
    })
}

fn run_verify(
    c: &Ctx,
    progress: Option<&ProgressSink>,
    cancel: Option<&CancelToken>,
) -> Result<serde_json::Value> {
    check_cancelled(cancel, "verify")?;
    let g = &c.supported.game;
    let h = file_sha256(&c.apk)?;
    let allow = c.allow_unknown_build();
    if h != g.apk_sha256 && allow {
        emit_log(
            progress,
            format!(
                "verify: UNSUPPORTED BUILD (SHA-256 {h}; expected {}): bypassed",
                g.apk_sha256
            ),
        );
        return Ok(json!({"apk_sha256": h, "build": "unsupported", "output": h}));
    }
    if h != g.apk_sha256 {
        bail!(
            "this APK is not the supported build {}:\n  SHA-256 {h}\n  expected {}\nOnly that exact build can be converted.",
            g.build,
            g.apk_sha256
        );
    }
    Ok(json!({"apk_sha256": h, "build": g.build, "output": h}))
}

fn run_unpack(
    c: &Ctx,
    progress: Option<&ProgressSink>,
    cancel: Option<&CancelToken>,
) -> Result<serde_json::Value> {
    check_cancelled(cancel, "unpack")?;
    let d = c.p(&["unpack"]);
    empty_dir(&d)?;
    let mut z = ZipArchive::new(File::open(&c.apk)?)?;
    let mut files = serde_json::Map::new();
    let total = c.supported.game.unpack.len().max(1);
    for (idx, (name, member)) in c.supported.game.unpack.iter().enumerate() {
        check_cancelled(cancel, "unpack")?;
        let mut src = z
            .by_name(member)
            .with_context(|| format!("{member} not in APK"))?;
        let dst_p = d.join(name);
        let mut dst = File::create(&dst_p)?;
        io::copy(&mut src, &mut dst)?;
        files.insert(name.clone(), json!(file_sha256(&dst_p)?));
        if let Some(sink) = progress {
            sink(ProgressEvent::StageProgress {
                stage: "unpack".into(),
                fraction: Some((idx + 1) as f32 / total as f32),
                detail: name.clone(),
            });
        }
    }
    let out = tree_digest(&d, None)?.0;
    Ok(json!({"files": files, "output": out}))
}

fn run_recover(
    c: &Ctx,
    progress: Option<&ProgressSink>,
    cancel: Option<&CancelToken>,
) -> Result<serde_json::Value> {
    check_cancelled(cancel, "recover")?;
    let r = &c.supported.rewind;
    let rewind_dir = c
        .a
        .rewind
        .as_ref()
        .context("--rewind is needed for recover")?;
    let mut exe = rewind_dir.clone();
    for seg in r.exe.split('/') {
        exe.push(seg);
    }
    if !exe.is_file() {
        bail!("no {} under --rewind", r.exe);
    }
    let h = file_sha256(&exe)?;
    if h != r.exe_sha256 {
        bail!(
            "{} is not Rewind {} (SHA-256 {h}, expected {})",
            exe.display(),
            r.version,
            r.exe_sha256
        );
    }
    let exe_dir = exe.parent().unwrap();
    let (dig, nfiles, _) = tree_digest(exe_dir, None)?;
    if dig != r.folder_digest {
        bail!(
            "{} ({nfiles} files) differs from Rewind {} release (digest {dig}, expected {})",
            exe_dir.display(),
            r.version,
            r.folder_digest
        );
    }

    let runs = c.p(&["recover", "runs"]);
    let src = c.p(&["recover", "src"]);
    let asm_dir = c.p(&["recover", "assemblies"]);
    let stubs_dir = c.p(&["recover", "stubs"]);
    fs::create_dir_all(&runs)?;
    for d in [&src, &asm_dir, &stubs_dir] {
        empty_dir(d)?;
    }
    let (total, free) = procmon::machine_memory();
    let n_groups = r.groups.len().max(1);
    let jobs = recover_jobs(c, r.groups.len(), free);
    emit_log(
        progress,
        format!(
            "recover: machine {} GB, {} GB free; {} Rewind runs, {jobs} at a time",
            procmon::gb(total),
            procmon::gb(free),
            r.groups.len()
        ),
    );

    let mut env: BTreeMap<String, String> = std::env::vars().collect();
    env.insert("DOTNET_SYSTEM_GLOBALIZATION_INVARIANT".into(), "1".into());
    let mut metrics = Vec::new();
    for (i, group) in r.groups.iter().enumerate() {
        check_cancelled(cancel, "recover")?;
        let out_g = runs.join(format!("g{i:02}"));
        if out_g.is_dir() {
            fs::remove_dir_all(&out_g)?;
        }
        let mut cmd = vec![
            exe.to_string_lossy().into_owned(),
            "decompile".into(),
            c.apk.to_string_lossy().into_owned(),
            "-o".into(),
            out_g.to_string_lossy().into_owned(),
        ];
        cmd.extend(r.args.iter().cloned());
        for a in group {
            cmd.push("--assembly".into());
            cmd.push(a.clone());
        }
        if let Some(t) = c.a.threads {
            cmd.push("--threads".into());
            cmd.push(t.to_string());
        }
        emit_log(progress, format!("recover: Rewind {}", group.join(", ")));
        if let Some(sink) = progress {
            sink(ProgressEvent::StageProgress {
                stage: "recover".into(),
                fraction: Some(i as f32 / n_groups as f32),
                detail: format!("{} of {n_groups} parts", i + 1),
            });
        }
        let log_p = runs.join(format!("g{i:02}.log"));
        let res = procmon::run_monitored_cancellable(
            &cmd,
            Some(exe_dir),
            Some(&log_p),
            Some(&env),
            &c.watch,
            false,
            cancel,
        )?;
        check_cancelled(cancel, "recover")?;
        emit_log(
            progress,
            format!(
                "recover:   {} s, peak {} GB{}",
                res.wall_s,
                procmon::gb(res.peak_private),
                if res.killed {
                    "  STOPPED (low memory)"
                } else {
                    ""
                }
            ),
        );
        if res.killed {
            bail!("Rewind was stopped: {}", procmon::stopped_why(&c.watch));
        }
        if res.rc != 0 {
            bail!("Rewind failed (exit {}), see {}", res.rc, log_p.display());
        }
        let mut norm_count = 0usize;
        for a in group {
            let s = out_g.join("src").join(a);
            if !s.is_dir() {
                bail!("Rewind wrote no source for {a} ({})", log_p.display());
            }
            let dst_a = src.join(a);
            copy_dir_recursive(&s, &dst_a)?;
            norm_count += normalize_paths(&dst_a, &out_g)?;
            fs::copy(
                out_g.join("assemblies").join(format!("{a}.dll")),
                asm_dir.join(format!("{a}.dll")),
            )?;
        }
        if i == 0 {
            for st in &r.stubs {
                fs::copy(
                    out_g.join("assemblies").join(format!("{st}.dll")),
                    stubs_dir.join(format!("{st}.dll")),
                )?;
            }
        }
        if !c.a.keep_runs {
            let _ = fs::remove_dir_all(&out_g);
        }
        metrics.push(json!({
            "group": group,
            "rc": res.rc,
            "wall_s": res.wall_s,
            "peak_private_gb": procmon::gb(res.peak_private),
            "peak_ws_gb": procmon::gb(res.peak_ws),
            "killed": res.killed,
            "paths_normalised": norm_count,
        }));
    }
    Ok(json!({
        "rewind": r.version,
        "jobs": jobs,
        "runs": metrics,
        "output": stage_out(c, "recover")?,
    }))
}

fn run_sanitize(
    c: &Ctx,
    progress: Option<&ProgressSink>,
    cancel: Option<&CancelToken>,
) -> Result<serde_json::Value> {
    check_cancelled(cancel, "sanitize")?;
    let dst = c.p(&["sanitize", "src"]);
    let rep = sanitize_tree(&c.p(&["recover", "src"]), &dst)?;
    fs::write(
        c.p(&["sanitize", "sanitize.log"]),
        sanitize_format_log(&dst, &rep),
    )?;
    check_cancelled(cancel, "sanitize")?;
    let (d, n, _) = tree_digest(&dst, None)?;
    emit_log(progress, format!("sanitize: {n} files"));
    Ok(json!({"files": n, "output": d}))
}

fn run_derive_stage(
    c: &Ctx,
    progress: Option<&ProgressSink>,
    cancel: Option<&CancelToken>,
) -> Result<serde_json::Value> {
    check_cancelled(cancel, "derive")?;
    let out = c.p(&["derive"]);
    empty_dir(&out)?;
    let build = &c.supported.game.build;
    let slots = c.recomp.join("derive").join(format!("slots.{build}.json"));
    let written = run_derive(
        &c.apk,
        &c.p(&["recover"]),
        &out,
        None,
        build,
        &slots,
        &c.patches,
    )?;
    emit_log(progress, format!("derive: {} tables", written.len()));
    Ok(json!({"tables": written, "output": stage_out(c, "derive")?}))
}

fn run_patch(
    c: &Ctx,
    progress: Option<&ProgressSink>,
    cancel: Option<&CancelToken>,
) -> Result<serde_json::Value> {
    check_cancelled(cancel, "patch")?;
    let tree = c.patch_tree();
    let reports = c.p(&["patch", "reports"]);
    let tmp = c.p(&["patch", "tmp"]);
    for d in [&tree, &reports, &tmp] {
        empty_dir(d)?;
    }
    copy_dir_recursive(&c.p(&["sanitize", "src"]), &tree)?;

    let mut env: BTreeMap<String, String> = std::env::vars().collect();
    env.insert("PORT_SRC".into(), tree.to_string_lossy().into_owned());
    env.insert("PORT_REPORTS".into(), reports.to_string_lossy().into_owned());
    env.insert("PORT_GAME_VERSION".into(), c.supported.game.build.clone());
    env.insert(
        "RECOMP_LIBIL2CPP".into(),
        c.p(&["unpack", "libil2cpp.so"])
            .to_string_lossy()
            .into_owned(),
    );
    env.insert(
        "RECOMP_METADATA".into(),
        c.p(&["unpack", "global-metadata.dat"])
            .to_string_lossy()
            .into_owned(),
    );
    env.insert(
        "RECOMP_REWIND_OUT".into(),
        c.p(&["recover"]).to_string_lossy().into_owned(),
    );
    env.insert("RECOMP_UGATE".into(), c.a.ugate.clone());
    env.insert("TMP".into(), tmp.to_string_lossy().into_owned());
    env.insert("TEMP".into(), tmp.to_string_lossy().into_owned());
    env.insert("TMPDIR".into(), tmp.to_string_lossy().into_owned());
    env.insert(
        "RECOMP_DERIVED".into(),
        c.p(&["derive"]).to_string_lossy().into_owned(),
    );
    env.insert("PYTHONDONTWRITEBYTECODE".into(), "1".into());
    if c.a.ugate == "shim" {
        env.extend(c.compile_env()?);
    }
    if c.a.keep_going {
        env.insert("PORT_KEEP_GOING".into(), "1".into());
    }

    let mode = PatchMode::parse(&c.a.patch_mode)?;
    let opts = PatchOptions {
        src_tree: tree.clone(),
        port_root: c.root.clone(),
        patches_dir: c.patches.clone(),
        reports_dir: reports,
        log_path: c.p(&["patch", "patch.log"]),
        effects_path: if c.a.patch_effects {
            Some(c.p(&["patch", "effects.json"]))
        } else {
            None
        },
        game_version: c.supported.game.build.clone(),
        keep_going: c.a.keep_going,
        mode,
        ugate_mode: c.a.ugate.clone(),
        python_exe: c.a.python.clone(),
        env,
        progress: progress.cloned(),
        cancel: cancel.cloned(),
    };
    let rep = run_patch_stage(&opts)?;
    let (d, n, _) = tree_digest(&tree, None)?;
    Ok(json!({
        "patches": rep.patches,
        "native_ran": rep.native_ran,
        "python_ran": rep.python_ran,
        "patch_seconds": rep.patch_seconds,
        "files": n,
        "output": d,
    }))
}

fn run_compile(
    c: &Ctx,
    progress: Option<&ProgressSink>,
    cancel: Option<&CancelToken>,
) -> Result<serde_json::Value> {
    check_cancelled(cancel, "compile")?;
    let env = c.compile_env()?;
    let outd = c.p(&["compile"]);
    empty_dir(&outd)?;
    let project = c.p(&["patch", "project"]);
    for entry in &c.desc.assemblies {
        if let (Some(pdir), Some(rdir)) = (&entry.dir, &entry.repo_dir) {
            let mut dst = project.clone();
            for seg in pdir.split('/') {
                dst.push(seg);
            }
            empty_dir(&dst)?;
            let mut src = c.root.clone();
            for seg in rdir.split('/') {
                src.push(seg);
            }
            for e in WalkDir::new(&src).into_iter().filter_map(|e| e.ok()) {
                if e.file_type().is_file() && e.file_name().to_string_lossy().ends_with(".cs") {
                    let rel = e.path().strip_prefix(&src)?;
                    let q = dst.join(rel);
                    if let Some(p) = q.parent() {
                        fs::create_dir_all(p)?;
                    }
                    fs::copy(e.path(), q)?;
                }
            }
        }
    }
    let sep = if cfg!(windows) { ';' } else { ':' };
    let extra: Vec<PathBuf> = env["RECOMP_EXTRA_REFS"]
        .split(sep)
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .collect();
    let (ge, gu) = c.generators();
    let jobs = c.a.threads.unwrap_or_else(|| {
        thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(4)
    });
    let log_cb = |msg: &str| {
        emit_log(progress, msg);
    };
    let (compiled, results) = compile::compile_tree(
        &c.patch_tree(),
        &outd,
        Path::new(&env["RECOMP_CSC"]),
        Path::new(&env["RECOMP_PLAYER"]),
        &extra,
        ge.as_deref(),
        gu.as_deref(),
        &c.core_dirs(),
        &project,
        &c.desc,
        jobs,
        true,
        &log_cb,
    )?;
    check_cancelled(cancel, "compile")?;
    let mut hashes = serde_json::Map::new();
    for (asm, dll) in compiled {
        hashes.insert(asm, json!(file_sha256(&dll)?));
    }
    Ok(json!({
        "assemblies": results,
        "dll_sha256": hashes,
        "output": stage_out(c, "compile")?,
    }))
}

fn run_ilpp(
    c: &Ctx,
    progress: Option<&ProgressSink>,
    cancel: Option<&CancelToken>,
) -> Result<serde_json::Value> {
    check_cancelled(cancel, "ilpp")?;
    let outd = c.p(&["ilpp"]);
    if !c.codegen_source() {
        empty_dir(&outd)?;
        emit_log(
            progress,
            "ilpp: SKIPPED (no --ilpp-codegen and no --unity-packages)",
        );
        return Ok(json!({"skipped": true, "output": stage_out(c, "ilpp")?}));
    }
    let env = c.compile_env()?;
    let log_cb = |msg: &str| {
        emit_log(progress, msg);
    };
    let effective_burst = c.effective_ilpp_burst();
    if effective_burst != c.a.ilpp_burst {
        emit_log(
            progress,
            format!("ilpp: auto-enabling Burst IL post-processing ({effective_burst}) for Burst AOT"),
        );
    }
    let rep = ilpp::run_ilpp_stage(
        &c.p(&["compile"]),
        &outd,
        &c.p(&["tools"]),
        &c.recomp.join("tools"),
        Path::new(&env["RECOMP_CSC"]),
        Path::new(&env["RECOMP_PLAYER"]),
        &c.core_dirs(),
        c.a.ilpp_codegen.as_deref(),
        c.a.unity_packages.as_deref(),
        &c.ilpp_probes(),
        c.cecil_dir().as_deref(),
        &effective_burst,
        &c.desc,
        &log_cb,
    )?;
    check_cancelled(cancel, "ilpp")?;
    Ok(json!({
        "assemblies": rep.assemblies,
        "forwarders": rep.forwarders,
        "burst": rep.burst,
        "output": stage_out(c, "ilpp")?,
    }))
}

fn run_stubs(
    c: &Ctx,
    progress: Option<&ProgressSink>,
    cancel: Option<&CancelToken>,
) -> Result<serde_json::Value> {
    check_cancelled(cancel, "stubs")?;
    let env = c.compile_env()?;
    let cecil = c
        .cecil_dir()
        .context("stubs: Mono.Cecil.dll not found: pass --cecil")?;
    let log_cb = |msg: &str| {
        emit_log(progress, msg);
    };
    let rep = stubs::run_stubs_stage(
        &c.supported.rewind.stubs,
        &c.p(&["recover", "stubs"]),
        &c.p(&["compile"]),
        &c.p(&["ilpp"]),
        &c.p(&["stubs"]),
        &c.p(&["dlls"]),
        &c.p(&["tools"]),
        &c.recomp.join("tools"),
        Path::new(&env["RECOMP_CSC"]),
        Path::new(&env["RECOMP_PLAYER"]),
        &cecil,
        &log_cb,
    )?;
    check_cancelled(cancel, "stubs")?;
    Ok(json!({
        "quietstubs": rep.quietstubs,
        "dll_sha256": rep.dll_sha256,
        "output": stage_out(c, "stubs")?,
    }))
}

fn run_content(
    c: &Ctx,
    background: bool,
    progress: Option<&ProgressSink>,
    cancel: Option<&CancelToken>,
) -> Result<serde_json::Value> {
    check_cancelled(cancel, "content")?;
    let Some(ref data) = c.a.data else {
        emit_log(progress, "content: SKIPPED (no --data)");
        return Ok(json!({"skipped": true, "output": "skipped"}));
    };
    let backend = c.content_backend();
    let opts = ContentOptions {
        apk: c.apk.clone(),
        container: abs_path(data)?,
        out_dir: c.p(&["content"]),
        repo_root: c.root.clone(),
        jobs: c.content_jobs(),
        allow_unknown: c.allow_unknown_build(),
        force: false,
        verify: false,
        backend,
        python_exe: c.a.python.clone(),
        addons: c.a.addons.clone(),
    };
    let mode_name = if backend == ContentBackend::Native {
        "native"
    } else {
        "python"
    };
    emit_log(
        progress,
        format!(
            "content: {mode_name} converter{}",
            if background { " (background)" } else { "" }
        ),
    );
    let rep = run_content_stage(&opts, progress, cancel)?;
    Ok(json!({
        "backend": mode_name,
        "wall_s": rep.wall_s,
        "bundles_converted": rep.bundles_converted,
        "shaders_clamped": rep.shaders_clamped,
        "output": rep.manifest_sha256,
    }))
}

fn run_textures(
    c: &Ctx,
    progress: Option<&ProgressSink>,
    cancel: Option<&CancelToken>,
) -> Result<serde_json::Value> {
    check_cancelled(cancel, "textures")?;
    if c.manifest.stage_skipped("content") {
        emit_log(progress, "textures: SKIPPED (no content)");
        return Ok(json!({"skipped": true, "output": "skipped"}));
    }
    let work = c.p(&["content"]);
    let game_content = c.out.join("Content");
    let game_opt = if game_content.is_dir() {
        Some(game_content.as_path())
    } else {
        None
    };

    if c.a.textures_backend == "native" {
        emit_log(progress, "textures: native mipgroup tagger");
        let rep = run_textures_stage(&work, game_opt, c.content_jobs(), progress, cancel)?;
        return Ok(json!({
            "backend": "native",
            "tagged": rep.tagged,
            "world_count": rep.world_count,
            "files": rep.files,
            "up_to_date": rep.up_to_date,
            "output": rep.stamp_sha256,
        }));
    }

    // Legacy Python A/B fallback (`mipgroups.py`)
    let script = c.recomp.join("player").join("mipgroups.py");
    let flag = c.p(&[TEXTURES_RUNNING]);
    fs::write(&flag, b"")?;

    let mut child = Command::new(&c.a.python)
        .arg(&script)
        .arg(&work)
        .arg("--game")
        .arg(&game_content)
        .current_dir(&c.root)
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .spawn()?;
    let pid = child.id();

    let mut logf = File::create(c.p(&["textures.log"]))?;
    if let Some(stdout) = child.stdout.take() {
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            writeln!(logf, "{line}")?;
            if cancel.map_or(false, |tok| tok.is_cancelled()) {
                procmon::kill_tree(pid);
                let _ = child.kill();
                let _ = child.wait();
                let _ = fs::remove_file(&flag);
                bail!("cancelled during textures");
            }
            if let Some(caps) = MIP_PCT_RE.captures(line.trim()) {
                let pct: f32 = caps[1].parse().unwrap_or(0.0);
                emit_log(progress, format!("textures: {} %", &caps[1]));
                if let Some(sink) = progress {
                    sink(ProgressEvent::StageProgress {
                        stage: "textures".into(),
                        fraction: Some((pct / 100.0).clamp(0.0, 1.0)),
                        detail: format!("{} %", &caps[1]),
                    });
                }
            }
        }
    }
    let st = child.wait()?;
    if !st.success() {
        emit_log(
            progress,
            format!(
                "textures: not built (exit {}); see {}",
                st.code().unwrap_or(1),
                c.p(&["textures.log"]).display()
            ),
        );
        return Ok(json!({"backend": "python", "failed": true, "output": "failed"}));
    }
    let _ = fs::remove_file(&flag);
    Ok(json!({"backend": "python", "output": stage_out(c, "textures")?}))
}

fn build_xr_layer(c: &Ctx, progress: Option<&ProgressSink>) -> Option<PathBuf> {
    if c.a.no_xr_layer {
        return None;
    }
    let out = c.p(&["xr_layer"]);
    let _ = empty_dir(&out);
    let script_dir = c.recomp.join("player").join("xr_layer");
    let py = "import sys; sys.path.insert(0, sys.argv[1]); import build_xr_layer; ok, why = build_xr_layer.build_quietly(sys.argv[2]); print(why); raise SystemExit(0 if ok else 1)";
    let o = Command::new(&c.a.python)
        .args([
            "-c",
            py,
            &script_dir.to_string_lossy(),
            &out.to_string_lossy(),
        ])
        .output()
        .ok()?;
    if o.status.success() {
        emit_log(progress, "assemble: OpenXR layer built");
        Some(out)
    } else {
        let why = String::from_utf8_lossy(&o.stdout).trim().to_string();
        emit_log(
            progress,
            format!("assemble: OpenXR layer not built ({why}). The game works without it."),
        );
        None
    }
}

fn run_assemble(
    c: &Ctx,
    progress: Option<&ProgressSink>,
    cancel: Option<&CancelToken>,
) -> Result<serde_json::Value> {
    check_cancelled(cancel, "assemble")?;
    let ep = c.a.empty_player.clone();
    if ep.is_none() || c.manifest.stage_skipped("content") {
        let why = if ep.is_none() {
            "no --empty-player"
        } else {
            "no content"
        };
        emit_log(
            progress,
            format!("assemble: SKIPPED ({why}); DLL set -> {}", c.out.display()),
        );
        fs::create_dir_all(&c.out)?;
        for entry in fs::read_dir(c.p(&["dlls"]))? {
            let e = entry?;
            fs::copy(e.path(), c.out.join(e.file_name()))?;
        }
        return Ok(json!({"skipped": true, "output": tree_digest(&c.out, Some(&[".dll"]))?.0}));
    }
    let ep_path = ep.unwrap();
    let burst_lib = if let Some(bcl) = c.effective_burst_aot()? {
        if let Some(sink) = progress {
            sink(ProgressEvent::StageProgress {
                stage: "assemble".into(),
                fraction: Some(0.15),
                detail: "compiling Burst AOT native code".into(),
            });
        }
        emit_log(
            progress,
            "assemble: running Burst AOT compiler (x64 SSE2 + AVX2)...",
        );
        let log_cb = |msg: &str| {
            emit_log(progress, msg);
        };
        let rep_b = burst::run_burst_aot(
            &burst::BurstAotOptions {
                bcl,
                empty_player: ep_path.clone(),
                dlls_dir: c.p(&["dlls"]),
                vendor_managed_dir: c.vendor_managed_dir()?,
                out_dir: c.p(&["burst"]),
                force: false,
            },
            &log_cb,
        )?;
        check_cancelled(cancel, "assemble")?;
        Some(rep_b.dll_path)
    } else {
        None
    };
    let xr = build_xr_layer(c, progress);
    let rep = assemble(&AssembleOptions {
        player: ep_path,
        dlls: vec![c.p(&["dlls"])],
        content: c.p(&["content"]),
        out: c.out.clone(),
        vendor: c.a.vendor.clone(),
        apk: Some(c.apk.clone()),
        container: c.a.data.clone(),
        content_mode: c.a.content_mode.clone(),
        replace: Vec::new(),
        force: true,
        verify: false,
        allow_no_fmod: false,
        game_settings_from_apk: if c.a.settings_from_apk {
            Some(c.apk.clone())
        } else {
            None
        },
        xr_layer: xr,
        burst_lib,
        repo_root: c.root.clone(),
        python_exe: c.a.python.clone(),
        progress: progress.cloned(),
    })?;
    for w in &rep.warnings {
        emit_log(progress, format!("assemble: {w}"));
    }
    emit_log(
        progress,
        format!(
            "assembled {}: {} assemblies added ({} RIOL entries), {} native vendor DLLs",
            c.out.display(),
            rep.added_assemblies,
            rep.runtime_initialize_added,
            rep.native_vendor_dlls
        ),
    );
    Ok(json!({"output": stage_out(c, "assemble")?}))
}

pub fn content_beside_wanted_for_config(
    config: &ConvertConfig,
    wanted: &[&str],
    force: &BTreeSet<String>,
) -> bool {
    Ctx::new(config.clone())
        .map(|c| content_beside_wanted(&c, wanted, force))
        .unwrap_or(false)
}

fn content_beside_wanted(c: &Ctx, wanted: &[&str], force: &BTreeSet<String>) -> bool {
    if !wanted.contains(&"content") || c.a.data.is_none() || c.a.content_beside == "no" {
        return false;
    }
    if wanted.iter().filter(|&&s| s != "content").count() < 3 {
        return false;
    }
    let c_idx = STAGES.iter().position(|&s| s == "content").unwrap();
    let forced = STAGES[..=c_idx].iter().any(|&s| force.contains(s));
    if !forced {
        if let (Some(rec_in), Ok(fp)) = (c.manifest.stage_input("content"), stage_fp(c, "content")) {
            if rec_in == fp
                && stage_out(c, "content").ok().as_deref() == c.manifest.stage_output("content")
            {
                return false;
            }
        }
    }
    if c.a.content_beside == "yes" {
        return true;
    }
    if c.low_memory {
        return false;
    }
    let (total, _) = procmon::machine_memory();
    total >= CONTENT_BESIDE_GB * (1 << 30)
}

/// Run the full (or filtered) 12-stage native conversion pipeline.
pub fn run_convert(
    config: ConvertConfig,
    progress: Option<&ProgressSink>,
    cancel: Option<&CancelToken>,
) -> Result<PipelineSummary> {
    let mut c = Ctx::new(config)?;
    if c.low_memory {
        emit_log(progress, LOW_MEMORY_WARNING);
    }
    if let Some(info) = c.player_info() {
        emit_log(
            progress,
            format!(
                "empty player: vendor {}, settings {}",
                info.get("vendor").and_then(|v| v.as_str()).unwrap_or("?"),
                info.get("settings").and_then(|v| v.as_str()).unwrap_or("?")
            ),
        );
        if info.get("settings").and_then(|v| v.as_str()) == Some("apk") && !c.a.settings_from_apk {
            c.a.settings_from_apk = true;
            emit_log(
                progress,
                "empty player built with RECOMP_GAME_SETTINGS=apk: assemble applies APK settings",
            );
        }
    }
    if c.a.player.is_some() {
        let _ = c.vendor_managed_dir()?;
    }

    let wanted: Vec<&str> = match &c.a.stages {
        Some(s) => s.split(',').collect(),
        None => STAGES.to_vec(),
    };
    for &s in &wanted {
        if !STAGES.contains(&s) {
            bail!("unknown stage {s}; stages: {}", STAGES.join(", "));
        }
    }
    let force: BTreeSet<String> = c
        .a
        .force
        .split(',')
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .collect();

    let t_all = Instant::now();
    let total_stages = STAGES.len();
    let mut beside_handle: Option<(String, Instant, JoinHandle<Result<serde_json::Value>>)> = None;

    for (idx, &stage) in STAGES.iter().enumerate() {
        if !wanted.contains(&stage) {
            continue;
        }
        if let Err(err) = check_cancelled(cancel, stage) {
            if let Some((_, _, h)) = beside_handle.take() {
                if let Some(tok) = cancel {
                    tok.cancel();
                }
                let _ = h.join();
            }
            if let Some(sink) = progress {
                sink(ProgressEvent::StageFailed {
                    stage: stage.into(),
                    error: err.to_string(),
                });
            }
            return Err(err);
        }
        for &prev in &STAGES[..idx] {
            if c.manifest.stage(prev).is_none() {
                bail!("stage {stage} needs stage {prev} first");
            }
        }
        let fp = stage_fp(&c, stage)?;
        let forced = force.contains(stage) || STAGES[..idx].iter().any(|&p| force.contains(p));
        let rec_in = c.manifest.stage_input(stage).map(str::to_string);
        let rec_out = c.manifest.stage_output(stage).map(str::to_string);

        if !forced
            && rec_in.as_deref() == Some(fp.as_str())
            && !(stage == "content" && beside_handle.is_some())
        {
            let same = stage_out(&c, stage).ok() == rec_out;
            if same {
                let skipped = c.manifest.stage_skipped(stage);
                if let Some(sink) = progress {
                    sink(ProgressEvent::StageDone {
                        stage: stage.into(),
                        seconds: 0.0,
                        skipped,
                        up_to_date: true,
                    });
                }
                if stage == BESIDE_AFTER && content_beside_wanted(&c, &wanted, &force) {
                    emit_log(progress, "content: started beside the code stages");
                    let args_bg = c.a.clone();
                    let bfp = stage_fp(&c, "content")?;
                    let bt0 = Instant::now();
                    let bg_prog = progress.cloned();
                    let bg_cancel = cancel.cloned();
                    let h = thread::spawn(move || -> Result<serde_json::Value> {
                        let bg = Ctx::new(args_bg)?;
                        run_content(&bg, true, bg_prog.as_ref(), bg_cancel.as_ref())
                    });
                    beside_handle = Some((bfp, bt0, h));
                }
                continue;
            }
            emit_log(
                progress,
                format!("{stage}: output changed on disk, running again"),
            );
        }

        c.manifest.drop_from(&STAGES[idx..])?;
        let mut t0 = Instant::now();
        if let Some(sink) = progress {
            sink(ProgressEvent::StageStart {
                stage: stage.into(),
                index: idx,
                total: total_stages,
            });
        }

        let res = if stage == "content" && beside_handle.is_some() {
            let (bfp, bt0, h) = beside_handle.take().unwrap();
            if bfp != fp {
                Err(anyhow::anyhow!(
                    "content input changed while it was being converted; run again"
                ))
            } else {
                let wait_t0 = Instant::now();
                h.join()
                    .map_err(|_| anyhow::anyhow!("background content thread panicked"))
                    .and_then(|inner| inner)
                    .map(|mut val| {
                        let waited_s = (wait_t0.elapsed().as_secs_f64() * 10.0).round() / 10.0;
                        if let Some(obj) = val.as_object_mut() {
                            obj.insert("beside".into(), json!(true));
                            obj.insert("waited_s".into(), json!(waited_s));
                        }
                        t0 = bt0;
                        val
                    })
            }
        } else {
            match stage {
                "verify" => run_verify(&c, progress, cancel),
                "unpack" => run_unpack(&c, progress, cancel),
                "recover" => run_recover(&c, progress, cancel),
                "sanitize" => run_sanitize(&c, progress, cancel),
                "derive" => run_derive_stage(&c, progress, cancel),
                "patch" => run_patch(&c, progress, cancel),
                "compile" => run_compile(&c, progress, cancel),
                "ilpp" => run_ilpp(&c, progress, cancel),
                "stubs" => run_stubs(&c, progress, cancel),
                "content" => run_content(&c, false, progress, cancel),
                "textures" => run_textures(&c, progress, cancel),
                "assemble" => run_assemble(&c, progress, cancel),
                _ => unreachable!(),
            }
        };

        let mut rec = match res {
            Ok(val) => val,
            Err(err) => {
                if let Some((_, _, h)) = beside_handle.take() {
                    if let Some(tok) = cancel {
                        tok.cancel();
                    }
                    let _ = h.join();
                }
                if let Some(sink) = progress {
                    sink(ProgressEvent::StageFailed {
                        stage: stage.into(),
                        error: err.to_string(),
                    });
                }
                return Err(err);
            }
        };

        let secs = (t0.elapsed().as_secs_f64() * 10.0).round() / 10.0;
        let skipped = rec
            .get("skipped")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        let beside_note = if rec.get("beside").and_then(|v| v.as_bool()) == Some(true) {
            format!(
                " (beside the code stages; {} s of it after them)",
                rec.get("waited_s").and_then(|v| v.as_f64()).unwrap_or(0.0)
            )
        } else {
            String::new()
        };
        if let Some(obj) = rec.as_object_mut() {
            obj.insert("input".into(), json!(fp));
            obj.insert("seconds".into(), json!(secs));
        }
        c.manifest.set_stage(stage, rec)?;
        if let Some(sink) = progress {
            sink(ProgressEvent::StageDone {
                stage: stage.into(),
                seconds: secs,
                skipped,
                up_to_date: false,
            });
        }
        if !beside_note.is_empty() {
            emit_log(progress, format!("{stage}:{beside_note}"));
        }

        if stage == BESIDE_AFTER && content_beside_wanted(&c, &wanted, &force) {
            emit_log(progress, "content: started beside the code stages");
            let args_bg = c.a.clone();
            let bfp = stage_fp(&c, "content")?;
            let bt0 = Instant::now();
            let bg_prog = progress.cloned();
            let bg_cancel = cancel.cloned();
            let h = thread::spawn(move || -> Result<serde_json::Value> {
                let bg = Ctx::new(args_bg)?;
                run_content(&bg, true, bg_prog.as_ref(), bg_cancel.as_ref())
            });
            beside_handle = Some((bfp, bt0, h));
        }
    }

    let total_s = (t_all.elapsed().as_secs_f64() * 10.0).round() / 10.0;
    emit_log(
        progress,
        format!(
            "all requested stages done in {total_s} s; manifest {}",
            c.manifest.path.display()
        ),
    );
    let summary = build_summary(&c, total_s)?;
    if let Some(sink) = progress {
        sink(ProgressEvent::PipelineDone {
            total_seconds: total_s,
            out_dir: c.out.clone(),
        });
    }
    Ok(summary)
}

fn build_summary(c: &Ctx, total_seconds: f64) -> Result<PipelineSummary> {
    let mut rows = Vec::new();
    let mut json_rows = Vec::new();
    for &s in STAGES {
        if let Some(rec) = c.manifest.stage(s) {
            let secs = rec.get("seconds").and_then(|v| v.as_f64());
            let skipped = rec
                .get("skipped")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            let out = rec
                .get("output")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            rows.push(StageSummaryRow {
                stage: s.to_string(),
                seconds: secs,
                skipped,
                output: out.clone(),
            });
            json_rows.push(json!({
                "stage": s,
                "seconds": secs,
                "skipped": skipped,
                "output": out,
                "finished": rec.get("finished"),
            }));
        }
    }
    let sp = c.p(&["summary.json"]);
    fs::write(
        &sp,
        serde_json::to_string_pretty(&json!({
            "apk_sha256": c.manifest.stage_output("verify"),
            "out": c.out.to_string_lossy(),
            "stages": json_rows,
        }))?,
    )?;
    Ok(PipelineSummary {
        total_seconds,
        out_dir: c.out.clone(),
        summary_path: sp,
        apk_sha256: c.manifest.stage_output("verify").map(str::to_string),
        stages: rows,
    })
}

/// Print the formatted summary table to stdout (matches legacy CLI output).
pub fn print_summary(summary: &PipelineSummary) {
    println!("\nstage      seconds  output (SHA-256)");
    let mut sum = 0.0f64;
    for r in &summary.stages {
        if let Some(x) = r.seconds {
            sum += x;
        }
        let disp = if r.skipped {
            "skipped"
        } else {
            &r.output[..r.output.len().min(16)]
        };
        println!(
            "{:<9} {:>8}  {disp}",
            r.stage,
            r.seconds.map(|v| format!("{v:.1}")).unwrap_or_default()
        );
    }
    println!(
        "{:<9} {:>8.1}  (stages as last run; summary in {})",
        "total",
        sum,
        summary.summary_path.display()
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn normalize_paths_replaces_both_separators() {
        let td = tempdir().unwrap();
        let run = td.path().join("runs").join("g00");
        let run_fwd = run.to_string_lossy().replace('\\', "/");
        let run_bak = run.to_string_lossy().replace('/', "\\");
        let src = td.path().join("src");
        fs::create_dir_all(&src).unwrap();
        fs::write(
            src.join("a.cs"),
            format!("// \"{run_bak}\\assemblies\\X.dll\"\n// {run_fwd}/y\n"),
        )
        .unwrap();
        let n = normalize_paths(&src, &run).unwrap();
        assert!(n >= 2);
        let text = fs::read_to_string(src.join("a.cs")).unwrap();
        assert!(text.contains("<rewind-out>\\assemblies\\X.dll"));
        assert!(text.contains("<rewind-out>/y"));
    }

    #[test]
    fn verify_refuses_unknown_apk() {
        let td = tempdir().unwrap();
        let apk = td.path().join("bad.apk");
        fs::write(&apk, b"not the game").unwrap();
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join("..");
        let cfg = ConvertConfig {
            apk,
            work: td.path().join("work"),
            out: td.path().join("out"),
            port_root: Some(root),
            content_beside: "no".into(),
            no_xr_layer: true,
            ..Default::default()
        };
        let c = Ctx::new(cfg).unwrap();
        let err = run_verify(&c, None, None).unwrap_err().to_string();
        assert!(err.contains("not the supported build"), "got: {err}");
    }
}
