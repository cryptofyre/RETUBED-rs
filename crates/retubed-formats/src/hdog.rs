use anyhow::{bail, Context, Result};
use flate2::read::GzDecoder;
use flate2::write::GzEncoder;
use flate2::Compression;
use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HdogEntry {
    pub name: String,
    pub off: u32,
    pub size: u32,
    pub fourcc: [u8; 4],
}

impl HdogEntry {
    pub fn fourcc_str(&self) -> String {
        self.fourcc.iter().map(|&b| b as char).collect()
    }
}

pub fn read_manifest(path: &Path) -> Result<Vec<HdogEntry>> {
    let mut f = File::open(path).with_context(|| format!("open {}", path.display()))?;
    f.seek(SeekFrom::End(-8))?;
    let mut footer = [0u8; 8];
    f.read_exact(&mut footer)?;
    let count = u32::from_le_bytes([footer[0], footer[1], footer[2], footer[3]]) as usize;
    let moff = u32::from_le_bytes([footer[4], footer[5], footer[6], footer[7]]) as u64;
    f.seek(SeekFrom::Start(moff))?;
    let mut buf = Vec::new();
    f.read_to_end(&mut buf)?;

    let mut out = Vec::with_capacity(count);
    let mut p = 0usize;
    for _ in 0..count {
        let off = u32::from_le_bytes(buf.get(p..p + 4).context("hdog off")?.try_into()?);
        let size = u32::from_le_bytes(buf.get(p + 4..p + 8).context("hdog size")?.try_into()?);
        p += 8;
        let mut n = 0usize;
        let mut shift = 0u32;
        loop {
            let b = *buf.get(p).context("hdog varint")?;
            p += 1;
            n |= ((b & 0x7F) as usize) << shift;
            shift += 7;
            if b & 0x80 == 0 {
                break;
            }
        }
        let name = std::str::from_utf8(buf.get(p..p + n).context("hdog name")?)
            .context("hdog name utf8")?
            .to_string();
        p += n;
        let fourcc: [u8; 4] = buf.get(p..p + 4).context("hdog fourcc")?.try_into()?;
        p += 4;
        out.push(HdogEntry {
            name,
            off,
            size,
            fourcc,
        });
    }
    Ok(out)
}

pub fn read_catalog(path: &Path) -> Result<serde_json::Value> {
    let mut f = File::open(path).with_context(|| format!("open {}", path.display()))?;
    let mut head = vec![0u8; 4 << 20];
    let n = f.read(&mut head)?;
    head.truncate(n);
    if head.len() < 5 || &head[0..5] != b"HDOG\0" {
        bail!("not an HDOG file: {}", path.display());
    }
    let mut gz = GzDecoder::new(&head[5..]);
    let mut json_bytes = Vec::new();
    gz.read_to_end(&mut json_bytes)?;
    let body = json_bytes
        .strip_prefix(b"\xEF\xBB\xBF")
        .unwrap_or(&json_bytes);
    Ok(serde_json::from_slice(body)?)
}

pub fn read_entry(path: &Path, off: u32, size: u32) -> Result<Vec<u8>> {
    let mut f = File::open(path)?;
    f.seek(SeekFrom::Start(off as u64))?;
    let mut buf = vec![0u8; size as usize];
    f.read_exact(&mut buf)?;
    Ok(buf)
}

/// Deterministic HDOG container writer (for Phase 2 native content pipeline).
pub struct HdogWriter {
    part_path: PathBuf,
    final_path: PathBuf,
    file: File,
    pos: u64,
    entries: Vec<HdogEntry>,
}

impl HdogWriter {
    pub fn create(path: &Path) -> Result<Self> {
        let part_path = path.with_file_name(format!(
            "{}.part",
            path.file_name().unwrap_or_default().to_string_lossy()
        ));
        let mut file = File::create(&part_path)?;
        file.write_all(b"HDOG\0")?;
        Ok(Self {
            part_path,
            final_path: path.to_path_buf(),
            file,
            pos: 5,
            entries: Vec::new(),
        })
    }

    pub fn pos(&self) -> u64 {
        self.pos
    }

    pub fn entry_count(&self) -> usize {
        self.entries.len()
    }

    pub fn add_entry(&mut self, name: &str, fourcc: [u8; 4], data: &[u8]) -> Result<()> {
        if self.pos + data.len() as u64 >= (1u64 << 32) {
            bail!("{name}: entry exceeds 4 GiB HDOG offset limit");
        }
        let off = self.pos as u32;
        self.file.write_all(data)?;
        self.pos += data.len() as u64;
        self.entries.push(HdogEntry {
            name: name.to_string(),
            off,
            size: data.len() as u32,
            fourcc,
        });
        Ok(())
    }

    pub fn add_gzip_json(&mut self, name: &str, json_bytes: &[u8]) -> Result<()> {
        let mut enc = GzEncoder::new(Vec::new(), Compression::default());
        enc.write_all(json_bytes)?;
        let gz = enc.finish()?;
        self.add_entry(name, *b"INFO", &gz)
    }

    pub fn finish(mut self) -> Result<Vec<HdogEntry>> {
        let moff = self.pos as u32;
        for e in &self.entries {
            self.file.write_all(&e.off.to_le_bytes())?;
            self.file.write_all(&e.size.to_le_bytes())?;
            let nb = e.name.as_bytes();
            let mut n = nb.len();
            loop {
                let mut b = (n & 0x7F) as u8;
                n >>= 7;
                if n != 0 {
                    b |= 0x80;
                }
                self.file.write_all(&[b])?;
                if n == 0 {
                    break;
                }
            }
            self.file.write_all(nb)?;
            self.file.write_all(&e.fourcc)?;
        }
        self.file
            .write_all(&(self.entries.len() as u32).to_le_bytes())?;
        self.file.write_all(&moff.to_le_bytes())?;
        self.file.flush()?;
        drop(self.file);
        fs::rename(&self.part_path, &self.final_path)?;
        Ok(self.entries)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn hdog_roundtrip() {
        let td = tempdir().unwrap();
        let p = td.path().join("test.hdog");
        let mut w = HdogWriter::create(&p).unwrap();
        let cat = serde_json::json!({"ModuleNamespace": "test.mod", "FileIndex": 0});
        w.add_gzip_json("info", &serde_json::to_vec(&cat).unwrap())
            .unwrap();
        w.add_entry("bundle.a", *b"UABP", b"payload-bytes").unwrap();
        let written = w.finish().unwrap();

        let back = read_manifest(&p).unwrap();
        assert_eq!(back, written);
        assert_eq!(read_catalog(&p).unwrap()["ModuleNamespace"], "test.mod");
        assert_eq!(read_entry(&p, back[1].off, back[1].size).unwrap(), b"payload-bytes");
    }

    #[test]
    fn read_catalog_handles_utf8_bom_and_trailing_bytes() {
        let td = tempdir().unwrap();
        let p = td.path().join("bom.hdog");
        let mut raw = Vec::from(b"HDOG\0".as_slice());
        let mut enc = GzEncoder::new(&mut raw, Compression::fast());
        enc.write_all(b"\xEF\xBB\xBF{\"ModuleNamespace\":\"footlong.base\"}")
            .unwrap();
        enc.finish().unwrap();
        raw.extend_from_slice(b"binary-bundle-payload-after-gzip");
        fs::write(&p, &raw).unwrap();
        assert_eq!(read_catalog(&p).unwrap()["ModuleNamespace"], "footlong.base");
    }
}
