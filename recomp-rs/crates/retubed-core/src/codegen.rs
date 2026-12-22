use anyhow::{bail, Context, Result};
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use walkdir::WalkDir;

pub const CODEGEN: &[(&str, &str, &str)] = &[
    ("Unity.Entities.CodeGen", "Unity.Entities.CodeGen", "entities"),
    ("Unity.Collections.CodeGen", "Unity.Collections.CodeGen", "collections"),
];

pub const EDITOR_DEFINES: &[&str] = &[
    "UNITY_EDITOR",
    "UNITY_EDITOR_64",
    "UNITY_EDITOR_WIN",
    "ENABLE_UNITY_COLLECTIONS_CHECKS",
    "NET_4_6",
    "NET_UNITY_4_8",
    "DEBUG",
    "TRACE",
    "UNITY_ASSERTIONS",
    "UNITY_6000_3_OR_NEWER",
    "UNITY_2023_1_OR_NEWER",
    "UNITY_2022_3_OR_NEWER",
    "UNITY_2021_3_OR_NEWER",
    "UNITY_2021_1_OR_NEWER",
    "UNITY_2020_3_OR_NEWER",
    "UNITY_2019_4_OR_NEWER",
    "UNITY_64",
    "ENABLE_MONO",
    "UNITY_EDITOR_ONLY_COMPILATION",
    "CSHARP_7_3_OR_NEWER",
    "UNITY_DOTS_DEBUG",
];

pub const REFS: &[&str] = &[
    "UnityEngine",
    "UnityEngine.CoreModule",
    "Unity.Entities",
    "Unity.Collections",
    "Unity.Burst",
    "Unity.Properties",
    "Unity.Mathematics",
    "Unity.Collections.LowLevel.ILSupport",
];

pub const CECIL: &[&str] = &["Mono.Cecil", "Mono.Cecil.Rocks", "Mono.Cecil.Pdb"];
pub const BURST_CECIL: &[&str] = &[
    "Unity.Burst.Cecil",
    "Unity.Burst.Cecil.Rocks",
    "Unity.Burst.Cecil.Pdb",
    "Unity.Burst.Cecil.Mdb",
];

#[allow(clippy::too_many_arguments)]
pub fn build_codegen(
    asm: &str,
    src_subdir: &str,
    package_dir: &Path,
    out_dir: &Path,
    csc: &Path,
    player: &Path,
    core_dirs: &[PathBuf],
    cecil_dir: &Path,
    stand_ins: &Path,
    awesome_dir: Option<&Path>,
    log: &dyn Fn(&str),
) -> Result<PathBuf> {
    let out_dir = fs::canonicalize(out_dir).unwrap_or_else(|_| out_dir.to_path_buf());
    let src_dir = package_dir.join(src_subdir);
    let mut srcs: Vec<PathBuf> = WalkDir::new(&src_dir)
        .into_iter()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_file() && e.file_name().to_string_lossy().ends_with(".cs"))
        .map(|e| e.into_path())
        .collect();
    srcs.sort_by_key(|p| p.to_string_lossy().to_uppercase());

    let mut refs: Vec<PathBuf> = Vec::new();
    for d in core_dirs {
        let mut names: Vec<PathBuf> = fs::read_dir(d)
            .with_context(|| format!("read_dir {}", d.display()))?
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.extension().and_then(|e| e.to_str()) == Some("dll"))
            .collect();
        names.sort();
        refs.extend(names);
    }
    for n in REFS {
        let p = player.join(format!("{n}.dll"));
        if p.exists() {
            refs.push(p);
        }
    }
    if let Ok(rd) = fs::read_dir(player) {
        for e in rd.filter_map(|e| e.ok()) {
            let fnm = e.file_name().to_string_lossy().into_owned();
            if fnm.starts_with("UnityEngine.") && fnm.ends_with("Module.dll") {
                refs.push(e.path());
            }
        }
    }
    if asm == "Unity.Burst.CodeGen" {
        for n in BURST_CECIL {
            refs.push(src_dir.join(format!("{n}.dll")));
        }
    } else {
        for n in CECIL {
            refs.push(cecil_dir.join(format!("{n}.dll")));
        }
    }
    refs.push(stand_ins.join("Unity.CompilationPipeline.Common.dll"));
    refs.push(stand_ins.join("editor_stub").join("UnityEditor.CoreModule.dll"));
    if asm != "Unity.Burst.CodeGen" {
        if let Some(ad) = awesome_dir {
            refs.push(ad.join("Unity.Cecil.Awesome.dll"));
        }
    }

    fs::create_dir_all(&out_dir)?;
    let dll = out_dir.join(format!("{asm}.dll"));
    let mut lines = vec![
        "-target:library".to_string(),
        format!("-out:\"{}\"", dll.display()),
        "-nostdlib+".to_string(),
        "-langversion:9.0".to_string(),
        "/unsafe+".to_string(),
        "/deterministic".to_string(),
        "/optimize+".to_string(),
        "/debug:portable".to_string(),
        "/nologo".to_string(),
        "/nowarn:0169,0649,0282,1701,1702,0618".to_string(),
        "/preferreduilang:en-US".to_string(),
    ];
    for d in EDITOR_DEFINES {
        lines.push(format!("-define:{d}"));
    }
    let mut seen = BTreeSet::new();
    for r in refs {
        if r.exists() && seen.insert(r.clone()) {
            lines.push(format!("-r:\"{}\"", r.display()));
        }
    }
    for s in &srcs {
        lines.push(format!("\"{}\"", s.display()));
    }
    let rsp = out_dir.join(format!("{asm}.rsp"));
    fs::write(&rsp, lines.join("\n") + "\n")?;
    let log_path = out_dir.join(format!("{asm}.log"));
    let out = Command::new("dotnet")
        .arg(csc)
        .arg("-noconfig")
        .arg(format!("@{}", rsp.display()))
        .current_dir(&out_dir)
        .output()
        .context("run csc for codegen")?;
    let mut log_bytes = out.stdout;
    log_bytes.extend_from_slice(&out.stderr);
    let log_text = String::from_utf8_lossy(&log_bytes).into_owned();
    fs::write(&log_path, &log_text)?;
    let err_count = log_text.lines().filter(|l| l.contains(": error ")).count();
    log(&format!("codegen: {asm}: {} sources, errors {err_count}", srcs.len()));
    if !out.status.success() || err_count > 0 {
        bail!("building {asm} failed, see {}", log_path.display());
    }
    Ok(dll)
}
