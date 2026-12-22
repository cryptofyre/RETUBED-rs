use anyhow::{bail, Context, Result};
use regex::Regex;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::LazyLock;

static RT_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^Microsoft\.NETCore\.App (\d+)\.(\d+)\.(\d+)\S* \[(.+)\]$").unwrap()
});

/// `{major: ((major, minor, patch), runtime_dir)}` of installed `Microsoft.NETCore.App` runtimes.
pub fn runtimes() -> BTreeMap<u32, ((u32, u32, u32), PathBuf)> {
    let out = match Command::new("dotnet").arg("--list-runtimes").output() {
        Ok(o) if o.status.success() => String::from_utf8_lossy(&o.stdout).into_owned(),
        _ => return BTreeMap::new(),
    };
    let mut res: BTreeMap<u32, ((u32, u32, u32), PathBuf)> = BTreeMap::new();
    for line in out.lines() {
        if let Some(c) = RT_RE.captures(line.trim()) {
            let maj: u32 = c[1].parse().unwrap_or(0);
            let min: u32 = c[2].parse().unwrap_or(0);
            let pat: u32 = c[3].parse().unwrap_or(0);
            let ver = (maj, min, pat);
            let dir = PathBuf::from(&c[4]).join(format!("{maj}.{min}.{pat}"));
            if res.get(&maj).map_or(true, |(cur, _)| *cur < ver) {
                res.insert(maj, (ver, dir));
            }
        }
    }
    res
}

pub fn csc_runtime_major(csc: &Path) -> Option<u32> {
    let rc = csc.parent()?.join("csc.runtimeconfig.json");
    let text = fs::read_to_string(rc).ok()?;
    let v: serde_json::Value = serde_json::from_str(&text).ok()?;
    let ver = v.get("runtimeOptions")?.get("framework")?.get("version")?.as_str()?;
    ver.split('.').next()?.parse().ok()
}

pub fn find_csc(roslyn: &Path) -> Result<PathBuf> {
    let cands = [
        roslyn.join("csc.dll"),
        roslyn.join("bincore").join("csc.dll"),
        roslyn.join("tasks").join("netcore").join("bincore").join("csc.dll"),
    ];
    for p in cands {
        if p.is_file() {
            return Ok(fs::canonicalize(&p).unwrap_or(p));
        }
    }
    bail!(
        "no csc.dll under {} (expected an unpacked Microsoft.Net.Compilers.Toolset package)",
        roslyn.display()
    );
}

pub fn check_csc(csc: &Path) -> Result<()> {
    let need = csc_runtime_major(csc);
    let have = runtimes();
    if let Some(n) = need {
        if !have.keys().any(|&m| m >= n) {
            let installed: Vec<u32> = have.keys().copied().collect();
            bail!(
                "{} needs the .NET {n} runtime (or newer); installed: {:?}",
                csc.display(),
                installed
            );
        }
    }
    Ok(())
}

/// Compile `tools_src_dir/<src_rel>` (default `<name>.cs`) into `out_dir/<name>.dll`.
#[allow(clippy::too_many_arguments)]
pub fn build_tool(
    tools_src_dir: &Path,
    name: &str,
    csc: &Path,
    out_dir: &Path,
    extra_refs: &[PathBuf],
    src_rel: Option<&str>,
    target: &str,
    netstandard: Option<&Path>,
) -> Result<PathBuf> {
    let src = match src_rel {
        Some(r) => {
            let mut p = tools_src_dir.to_path_buf();
            for seg in r.split('/') {
                p.push(seg);
            }
            p
        }
        None => tools_src_dir.join(format!("{name}.cs")),
    };
    fs::create_dir_all(out_dir)?;
    let dll = out_dir.join(format!("{name}.dll"));
    let have = runtimes();
    let (&major, &(_, ref rdir)) = have
        .iter()
        .next_back()
        .context("no .NET runtime found (dotnet --list-runtimes)")?;

    let mut refs: Vec<PathBuf> = if let Some(ns) = netstandard {
        vec![ns.to_path_buf()]
    } else {
        const NAMES: &[&str] = &[
            "System.Private.CoreLib",
            "System.Runtime",
            "System.Console",
            "System.Collections",
            "System.Collections.Immutable",
            "System.Linq",
            "System.Reflection.Metadata",
            "System.IO.MemoryMappedFiles",
            "netstandard",
            "System.Runtime.Loader",
        ];
        NAMES.iter().map(|n| rdir.join(format!("{n}.dll"))).collect()
    };
    refs.extend(extra_refs.iter().cloned());

    let rsp = out_dir.join(format!("{name}.rsp"));
    let mut lines = vec![
        "-nologo".to_string(),
        "-nostdlib+".to_string(),
        "-optimize+".to_string(),
        "-deterministic".to_string(),
        "-langversion:latest".to_string(),
        format!("-target:{target}"),
        format!("-out:\"{}\"", dll.display()),
    ];
    for r in refs {
        if r.exists() {
            lines.push(format!("-r:\"{}\"", r.display()));
        }
    }
    lines.push(format!("\"{}\"", src.display()));
    let text = lines.join("\n") + "\n";

    let up_to_date = dll.exists()
        && rsp.exists()
        && fs::metadata(&dll)
            .and_then(|d| d.modified())
            .ok()
            .zip(fs::metadata(&src).and_then(|s| s.modified()).ok())
            .map_or(false, |(dm, sm)| dm >= sm)
        && fs::read_to_string(&rsp).ok().as_deref() == Some(text.as_str());
    if up_to_date {
        return Ok(dll);
    }

    fs::write(&rsp, &text)?;
    let out = Command::new("dotnet")
        .arg(csc)
        .arg("-noconfig")
        .arg(format!("@{}", rsp.display()))
        .output()
        .context("invoke dotnet csc for helper tool")?;
    if !out.status.success() {
        bail!(
            "building {name} failed:\n{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
    }
    if target == "exe" {
        let rc = serde_json::json!({
            "runtimeOptions": {
                "tfm": format!("net{major}.0"),
                "rollForward": "Major",
                "framework": {
                    "name": "Microsoft.NETCore.App",
                    "version": format!("{major}.0.0")
                }
            }
        });
        fs::write(
            out_dir.join(format!("{name}.runtimeconfig.json")),
            serde_json::to_string_pretty(&rc)?,
        )?;
    }
    Ok(dll)
}
