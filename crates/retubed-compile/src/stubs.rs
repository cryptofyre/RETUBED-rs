use anyhow::{bail, Context, Result};
use rayon::prelude::*;
use retubed_core::dotnet;
use retubed_core::manifest::file_sha256;
use retubed_core::util::empty_dir;
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::process::Command;

#[derive(Debug, Clone)]
pub struct StubsReport {
    pub quietstubs: BTreeMap<String, String>,
    pub dll_sha256: BTreeMap<String, String>,
}

#[allow(clippy::too_many_arguments)]
pub fn run_stubs_stage(
    stubs: &[String],
    recover_stubs_dir: &Path,
    compile_dir: &Path,
    ilpp_dir: &Path,
    stubs_out_dir: &Path,
    final_dlls_dir: &Path,
    tools_dir: &Path,
    tools_src_dir: &Path,
    csc: &Path,
    player: &Path,
    cecil_dir: &Path,
    log: &dyn Fn(&str),
) -> Result<StubsReport> {
    empty_dir(stubs_out_dir)?;
    let qs_tools = tools_dir.join("quietstubs");
    fs::create_dir_all(&qs_tools)?;
    let cecil_dll = cecil_dir.join("Mono.Cecil.dll");
    fs::copy(&cecil_dll, qs_tools.join("Mono.Cecil.dll"))?;

    let qs = dotnet::build_tool(
        tools_src_dir,
        "QuietStubs",
        csc,
        &qs_tools,
        &[cecil_dll],
        None,
        "exe",
        None,
    )?;

    // Copy only Unity's engine module DLLs.
    let eng = tools_dir.join("engine_modules");
    empty_dir(&eng)?;
    for entry in fs::read_dir(player)? {
        let e = entry?;
        let fnm = e.file_name().to_string_lossy().into_owned();
        if fnm == "UnityEngine.dll"
            || (fnm.starts_with("UnityEngine.") && fnm.ends_with("Module.dll"))
        {
            fs::copy(e.path(), eng.join(&fnm))?;
        }
    }

    let rec_list: Vec<(String, String)> = stubs
        .par_iter()
        .map(|n| -> Result<(String, String)> {
            let src = recover_stubs_dir.join(format!("{n}.dll"));
            let dst = stubs_out_dir.join(format!("{n}.dll"));
            let out = Command::new("dotnet")
                .arg(&qs)
                .arg(&src)
                .arg(&dst)
                .arg(&eng)
                .output()
                .with_context(|| format!("run QuietStubs on {n}"))?;
            let stdout = String::from_utf8_lossy(&out.stdout);
            let stderr = String::from_utf8_lossy(&out.stderr);
            if !out.status.success() {
                bail!("QuietStubs failed on {n}:\n{stdout}{stderr}");
            }
            let last = stdout
                .trim()
                .lines()
                .last()
                .unwrap_or("")
                .to_string();
            Ok((n.clone(), last))
        })
        .collect::<Result<Vec<_>>>()?;

    let quietstubs: BTreeMap<String, String> = rec_list.into_iter().collect();

    empty_dir(final_dlls_dir)?;
    let mut compile_dlls: Vec<String> = fs::read_dir(compile_dir)?
        .filter_map(|e| e.ok())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.ends_with(".dll"))
        .collect();
    compile_dlls.sort();
    for fnm in &compile_dlls {
        let ilpp_cand = ilpp_dir.join(fnm);
        let src = if ilpp_cand.is_file() {
            ilpp_cand
        } else {
            compile_dir.join(fnm)
        };
        fs::copy(&src, final_dlls_dir.join(fnm))?;
    }
    for n in stubs {
        let fnm = format!("{n}.dll");
        fs::copy(stubs_out_dir.join(&fnm), final_dlls_dir.join(&fnm))?;
    }

    let final_names: Vec<String> = fs::read_dir(final_dlls_dir)?
        .filter_map(|e| e.ok())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    let hashes: Vec<(String, String)> = final_names
        .par_iter()
        .map(|fnm| -> Result<(String, String)> {
            let h = file_sha256(&final_dlls_dir.join(fnm))?;
            Ok((fnm.clone(), h))
        })
        .collect::<Result<Vec<_>>>()?;
    let dll_sha256: BTreeMap<String, String> = hashes.into_iter().collect();

    log(&format!(
        "stubs: {} stubs quieted; {} DLLs in {}",
        quietstubs.len(),
        dll_sha256.len(),
        final_dlls_dir.display()
    ));

    Ok(StubsReport {
        quietstubs,
        dll_sha256,
    })
}
