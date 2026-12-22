use anyhow::{Context, Result};

/// Reads IL2CPP string literals by metadata-usage virtual address (matches `Literals` in `recomp/derive/tables.py`).
pub struct Literals {
    so: Vec<u8>,
    md: Vec<u8>,
    segs: Vec<(u64, u64, u64)>, // (p_vaddr, p_offset, p_filesz)
    idx_off: usize,
    count: usize,
    dat_off: usize,
    dat_size: usize,
}

impl Literals {
    pub fn parse(so: Vec<u8>, md: Vec<u8>) -> Result<Self> {
        let phoff = u64::from_le_bytes(so.get(0x20..0x28).context("elf phoff")?.try_into()?) as usize;
        let phentsize =
            u16::from_le_bytes(so.get(0x36..0x38).context("elf phentsize")?.try_into()?) as usize;
        let phnum =
            u16::from_le_bytes(so.get(0x38..0x3A).context("elf phnum")?.try_into()?) as usize;

        let mut segs = Vec::new();
        for i in 0..phnum {
            let b = phoff + i * phentsize;
            let ptype = u32::from_le_bytes(so.get(b..b + 4).context("phdr ptype")?.try_into()?);
            if ptype == 1 {
                let poff = u64::from_le_bytes(so.get(b + 8..b + 16).context("poff")?.try_into()?);
                let pvaddr =
                    u64::from_le_bytes(so.get(b + 16..b + 24).context("pvaddr")?.try_into()?);
                let pfilesz =
                    u64::from_le_bytes(so.get(b + 32..b + 40).context("pfilesz")?.try_into()?);
                segs.push((pvaddr, poff, pfilesz));
            }
        }

        let lo = u32::from_le_bytes(md.get(8..12).context("md lo")?.try_into()?) as usize;
        let lc = u32::from_le_bytes(md.get(16..20).context("md lc")?.try_into()?) as usize;
        let doff = u32::from_le_bytes(md.get(20..24).context("md do")?.try_into()?) as usize;
        let dsz = u32::from_le_bytes(md.get(24..28).context("md ds")?.try_into()?) as usize;

        Ok(Self {
            so,
            md,
            segs,
            idx_off: lo,
            count: lc,
            dat_off: doff,
            dat_size: dsz,
        })
    }

    fn text(&self, i: usize) -> Option<String> {
        if i >= self.count {
            return None;
        }
        let p = self.idx_off + i * 4;
        let a = u32::from_le_bytes(self.md.get(p..p + 4)?.try_into().ok()?) as usize;
        let b = if i + 1 < self.count {
            let np = p + 4;
            u32::from_le_bytes(self.md.get(np..np + 4)?.try_into().ok()?) as usize
        } else {
            self.dat_size
        };
        let s = self.md.get(self.dat_off + a..self.dat_off + b)?;
        Some(String::from_utf8_lossy(s).into_owned())
    }

    pub fn slot(&self, va: u64) -> Option<String> {
        for &(v, o, fs) in &self.segs {
            if v <= va && va < v.saturating_add(fs) {
                let off = (o + (va - v)) as usize;
                let raw = u64::from_le_bytes(self.so.get(off..off + 8)?.try_into().ok()?);
                if (raw & 1) != 0 && (raw >> 29) == 5 {
                    let idx = ((raw & 0x1FFF_FFFF) >> 1) as usize;
                    return self.text(idx);
                }
                return None;
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn literal_slot_extraction() {
        let mut so = vec![0u8; 0x100];
        // ELF64 phoff = 0x40, phentsize = 56, phnum = 1
        so[0x20..0x28].copy_from_slice(&0x40u64.to_le_bytes());
        so[0x36..0x38].copy_from_slice(&56u16.to_le_bytes());
        so[0x38..0x3A].copy_from_slice(&1u16.to_le_bytes());
        // PT_LOAD: vaddr=0x1000, offset=0x80, filesz=0x40
        so[0x40..0x44].copy_from_slice(&1u32.to_le_bytes());
        so[0x48..0x50].copy_from_slice(&0x80u64.to_le_bytes());
        so[0x50..0x58].copy_from_slice(&0x1000u64.to_le_bytes());
        so[0x60..0x68].copy_from_slice(&0x40u64.to_le_bytes());
        // Encoded usage for literal index 1: (5 << 29) | (1 << 1) | 1
        let encoded = (5u64 << 29) | (1u64 << 1) | 1u64;
        so[0x88..0x90].copy_from_slice(&encoded.to_le_bytes());

        let mut md = vec![0u8; 0x40];
        let idx_off = 0x20u32;
        let dat_off = 0x28u32;
        let data = b"alphabeta";
        md[8..12].copy_from_slice(&idx_off.to_le_bytes());
        md[16..20].copy_from_slice(&2u32.to_le_bytes());
        md[20..24].copy_from_slice(&dat_off.to_le_bytes());
        md[24..28].copy_from_slice(&(data.len() as u32).to_le_bytes());
        md[0x20..0x24].copy_from_slice(&0u32.to_le_bytes());
        md[0x24..0x28].copy_from_slice(&5u32.to_le_bytes());
        md[0x28..0x28 + data.len()].copy_from_slice(data);

        let lits = Literals::parse(so, md).unwrap();
        assert_eq!(lits.slot(0x1008).as_deref(), Some("beta"));
        assert_eq!(lits.slot(0x1000), None);
    }
}
