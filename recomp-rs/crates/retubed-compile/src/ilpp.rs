use anyhow::{bail, Context, Result};
use rayon::prelude::*;
use regex::Regex;
use retubed_core::codegen;
use retubed_core::config::AssembliesDesc;
use retubed_core::dotnet;
use retubed_core::util::empty_dir;
use serde::Serialize;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::LazyLock;

pub const ILPP_ALL: &[&str] = &[
    "Unity.Entities.CodeGen",
    "Unity.Collections.CodeGen",
    "Unity.Burst.CodeGen",
];

static REF_LINE_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"(?m)^-r:"(.+)"$"#).unwrap());
static FWD_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r" method static \S+ __codegen__On\w*\(").unwrap());

#[derive(Debug, Clone, Serialize)]
pub struct IlppAsmResult {
    pub processed_by: Vec<String>,
    pub burst_stub_lines: usize,
    pub forwarders: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct IlppReport {
    pub assemblies: BTreeMap<String, IlppAsmResult>,
    pub forwarders: usize,
    pub burst: String,
}

pub fn ilpp_codegen_names(burst: &str) -> Vec<&'static str> {
    ILPP_ALL
        .iter()
        .copied()
        .filter(|&n| n != "Unity.Burst.CodeGen" || burst != "off")
        .collect()
}

pub fn metadata_counts(surface_tool: &Path, dll: &Path) -> Result<(usize, usize)> {
    let out = Command::new("dotnet")
        .arg(surface_tool)
        .arg("surface")
        .arg(dll)
        .arg("--all")
        .output()
        .with_context(|| format!("run MetaSurface on {}", dll.display()))?;
    if !out.status.success() {
        bail!(
            "MetaSurface failed on {}: {}",
            dll.display(),
            String::from_utf8_lossy(&out.stderr)
        );
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let mut burst = 0usize;
    let mut fwd = 0usize;
    for line in text.lines() {
        if line.contains("$BurstDirectCall")
            || line.contains("$BurstManaged")
            || line.contains("$BurstDirectCallInitializer")
            || line.contains("$PostfixBurstDelegate")
        {
            burst += 1;
        }
        if FWD_RE.is_match(line) {
            fwd += 1;
        }
    }
    Ok((burst, fwd))
}

#[allow(clippy::too_many_arguments)]
pub fn run_ilpp_stage(
    compile_dir: &Path,
    outd: &Path,
    tools_dir: &Path,
    tools_src_dir: &Path,
    csc: &Path,
    player: &Path,
    core_dirs: &[PathBuf],
    ilpp_codegen_dir: Option<&Path>,
    unity_packages_dir: Option<&Path>,
    ilpp_probes: &[PathBuf],
    cecil_dir: Option<&Path>,
    burst_mode: &str,
    desc: &AssembliesDesc,
    log: &dyn Fn(&str),
) -> Result<IlppReport> {
    empty_dir(outd)?;

    let ns_dll = core_dirs
        .iter()
        .map(|d| d.join("netstandard.dll"))
        .find(|p| p.is_file());
    let common = dotnet::build_tool(
        tools_src_dir,
        "Unity.CompilationPipeline.Common",
        csc,
        tools_dir,
        &[],
        Some("ilpp/CompilationPipelineCommon.cs"),
        "library",
        ns_dll.as_deref(),
    )?;
    let stub_dir = tools_dir.join("editor_stub");
    dotnet::build_tool(
        tools_src_dir,
        "UnityEditor.CoreModule",
        csc,
        &stub_dir,
        &[],
        Some("ilpp/UnityEditorCoreModuleStub.cs"),
        "library",
        ns_dll.as_deref(),
    )?;
    let host = dotnet::build_tool(
        tools_src_dir,
        "IlppHost",
        csc,
        tools_dir,
        &[common],
        Some("ilpp/IlppHost.cs"),
        "exe",
        None,
    )?;
    let surface = dotnet::build_tool(
        tools_src_dir,
        "MetaSurface",
        csc,
        tools_dir,
        &[],
        None,
        "exe",
        None,
    )?;

    let codegen_dir = if let Some(cg) = ilpp_codegen_dir {
        fs::canonicalize(cg).unwrap_or_else(|_| cg.to_path_buf())
    } else {
        let pk = unity_packages_dir.context("ilpp needs --ilpp-codegen or --unity-packages")?;
        let cd = tools_dir.join("codegen");
        let cec = cecil_dir.context("Mono.Cecil.dll not found for building CodeGen")?;
        let awesome = pk.join("com.unity.entities").join("Unity.Entities.CodeGen");
        for &(asm, subdir, key) in codegen::CODEGEN {
            let pkg_folder = match key {
                "entities" => pk.join("com.unity.entities"),
                "collections" => pk.join("com.unity.collections"),
                "burst" => pk.join("com.unity.burst"),
                "cecil" => pk.join("com.unity.nuget.mono-cecil"),
                _ => bail!("unknown package key {key}"),
            };
            codegen::build_codegen(
                asm,
                subdir,
                &pkg_folder,
                &cd,
                csc,
                player,
                core_dirs,
                cec,
                tools_dir,
                Some(&awesome),
                log,
            )?;
        }
        if burst_mode != "off" {
            let burst_pkg = pk.join("com.unity.burst");
            codegen::build_codegen(
                "Unity.Burst.CodeGen",
                "Unity.Burst.CodeGen",
                &burst_pkg,
                &cd,
                csc,
                player,
                core_dirs,
                cec,
                tools_dir,
                None,
                log,
            )?;
        }
        cd
    };

    let mut probes = vec![tools_dir.to_path_buf(), stub_dir];
    probes.extend(ilpp_probes.iter().cloned());
    probes.push(player.to_path_buf());

    let cg_names = ilpp_codegen_names(burst_mode);
    let entries: Vec<_> = desc
        .assemblies
        .iter()
        .filter(|e| compile_dir.join(format!("{}.dll", e.name)).is_file())
        .cloned()
        .collect();

    // Run IlppHost + MetaSurface in parallel across all compiled assemblies.
    let per_asm: Vec<(String, IlppAsmResult, Vec<String>)> = entries
        .par_iter()
        .map(|entry| -> Result<(String, IlppAsmResult, Vec<String>)> {
            let asm = &entry.name;
            let dll = compile_dir.join(format!("{asm}.dll"));
            let pdb = compile_dir.join(format!("{asm}.pdb"));
            let rsp_text = fs::read_to_string(compile_dir.join(format!("{asm}.rsp")))?;
            let refs: Vec<String> = REF_LINE_RE
                .captures_iter(&rsp_text)
                .map(|c| c[1].to_string())
                .collect();
            let defines: Vec<String> = desc
                .defines
                .iter()
                .filter(|d| !entry.defines_remove.contains(d))
                .chain(entry.defines_add.iter())
                .cloned()
                .collect();
            let rf = outd.join(format!("{asm}.refs"));
            let df = outd.join(format!("{asm}.defines"));
            fs::write(&rf, refs.join("\n") + "\n")?;
            fs::write(&df, defines.join("\n") + "\n")?;

            let mut cmd = Command::new("dotnet");
            cmd.arg(&host)
                .arg("--in")
                .arg(&dll)
                .arg("--pdb")
                .arg(&pdb)
                .arg("--out")
                .arg(outd)
                .arg("--refs-file")
                .arg(&rf)
                .arg("--defines-file")
                .arg(&df);
            for n in &cg_names {
                cmd.arg("--ilpp").arg(codegen_dir.join(format!("{n}.dll")));
            }
            for p in &probes {
                cmd.arg("--probe").arg(p);
            }
            if burst_mode == "fallback" {
                cmd.env("UNITY_BURST_ENABLE_MANAGED_FALLBACKS_IN_PLAYER_BUILDS", "1");
            }

            let out = cmd
                .output()
                .with_context(|| format!("run IlppHost for {asm}"))?;
            let stdout = String::from_utf8_lossy(&out.stdout);
            let stderr = String::from_utf8_lossy(&out.stderr);
            let log_file = outd.join(format!("{asm}.log"));
            fs::write(&log_file, format!("{stdout}{stderr}"))?;
            if !out.status.success() {
                bail!("IL post-processing of {asm} failed, see {}", log_file.display());
            }

            let changed: Vec<String> = stdout
                .lines()
                .filter(|l| l.ends_with("bytes)"))
                .filter_map(|l| l.split(':').next())
                .map(|x| x.rsplit('.').next().unwrap_or(x).to_string())
                .collect();
            let (burst_stub_lines, forwarders) =
                metadata_counts(&surface, &outd.join(format!("{asm}.dll")))?;
            if burst_mode == "off" && burst_stub_lines > 0 {
                bail!(
                    "ilpp: {asm} has {burst_stub_lines} Burst direct-call members although Burst's post-processor was not run"
                );
            }
            Ok((
                asm.clone(),
                IlppAsmResult {
                    processed_by: changed.clone(),
                    burst_stub_lines,
                    forwarders,
                },
                changed,
            ))
        })
        .collect::<Result<Vec<_>>>()?;

    let mut results = BTreeMap::new();
    let mut total_fwd = 0usize;
    for (asm, r, changed) in per_asm {
        if !changed.is_empty() {
            log(&format!(
                "ilpp: {asm:<36} {}; forwarders {}, Burst stub members {}",
                r.processed_by.join(", "),
                r.forwarders,
                r.burst_stub_lines
            ));
        }
        total_fwd += r.forwarders;
        results.insert(asm, r);
    }
    log(&format!("ilpp: ISystem forwarders in all: {total_fwd}"));

    Ok(IlppReport {
        assemblies: results,
        forwarders: total_fwd,
        burst: burst_mode.to_string(),
    })
}
