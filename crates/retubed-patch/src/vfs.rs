use anyhow::{Context, Result};
use rayon::prelude::*;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;
use walkdir::WalkDir;

/// In-memory virtual filesystem over the recovered `.cs` source tree.
/// Consecutive native patches execute purely in memory with zero disk I/O;
/// flushes and incremental syncs happen only across Python patch boundaries.
pub struct SourceTree {
    pub root: PathBuf,
    root_canon: Option<PathBuf>,
    files: BTreeMap<String, String>,
    dirty: BTreeSet<String>,
    removed: BTreeSet<String>,
    disk_meta: HashMap<String, (u64, Option<SystemTime>)>,
}

fn normalize_lf(text: String) -> String {
    if text.contains('\r') {
        text.replace("\r\n", "\n").replace('\r', "\n")
    } else {
        text
    }
}

fn strip_verbatim_prefix(p: PathBuf) -> PathBuf {
    #[cfg(windows)]
    {
        let s = p.to_string_lossy();
        if let Some(rest) = s.strip_prefix(r"\\?\UNC\") {
            return PathBuf::from(format!(r"\\{rest}"));
        }
        if let Some(rest) = s.strip_prefix(r"\\?\") {
            return PathBuf::from(rest);
        }
    }
    p
}

fn strip_prefix_norm(root: &Path, abs: &Path) -> Option<String> {
    let root_norm = root.to_string_lossy().replace('\\', "/");
    let root_trim = root_norm.trim_end_matches('/');
    let abs_norm = abs.to_string_lossy().replace('\\', "/");
    let (matched, rest) = if cfg!(windows) {
        let mut r_chars = root_trim.chars();
        let mut a_chars = abs_norm.chars();
        let mut byte_idx = 0usize;
        let mut ok = true;
        for rc in r_chars.by_ref() {
            match a_chars.next() {
                Some(ac) if rc.eq_ignore_ascii_case(&ac) || rc == ac => {
                    byte_idx += ac.len_utf8();
                }
                _ => {
                    ok = false;
                    break;
                }
            }
        }
        if ok && abs_norm.as_bytes().get(byte_idx) == Some(&b'/') {
            (true, &abs_norm[byte_idx + 1..])
        } else {
            (false, "")
        }
    } else if let Some(r) = abs_norm.strip_prefix(&format!("{root_trim}/")) {
        (true, r)
    } else {
        (false, "")
    };
    (matched && !rest.is_empty()).then(|| rest.to_string())
}

impl SourceTree {
    pub fn load_from_disk(root: &Path) -> Result<Self> {
        let mut paths = Vec::new();
        for entry in WalkDir::new(root).into_iter().filter_map(|e| e.ok()) {
            if !entry.file_type().is_file() {
                continue;
            }
            let rel = entry
                .path()
                .strip_prefix(root)?
                .to_string_lossy()
                .replace('\\', "/");
            paths.push((rel, entry.into_path()));
        }

        let loaded: Vec<(String, String, u64, Option<SystemTime>)> = paths
            .into_par_iter()
            .filter_map(|(rel, p)| {
                if !rel.ends_with(".cs") {
                    return None;
                }
                let meta = fs::metadata(&p).ok()?;
                let text = normalize_lf(fs::read_to_string(&p).ok()?);
                Some((rel, text, meta.len(), meta.modified().ok()))
            })
            .collect();

        let mut files = BTreeMap::new();
        let mut disk_meta = HashMap::new();
        for (rel, text, len, mtime) in loaded {
            disk_meta.insert(rel.clone(), (len, mtime));
            files.insert(rel, text);
        }

        let root_canon = fs::canonicalize(root).ok().map(strip_verbatim_prefix);
        Ok(Self {
            root: root.to_path_buf(),
            root_canon,
            files,
            dirty: BTreeSet::new(),
            removed: BTreeSet::new(),
            disk_meta,
        })
    }

    pub fn len(&self) -> usize {
        self.files.len()
    }

    pub fn is_empty(&self) -> bool {
        self.files.is_empty()
    }

    pub fn has_dirty(&self) -> bool {
        !self.dirty.is_empty() || !self.removed.is_empty()
    }

    pub fn exists(&self, rel: &str) -> bool {
        self.files.contains_key(rel)
    }

    pub fn get(&self, rel: &str) -> Option<&str> {
        self.files.get(rel).map(String::as_str)
    }

    pub fn set(&mut self, rel: impl Into<String>, text: String) {
        let key = rel.into();
        if let Some(cur) = self.files.get(&key) {
            if cur == &text {
                return;
            }
        }
        self.removed.remove(&key);
        self.dirty.insert(key.clone());
        self.files.insert(key, text);
    }

    pub fn remove(&mut self, rel: &str) {
        if self.files.remove(rel).is_some() {
            self.dirty.remove(rel);
            self.removed.insert(rel.to_string());
        }
    }

    pub fn cs_paths(&self) -> Vec<String> {
        self.files.keys().cloned().collect()
    }

    /// True if any `.cs` file in memory belongs to `asm/` or the assembly directory exists on disk.
    pub fn has_assembly(&self, asm: &str) -> bool {
        let prefix = format!("{asm}/");
        self.files.keys().any(|k| k.starts_with(&prefix)) || self.root.join(asm).is_dir()
    }

    /// Sorted relative paths of all `.cs` files belonging to `asm/`.
    pub fn assembly_paths(&self, asm: &str) -> Vec<String> {
        let prefix = format!("{asm}/");
        self.files
            .keys()
            .filter(|k| k.starts_with(&prefix))
            .cloned()
            .collect()
    }

    /// Find the first `.cs` file whose path equals `filename` or ends with `/{filename}` (sorted order).
    pub fn find_by_filename(&self, filename: &str) -> Option<String> {
        let suffix = format!("/{filename}");
        self.files
            .keys()
            .find(|k| k.as_str() == filename || k.ends_with(&suffix))
            .cloned()
    }

    pub fn iter(&self) -> impl Iterator<Item = (&str, &str)> {
        self.files.iter().map(|(k, v)| (k.as_str(), v.as_str()))
    }

    /// Transform every `.cs` file in parallel using rayon and commit changes deterministically.
    pub fn par_transform_cs<R, F>(&mut self, f: F) -> Vec<(String, R)>
    where
        R: Send,
        F: Fn(&str, &str) -> (Option<String>, R) + Sync,
    {
        let keys: Vec<&String> = self.files.keys().collect();
        let results: Vec<(String, Option<String>, R)> = keys
            .par_iter()
            .map(|k| {
                let text = self.files[*k].as_str();
                let (new_opt, rec) = f(k.as_str(), text);
                ((*k).clone(), new_opt, rec)
            })
            .collect();

        let mut recs = Vec::with_capacity(results.len());
        for (k, new_opt, rec) in results {
            if let Some(new_text) = new_opt {
                if self.files.get(&k).map(String::as_str) != Some(new_text.as_str()) {
                    self.files.insert(k.clone(), new_text);
                    self.removed.remove(&k);
                    self.dirty.insert(k.clone());
                }
            }
            recs.push((k, rec));
        }
        recs
    }

    pub fn abs_path(&self, rel: &str) -> PathBuf {
        let mut p = self.root.clone();
        for seg in rel.split('/') {
            p.push(seg);
        }
        p
    }

    /// Convert an absolute path (e.g. from a Roslyn diagnostic) back to a forward-slash relative key in `SourceTree`.
    pub fn abs_to_rel(&self, abs: &Path) -> Option<String> {
        if let Some(rel) = strip_prefix_norm(&self.root, abs) {
            return Some(rel);
        }
        if let Some(ref rc) = self.root_canon {
            let abs_stripped = strip_verbatim_prefix(abs.to_path_buf());
            if let Some(rel) = strip_prefix_norm(rc, &abs_stripped) {
                return Some(rel);
            }
            if let Ok(ac) = fs::canonicalize(abs) {
                let ac_stripped = strip_verbatim_prefix(ac);
                if let Some(rel) = strip_prefix_norm(rc, &ac_stripped) {
                    return Some(rel);
                }
            }
        }
        // Final fallback for direct strip_prefix
        let rel = abs.strip_prefix(&self.root).ok()?;
        Some(rel.to_string_lossy().replace('\\', "/"))
    }

    pub fn flush_dirty(&mut self) -> Result<()> {
        for rel in std::mem::take(&mut self.removed) {
            let p = self.abs_path(&rel);
            if p.exists() {
                let _ = fs::remove_file(&p);
            }
            self.disk_meta.remove(&rel);
        }
        let dirty: Vec<String> = std::mem::take(&mut self.dirty).into_iter().collect();
        if dirty.is_empty() {
            return Ok(());
        }
        let updates: Vec<(String, u64, Option<SystemTime>)> = dirty
            .par_iter()
            .map(|rel| -> Result<(String, u64, Option<SystemTime>)> {
                let p = self.abs_path(rel);
                if let Some(parent) = p.parent() {
                    fs::create_dir_all(parent)?;
                }
                let text = &self.files[rel];
                fs::write(&p, text).with_context(|| format!("flush {}", p.display()))?;
                let meta = fs::metadata(&p)?;
                Ok((rel.clone(), meta.len(), meta.modified().ok()))
            })
            .collect::<Result<Vec<_>>>()?;

        for (rel, len, mtime) in updates {
            self.disk_meta.insert(rel, (len, mtime));
        }
        Ok(())
    }

    /// Re-read only `.cs` files whose `(size, mtime)` changed on disk, plus detect adds/deletes.
    pub fn sync_from_disk(&mut self) -> Result<()> {
        let mut seen = BTreeSet::new();
        let mut to_read: Vec<(String, PathBuf, u64, Option<SystemTime>)> = Vec::new();
        for entry in WalkDir::new(&self.root).into_iter().filter_map(|e| e.ok()) {
            if !entry.file_type().is_file() {
                continue;
            }
            let rel = entry
                .path()
                .strip_prefix(&self.root)?
                .to_string_lossy()
                .replace('\\', "/");
            if !rel.ends_with(".cs") {
                continue;
            }
            let meta = entry.metadata()?;
            let len = meta.len();
            let mtime = meta.modified().ok();
            seen.insert(rel.clone());
            let unchanged = matches!(
                self.disk_meta.get(&rel),
                Some(&(old_len, old_mtime)) if old_len == len && old_mtime == mtime && mtime.is_some()
            );
            if !unchanged || !self.files.contains_key(&rel) {
                to_read.push((rel, entry.into_path(), len, mtime));
            }
        }

        let deleted: Vec<String> = self
            .files
            .keys()
            .filter(|k| !seen.contains(*k))
            .cloned()
            .collect();
        for k in deleted {
            self.files.remove(&k);
            self.disk_meta.remove(&k);
            self.dirty.remove(&k);
            self.removed.remove(&k);
        }

        if !to_read.is_empty() {
            let loaded: Vec<(String, String, u64, Option<SystemTime>)> = to_read
                .into_par_iter()
                .map(|(rel, p, len, mtime)| -> Result<_> {
                    let text = normalize_lf(
                        fs::read_to_string(&p)
                            .with_context(|| format!("sync read {}", p.display()))?,
                    );
                    Ok((rel, text, len, mtime))
                })
                .collect::<Result<Vec<_>>>()?;

            for (rel, text, len, mtime) in loaded {
                self.files.insert(rel.clone(), text);
                self.disk_meta.insert(rel.clone(), (len, mtime));
                self.dirty.remove(&rel);
                self.removed.remove(&rel);
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn abs_to_rel_handles_canonical_and_mixed_slashes() {
        let tmp = tempfile::tempdir().unwrap();
        let sub = tmp.path().join("Asm");
        fs::create_dir_all(&sub).unwrap();
        let file = sub.join("Foo.cs");
        fs::write(&file, "class Foo {}\n").unwrap();

        let tree = SourceTree::load_from_disk(tmp.path()).unwrap();
        let canon = fs::canonicalize(&file).unwrap();
        assert_eq!(tree.abs_to_rel(&canon).as_deref(), Some("Asm/Foo.cs"));
        assert_eq!(
            tree.abs_to_rel(&strip_verbatim_prefix(canon)).as_deref(),
            Some("Asm/Foo.cs")
        );
    }
}
