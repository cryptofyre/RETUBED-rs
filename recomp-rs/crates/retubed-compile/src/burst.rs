use anyhow::{bail, Context, Result};
use retubed_core::manifest::{file_sha256, text_digest, tree_digest};
use retubed_core::util::empty_dir;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;

const BURST_BACKEND: &str = "burst-llvm-19";
const BURST_FP_VERSION: &str = "burst-aot-v1";
const GENERIC_WRAPPERS: &[&str] = &[
    "UnityEngine.CoreModule",
    "Unity.Entities",
    "Unity.Collections",
];

#[derive(Debug, Clone)]
pub struct BurstAotOptions {
    pub bcl: PathBuf,
    pub empty_player: PathBuf,
    pub dlls_dir: PathBuf,
    pub vendor_managed_dir: Option<PathBuf>,
    pub out_dir: PathBuf,
    pub force: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct BurstAotReport {
    pub dll_path: PathBuf,
    pub total_methods: usize,
    pub per_assembly: BTreeMap<String, usize>,
    pub seconds: f64,
    pub cached: bool,
    pub dll_bytes: u64,
}

#[derive(Deserialize)]
struct ScriptingAssembliesFile {
    #[serde(default)]
    names: Vec<String>,
}

/// Locate Burst's standalone compiler (`bcl.exe` on Windows, `bcl` elsewhere) inside `unity_packages`.
pub fn find_bcl(unity_packages: Option<&Path>) -> Option<PathBuf> {
    let pk = unity_packages?;
    let exe = if cfg!(windows) { "bcl.exe" } else { "bcl" };
    let cand = pk.join("com.unity.burst").join(".Runtime").join(exe);
    cand.is_file().then_some(cand)
}

/// Return true if either a prebuilt `Unity.Burst.CodeGen.dll` or its package sources exist.
pub fn has_burst_codegen(ilpp_codegen: Option<&Path>, unity_packages: Option<&Path>) -> bool {
    if let Some(cg) = ilpp_codegen {
        if cg.join("Unity.Burst.CodeGen.dll").is_file() {
            return true;
        }
    }
    if let Some(pk) = unity_packages {
        if pk
            .join("com.unity.burst")
            .join("Unity.Burst.CodeGen")
            .join("BurstILPostProcessor.cs")
            .is_file()
        {
            return true;
        }
    }
    false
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

fn format_rsp_arg(flag: &str, value: &str) -> String {
    if value.contains(' ') || value.contains('\t') {
        format!("\"{flag}={value}\"")
    } else {
        format!("{flag}={value}")
    }
}

fn format_rsp_path(flag: &str, path: &Path) -> String {
    let clean = strip_verbatim(path.to_path_buf());
    format_rsp_arg(flag, &clean.to_string_lossy())
}

/// Build the `bcl.exe +burstc @burst.rsp` response file content for Windows Mono standalone player.
/// Intentionally omits `--enable-direct-external-linking` (IL2CPP-only; fails LLVM verification on Mono).
pub fn build_response_file(
    out_base: &Path,
    temp_dir: &Path,
    staging_dir: &Path,
    root_assemblies: &[String],
) -> String {
    let mut lines = vec![
        "--platform=Windows".to_string(),
        format!("--backend={BURST_BACKEND}"),
        "--target=X64_SSE2".to_string(),
        "--target=AVX2".to_string(),
        "--opt-level=3".to_string(),
        "--float-precision=Standard".to_string(),
        "--global-safety-checks-setting=Off".to_string(),
        "--target-framework=NetFramework".to_string(),
        format_rsp_path("--output", out_base),
        format_rsp_path("--temp-folder", temp_dir),
        format_rsp_path("--assembly-folder", staging_dir),
    ];
    let mut seen = BTreeSet::new();
    for name in root_assemblies {
        let key = name.to_ascii_lowercase();
        if seen.insert(key) {
            lines.push(format_rsp_arg("--root-assembly", name));
        }
    }
    lines.join("\n") + "\n"
}

fn extract_method_assembly(line: &str) -> Option<String> {
    let body = line.strip_prefix("--method=")?;
    let type_part = body.split("::").next()?;
    let outer = type_part
        .rsplit(", Version=")
        .nth(1)
        .and_then(|before| before.rsplit(", ").next())
        .map(str::trim)
        .filter(|s| !s.is_empty());

    if let Some(outer_name) = outer {
        if GENERIC_WRAPPERS.contains(&outer_name) {
            if let Some(idx) = type_part.find("[[") {
                let inner = &type_part[idx + 2..];
                // Stop at the matching first generic argument boundary before outer `, Version=`.
                if let Some(ver_idx) = inner.find(", Version=") {
                    if let Some(asm_name) = inner[..ver_idx].rsplit(", ").next() {
                        let trimmed = asm_name.trim();
                        if !trimmed.is_empty() {
                            return Some(trimmed.to_string());
                        }
                    }
                }
            }
        }
        return Some(outer_name.to_string());
    }
    None
}

/// Parse `lib_burst_generated.txt` and return `(total_methods, per_assembly_counts)`.
pub fn parse_burst_manifest(text: &str) -> (usize, BTreeMap<String, usize>) {
    let mut total = 0usize;
    let mut per_assembly: BTreeMap<String, usize> = BTreeMap::new();
    for line in text.lines() {
        let trimmed = line.trim();
        if !trimmed.starts_with("--method=") {
            continue;
        }
        total += 1;
        let asm = extract_method_assembly(trimmed).unwrap_or_else(|| "unknown".to_string());
        *per_assembly.entry(asm).or_insert(0) += 1;
    }
    (total, per_assembly)
}

fn find_player_data_dir(empty_player: &Path) -> Result<PathBuf> {
    let mut datas: Vec<PathBuf> = fs::read_dir(empty_player)
        .with_context(|| format!("read empty_player dir {}", empty_player.display()))?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| {
            p.is_dir()
                && p.file_name()
                    .and_then(|n| n.to_str())
                    .map(|s| s.ends_with("_Data"))
                    .unwrap_or(false)
        })
        .collect();
    datas.sort();
    match datas.len() {
        1 => Ok(datas.remove(0)),
        0 => bail!("no *_Data directory found in empty_player {}", empty_player.display()),
        n => bail!("expected 1 *_Data directory in empty_player {}, found {n}", empty_player.display()),
    }
}

fn copy_dlls(src_dir: &Path, dst_dir: &Path) -> Result<Vec<String>> {
    let mut names = Vec::new();
    let mut entries: Vec<PathBuf> = fs::read_dir(src_dir)
        .with_context(|| format!("read DLL dir {}", src_dir.display()))?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| {
            p.is_file()
                && p.extension()
                    .and_then(|e| e.to_str())
                    .map(|s| s.eq_ignore_ascii_case("dll"))
                    .unwrap_or(false)
        })
        .collect();
    entries.sort();
    for src in entries {
        if let Some(fname) = src.file_name().and_then(|n| n.to_str()) {
            fs::copy(&src, dst_dir.join(fname)).with_context(|| {
                format!("stage DLL {} -> {}", src.display(), dst_dir.join(fname).display())
            })?;
            names.push(fname.to_string());
        }
    }
    Ok(names)
}

fn format_summary_counts(per_assembly: &BTreeMap<String, usize>) -> String {
    let mut parts = Vec::new();
    let mut game_sum = 0usize;
    for key in ["FootlongAI", "Footlong.Ballistics", "Footlong"] {
        if let Some(&n) = per_assembly.get(key) {
            parts.push(format!("{key}: {n}"));
            game_sum += n;
        }
    }
    let total: usize = per_assembly.values().sum();
    let pkg = total.saturating_sub(game_sum);
    parts.push(format!("packages: {pkg}"));
    parts.join(", ")
}

/// Compile game and Unity package `[BurstCompile]` entry points into a native x64 SSE2+AVX2
/// `lib_burst_generated.dll` using standalone `bcl.exe +burstc`.
pub fn run_burst_aot(opts: &BurstAotOptions, log: &dyn Fn(&str)) -> Result<BurstAotReport> {
    let t0 = Instant::now();
    let bcl = strip_verbatim(fs::canonicalize(&opts.bcl).unwrap_or_else(|_| opts.bcl.clone()));
    if !bcl.is_file() {
        bail!("Burst compiler not found: {}", bcl.display());
    }
    let data_dir = find_player_data_dir(&opts.empty_player)?;
    let managed_dir = data_dir.join("Managed");
    let sa_path = data_dir.join("ScriptingAssemblies.json");
    if !managed_dir.is_dir() {
        bail!("player Managed directory missing: {}", managed_dir.display());
    }
    if !sa_path.is_file() {
        bail!("ScriptingAssemblies.json missing: {}", sa_path.display());
    }
    if !opts.dlls_dir.is_dir() {
        bail!("compiled DLLs directory missing: {}", opts.dlls_dir.display());
    }

    let out_dir = strip_verbatim(opts.out_dir.clone());
    fs::create_dir_all(&out_dir)?;
    let out_base = out_dir.join("lib_burst_generated");
    let dll_path = out_dir.join("lib_burst_generated.dll");
    let txt_path = out_dir.join("lib_burst_generated.txt");
    let fp_path = out_dir.join("burst.fp");

    let vendor_digest = match opts.vendor_managed_dir.as_deref() {
        Some(v) if v.is_dir() => tree_digest(v, Some(&[".dll"]))?.0,
        _ => "none".to_string(),
    };
    let fp = text_digest(&[
        BURST_FP_VERSION,
        &file_sha256(&bcl)?,
        &tree_digest(&managed_dir, Some(&[".dll"]))?.0,
        &tree_digest(&opts.dlls_dir, Some(&[".dll"]))?.0,
        &vendor_digest,
        &file_sha256(&sa_path)?,
    ]);

    if !opts.force && dll_path.is_file() && txt_path.is_file() {
        if let Ok(saved) = fs::read_to_string(&fp_path) {
            if saved.trim() == fp {
                let text = fs::read_to_string(&txt_path)?;
                let (total_methods, per_assembly) = parse_burst_manifest(&text);
                let dll_bytes = fs::metadata(&dll_path)?.len();
                let mb = dll_bytes as f64 / (1024.0 * 1024.0);
                log(&format!(
                    "burst aot: cached {total_methods} entry points ({}) in lib_burst_generated.dll ({mb:.2} MB)",
                    format_summary_counts(&per_assembly)
                ));
                return Ok(BurstAotReport {
                    dll_path,
                    total_methods,
                    per_assembly,
                    seconds: (t0.elapsed().as_secs_f64() * 10.0).round() / 10.0,
                    cached: true,
                    dll_bytes,
                });
            }
        }
    }

    let staging_dir = out_dir.join("staging");
    let tmp_dir = out_dir.join("tmp");
    empty_dir(&staging_dir)?;
    empty_dir(&tmp_dir)?;

    copy_dlls(&managed_dir, &staging_dir)?;
    if let Some(v) = opts.vendor_managed_dir.as_deref() {
        if v.is_dir() {
            copy_dlls(v, &staging_dir)?;
        }
    }
    let added_dlls = copy_dlls(&opts.dlls_dir, &staging_dir)?;

    let sa: ScriptingAssembliesFile =
        serde_json::from_str(&fs::read_to_string(&sa_path).context("read ScriptingAssemblies.json")?)?;
    let mut roots = Vec::new();
    let mut seen = BTreeSet::new();
    for name in sa.names {
        if staging_dir.join(&name).is_file() && seen.insert(name.to_ascii_lowercase()) {
            roots.push(name);
        }
    }
    for name in added_dlls {
        if seen.insert(name.to_ascii_lowercase()) {
            roots.push(name);
        }
    }

    // Remove any stale output before invoking bcl.exe.
    let _ = fs::remove_file(&dll_path);
    let _ = fs::remove_file(&txt_path);

    let rsp_path = out_dir.join("burst.rsp");
    let rsp_text = build_response_file(&out_base, &tmp_dir, &staging_dir, &roots);
    fs::write(&rsp_path, rsp_text)?;

    let out = Command::new(&bcl)
        .arg("+burstc")
        .arg(format!("@{}", rsp_path.display()))
        .output()
        .with_context(|| format!("run Burst compiler {}", bcl.display()))?;

    let mut log_bytes = out.stdout;
    log_bytes.extend_from_slice(&out.stderr);
    let log_text = String::from_utf8_lossy(&log_bytes).into_owned();
    let log_path = out_dir.join("burst.log");
    fs::write(&log_path, &log_text)?;

    if !out.status.success() || !dll_path.is_file() {
        let errs: Vec<&str> = log_text
            .lines()
            .filter(|l| {
                let low = l.to_ascii_lowercase();
                low.contains("error") || low.contains("bc1") || low.contains("exception")
            })
            .take(8)
            .collect();
        let detail = if errs.is_empty() {
            String::new()
        } else {
            format!("\n  {}", errs.join("\n  "))
        };
        bail!(
            "Burst AOT compilation failed (exit {:?}), see {}{}",
            out.status.code(),
            log_path.display(),
            detail
        );
    }

    let manifest_text = fs::read_to_string(&txt_path).unwrap_or_default();
    let (total_methods, per_assembly) = parse_burst_manifest(&manifest_text);
    let dll_bytes = fs::metadata(&dll_path)?.len();
    let seconds = (t0.elapsed().as_secs_f64() * 10.0).round() / 10.0;
    fs::write(&fp_path, format!("{fp}\n"))?;

    // Reclaim temporary LLVM IR / staged DLL space after a successful build.
    let _ = fs::remove_dir_all(&tmp_dir);
    let _ = fs::remove_dir_all(&staging_dir);

    let mb = dll_bytes as f64 / (1024.0 * 1024.0);
    log(&format!(
        "burst aot: compiled {total_methods} entry points ({}) into lib_burst_generated.dll ({mb:.2} MB) in {seconds:.1} s",
        format_summary_counts(&per_assembly)
    ));

    Ok(BurstAotReport {
        dll_path,
        total_methods,
        per_assembly,
        seconds,
        cached: false,
        dll_bytes,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn find_bcl_and_codegen_detection() {
        let td = tempdir().unwrap();
        assert!(find_bcl(Some(td.path())).is_none());
        assert!(!has_burst_codegen(None, Some(td.path())));

        let exe = if cfg!(windows) { "bcl.exe" } else { "bcl" };
        let bcl = td.path().join("com.unity.burst").join(".Runtime").join(exe);
        fs::create_dir_all(bcl.parent().unwrap()).unwrap();
        fs::write(&bcl, b"fake").unwrap();
        assert_eq!(find_bcl(Some(td.path())).as_deref(), Some(bcl.as_path()));

        let cg_src = td
            .path()
            .join("com.unity.burst")
            .join("Unity.Burst.CodeGen")
            .join("BurstILPostProcessor.cs");
        fs::create_dir_all(cg_src.parent().unwrap()).unwrap();
        fs::write(&cg_src, b"//").unwrap();
        assert!(has_burst_codegen(None, Some(td.path())));
    }

    #[test]
    fn response_file_flags_dedup_and_spaces() {
        let rsp = build_response_file(
            Path::new(r"C:\My Work\burst\lib_burst_generated"),
            Path::new(r"C:\My Work\burst\tmp"),
            Path::new(r"C:\no_spaces\staging"),
            &[
                "FootlongAI.dll".into(),
                "footlongai.dll".into(),
                "Footlong.Ballistics.dll".into(),
            ],
        );
        assert!(rsp.contains("--platform=Windows\n"));
        assert!(rsp.contains("--backend=burst-llvm-19\n"));
        assert!(rsp.contains("--target=X64_SSE2\n"));
        assert!(rsp.contains("--target=AVX2\n"));
        assert!(rsp.contains("--target-framework=NetFramework\n"));
        assert!(!rsp.contains("--enable-direct-external-linking"));
        assert!(rsp.contains("\"--output=C:\\My Work\\burst\\lib_burst_generated\"\n"));
        assert!(rsp.contains("--assembly-folder=C:\\no_spaces\\staging\n"));
        assert_eq!(rsp.matches("--root-assembly=").count(), 2);
    }

    #[test]
    fn parse_burst_manifest_attributes_generic_jobs() {
        let sample = "\
Library: C:\\out\\lib_burst_generated
--platform=Windows
--method=Unity.Jobs.IJobParallelForExtensions+ParallelForJobStruct`1[[FootlongAI.AddSensorObservations, FootlongAI, Version=0.0.0.0, Culture=neutral, PublicKeyToken=null]], UnityEngine.CoreModule, Version=0.0.0.0, Culture=neutral, PublicKeyToken=null::Execute(System.IntPtr, mscorlib)--aaaa
--method=Unity.Entities.JobChunkExtensions+JobChunkProducer`1[[Footlong.Ballistics.ResolveHitsJob, Footlong.Ballistics, Version=0.0.0.0, Culture=neutral, PublicKeyToken=null]], Unity.Entities, Version=0.0.0.0, Culture=neutral, PublicKeyToken=null::Execute(System.IntPtr, mscorlib)--bbbb
--method=FootlongAI.SensorRaycastSystem, FootlongAI, Version=0.0.0.0, Culture=neutral, PublicKeyToken=null::__codegen__OnUpdate(System.IntPtr, mscorlib)--cccc
--method=Unity.Rendering.RenderMeshPostProcessSystem, Unity.Entities.Graphics, Version=0.0.0.0, Culture=neutral, PublicKeyToken=null::__codegen__OnUpdate(System.IntPtr, mscorlib)--dddd
";
        let (total, map) = parse_burst_manifest(sample);
        assert_eq!(total, 4);
        assert_eq!(map.get("FootlongAI"), Some(&2));
        assert_eq!(map.get("Footlong.Ballistics"), Some(&1));
        assert_eq!(map.get("Unity.Entities.Graphics"), Some(&1));
    }
}
