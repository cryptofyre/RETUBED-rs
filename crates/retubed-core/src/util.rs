use anyhow::{Context, Result};
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

/// Locate the support/runtime directory under `port_root` (`runtime/` first, falling back to legacy `recomp/`).
pub fn runtime_dir(port_root: &Path) -> PathBuf {
    let rt = port_root.join("runtime");
    if rt.join("supported.json").is_file() || rt.is_dir() {
        rt
    } else {
        port_root.join("recomp")
    }
}

pub fn log_line(msg: &str) {
    let ts = chrono::Local::now().format("%H:%M:%S");
    let _ = writeln!(io::stdout(), "{ts} {msg}");
    let _ = io::stdout().flush();
}

pub fn empty_dir(dir: &Path) -> Result<()> {
    if dir.is_dir() {
        fs::remove_dir_all(dir).with_context(|| format!("remove {}", dir.display()))?;
    }
    fs::create_dir_all(dir).with_context(|| format!("create {}", dir.display()))?;
    Ok(())
}

pub fn copy_dir_recursive(src: &Path, dst: &Path) -> Result<usize> {
    fs::create_dir_all(dst)?;
    let mut n = 0usize;
    for entry in WalkDir::new(src).into_iter().filter_map(|e| e.ok()) {
        let rel = entry.path().strip_prefix(src)?;
        let target = dst.join(rel);
        if entry.file_type().is_dir() {
            fs::create_dir_all(&target)?;
        } else if entry.file_type().is_file() {
            if let Some(p) = target.parent() {
                fs::create_dir_all(p)?;
            }
            fs::copy(entry.path(), &target)?;
            n += 1;
        }
    }
    Ok(n)
}
