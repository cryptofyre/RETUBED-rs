use anyhow::Result;
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;
use walkdir::WalkDir;

#[derive(Clone)]
struct FileSig {
    size: u64,
    mtime: Option<SystemTime>,
    lines: i64,
    hash16: String,
}

#[derive(Debug, Serialize)]
struct PatchEffectRecord {
    rc: i32,
    changed: BTreeMap<String, i64>,
    added: Vec<String>,
    removed: Vec<String>,
    said: Vec<String>,
}

/// Records files changed, added, removed, and line deltas per patch (matches `recomplib/effects.py`).
pub struct PatchEffects {
    tree: PathBuf,
    state: BTreeMap<String, FileSig>,
    patches: BTreeMap<String, PatchEffectRecord>,
}

impl PatchEffects {
    pub fn new(tree: &Path) -> Result<Self> {
        let state = scan(tree, &BTreeMap::new())?;
        Ok(Self {
            tree: tree.to_path_buf(),
            state,
            patches: BTreeMap::new(),
        })
    }

    pub fn after(&mut self, name: &str, rc: i32, said_lines: &[String]) -> Result<()> {
        let now = scan(&self.tree, &self.state)?;
        let mut changed = BTreeMap::new();
        for (rel, nsig) in &now {
            if let Some(osig) = self.state.get(rel) {
                if nsig.hash16 != osig.hash16 {
                    changed.insert(rel.clone(), nsig.lines - osig.lines);
                }
            }
        }
        let added: Vec<String> = now
            .keys()
            .filter(|k| !self.state.contains_key(*k))
            .cloned()
            .collect();
        let removed: Vec<String> = self
            .state
            .keys()
            .filter(|k| !now.contains_key(*k))
            .cloned()
            .collect();
        let filtered: Vec<String> = said_lines
            .iter()
            .filter(|l| !l.trim().is_empty() && !l.starts_with("== "))
            .cloned()
            .collect();
        let start = filtered.len().saturating_sub(12);
        let said = filtered[start..].to_vec();
        self.patches.insert(
            name.to_string(),
            PatchEffectRecord {
                rc,
                changed,
                added,
                removed,
                said,
            },
        );
        self.state = now;
        Ok(())
    }

    pub fn save(&self, path: &Path, build: &str) -> Result<()> {
        if let Some(p) = path.parent() {
            fs::create_dir_all(p)?;
        }
        let doc = serde_json::json!({
            "build": build,
            "files": self.state.len(),
            "patches": self.patches,
        });
        fs::write(path, serde_json::to_string_pretty(&doc)?)?;
        Ok(())
    }
}

fn scan(tree: &Path, before: &BTreeMap<String, FileSig>) -> Result<BTreeMap<String, FileSig>> {
    let mut now = BTreeMap::new();
    for entry in WalkDir::new(tree).into_iter().filter_map(|e| e.ok()) {
        if !entry.file_type().is_file() {
            continue;
        }
        let meta = entry.metadata()?;
        let size = meta.len();
        let mtime = meta.modified().ok();
        let rel = entry
            .path()
            .strip_prefix(tree)?
            .to_string_lossy()
            .replace('\\', "/");
        if let Some(old) = before.get(&rel) {
            if old.size == size && old.mtime == mtime && mtime.is_some() {
                now.insert(rel, old.clone());
                continue;
            }
        }
        let data = fs::read(entry.path())?;
        let lines = data.iter().filter(|&&b| b == b'\n').count() as i64;
        let mut h = Sha256::new();
        h.update(&data);
        let hash16 = hex::encode(h.finalize())[..16].to_string();
        now.insert(
            rel,
            FileSig {
                size,
                mtime,
                lines,
                hash16,
            },
        );
    }
    Ok(now)
}
