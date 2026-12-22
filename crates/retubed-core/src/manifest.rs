use anyhow::{Context, Result};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

const CHUNK_SIZE: usize = 1 << 20;

/// Streaming SHA-256 of a file, returned as UPPERCASE hex (matches `recomplib/manifest.py`).
pub fn file_sha256(path: &Path) -> Result<String> {
    let mut file = File::open(path).with_context(|| format!("open {}", path.display()))?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; CHUNK_SIZE];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hex::encode_upper(hasher.finalize()))
}

/// SHA-256 of UTF-8 bytes of `parts` joined by `'\0'`, returned as UPPERCASE hex.
pub fn text_digest(parts: &[&str]) -> String {
    let joined = parts.join("\0");
    let mut hasher = Sha256::new();
    hasher.update(joined.as_bytes());
    hex::encode_upper(hasher.finalize())
}

/// Returns `(UPPERCASE sha256, file count, total bytes)` of a directory tree.
/// Matches `recomplib.manifest.tree_digest` identically.
pub fn tree_digest(root: &Path, suffixes: Option<&[&str]>) -> Result<(String, usize, u64)> {
    let mut paths: Vec<(String, PathBuf)> = Vec::new();
    for entry in WalkDir::new(root).into_iter().filter_map(|e| e.ok()) {
        if !entry.file_type().is_file() {
            continue;
        }
        let fname = entry.file_name().to_string_lossy();
        if let Some(sufs) = suffixes {
            if !sufs.iter().any(|s| fname.ends_with(s)) {
                continue;
            }
        }
        let rel = entry
            .path()
            .strip_prefix(root)
            .with_context(|| format!("strip prefix {} from {}", root.display(), entry.path().display()))?
            .to_string_lossy()
            .replace('\\', "/");
        paths.push((rel, entry.into_path()));
    }

    let mut entries: Vec<(String, u64)> = paths
        .par_iter()
        .map(|(rel, p)| -> Result<(String, u64)> {
            let sha = file_sha256(p)?;
            let sz = fs::metadata(p)?.len();
            Ok((format!("{rel}\t{sha}"), sz))
        })
        .collect::<Result<Vec<_>>>()?;

    entries.sort_by(|a, b| a.0.cmp(&b.0));
    let count = entries.len();
    let total_bytes: u64 = entries.iter().map(|(_, s)| *s).sum();

    let mut hasher = Sha256::new();
    for (i, (line, _)) in entries.iter().enumerate() {
        if i > 0 {
            hasher.update(b"\n");
        }
        hasher.update(line.as_bytes());
    }
    Ok((hex::encode_upper(hasher.finalize()), count, total_bytes))
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ManifestData {
    pub stages: BTreeMap<String, serde_json::Value>,
}

/// Resumable per-stage manifest stored in `<work>/manifest.json`.
#[derive(Debug, Clone)]
pub struct Manifest {
    pub path: PathBuf,
    pub data: ManifestData,
}

impl Manifest {
    pub fn load(work: &Path) -> Result<Self> {
        let path = work.join("manifest.json");
        let data = if path.exists() {
            let text = fs::read_to_string(&path)
                .with_context(|| format!("read {}", path.display()))?;
            serde_json::from_str(&text)
                .with_context(|| format!("parse {}", path.display()))?
        } else {
            ManifestData::default()
        };
        Ok(Self { path, data })
    }

    pub fn stage(&self, name: &str) -> Option<&serde_json::Value> {
        self.data.stages.get(name)
    }

    pub fn stage_mut(&mut self, name: &str) -> Option<&mut serde_json::Value> {
        self.data.stages.get_mut(name)
    }

    pub fn stage_output(&self, name: &str) -> Option<&str> {
        self.data
            .stages
            .get(name)
            .and_then(|v| v.get("output"))
            .and_then(|v| v.as_str())
    }

    pub fn stage_input(&self, name: &str) -> Option<&str> {
        self.data
            .stages
            .get(name)
            .and_then(|v| v.get("input"))
            .and_then(|v| v.as_str())
    }

    pub fn stage_skipped(&self, name: &str) -> bool {
        self.data
            .stages
            .get(name)
            .and_then(|v| v.get("skipped"))
            .and_then(|v| v.as_bool())
            .unwrap_or(false)
    }

    pub fn set_stage(&mut self, name: &str, mut record: serde_json::Value) -> Result<()> {
        let ts = chrono::Local::now().format("%Y-%m-%dT%H:%M:%S").to_string();
        if let Some(obj) = record.as_object_mut() {
            obj.insert("finished".to_string(), serde_json::Value::String(ts));
        }
        self.data.stages.insert(name.to_string(), record);
        self.save()
    }

    pub fn drop_from(&mut self, names: &[&str]) -> Result<()> {
        for n in names {
            self.data.stages.remove(*n);
        }
        self.save()
    }

    pub fn save(&self) -> Result<()> {
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent)?;
        }
        let tmp = self.path.with_extension("json.tmp");
        let text = serde_json::to_string_pretty(&self.data)?;
        fs::write(&tmp, text)?;
        fs::rename(&tmp, &self.path)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn file_sha256_matches_abc_vector() {
        let td = tempdir().unwrap();
        let p = td.path().join("f");
        fs::write(&p, b"abc").unwrap();
        let mut expected_hasher = Sha256::new();
        expected_hasher.update(b"abc");
        let expected = hex::encode_upper(expected_hasher.finalize());
        assert_eq!(file_sha256(&p).unwrap(), expected);
    }

    #[test]
    fn tree_digest_order_independent_and_content_sensitive() {
        let td = tempdir().unwrap();
        let a = td.path().join("a");
        let b = td.path().join("b");
        fs::create_dir_all(a.join("B")).unwrap();
        fs::create_dir_all(b.join("B")).unwrap();
        fs::write(a.join("x.cs"), "one").unwrap();
        fs::write(a.join("B").join("y.cs"), "two").unwrap();
        fs::write(b.join("B").join("y.cs"), "two").unwrap();
        fs::write(b.join("x.cs"), "one").unwrap();

        let (d1, n1, s1) = tree_digest(&a, None).unwrap();
        assert_eq!((n1, s1), (2, 6));
        let (d2, _, _) = tree_digest(&b, None).unwrap();
        assert_eq!(d1, d2);

        fs::write(b.join("x.cs"), "One").unwrap();
        assert_ne!(d1, tree_digest(&b, None).unwrap().0);
    }

    #[test]
    fn tree_digest_suffix_filter() {
        let td = tempdir().unwrap();
        fs::write(td.path().join("x.dll"), "a").unwrap();
        fs::write(td.path().join("x.pdb"), "b").unwrap();
        assert_eq!(tree_digest(td.path(), Some(&[".dll"])).unwrap().1, 1);
    }

    #[test]
    fn manifest_roundtrip_and_drop() {
        let td = tempdir().unwrap();
        let mut m = Manifest::load(td.path()).unwrap();
        m.set_stage("a", serde_json::json!({"output": "1"})).unwrap();
        m.set_stage("b", serde_json::json!({"output": "2"})).unwrap();

        let mut m2 = Manifest::load(td.path()).unwrap();
        assert_eq!(m2.stage_output("a"), Some("1"));
        m2.drop_from(&["b"]).unwrap();

        let m3 = Manifest::load(td.path()).unwrap();
        assert!(m3.stage("b").is_none());
        assert_eq!(m3.stage_output("a"), Some("1"));
    }
}
