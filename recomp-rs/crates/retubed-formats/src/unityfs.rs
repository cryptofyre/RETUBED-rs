use anyhow::{bail, Context, Result};
use std::collections::BTreeMap;
use std::io::Cursor;

fn rd_u32_be(d: &[u8], o: usize) -> Result<u32> {
    let s = d.get(o..o + 4).context("truncated u32 BE")?;
    Ok(u32::from_be_bytes([s[0], s[1], s[2], s[3]]))
}

fn rd_i32_be(d: &[u8], o: usize) -> Result<i32> {
    let s = d.get(o..o + 4).context("truncated i32 BE")?;
    Ok(i32::from_be_bytes([s[0], s[1], s[2], s[3]]))
}

fn rd_u16_be(d: &[u8], o: usize) -> Result<u16> {
    let s = d.get(o..o + 2).context("truncated u16 BE")?;
    Ok(u16::from_be_bytes([s[0], s[1]]))
}

fn rd_i64_be(d: &[u8], o: usize) -> Result<i64> {
    let s = d.get(o..o + 8).context("truncated i64 BE")?;
    Ok(i64::from_be_bytes([
        s[0], s[1], s[2], s[3], s[4], s[5], s[6], s[7],
    ]))
}

fn rd_u64_be(d: &[u8], o: usize) -> Result<u64> {
    let s = d.get(o..o + 8).context("truncated u64 BE")?;
    Ok(u64::from_be_bytes([
        s[0], s[1], s[2], s[3], s[4], s[5], s[6], s[7],
    ]))
}

fn cstr(b: &[u8], p: usize) -> Result<(String, usize)> {
    let rel = b
        .get(p..)
        .context("cstr out of bounds")?
        .iter()
        .position(|&x| x == 0)
        .context("unterminated cstr")?;
    let s = std::str::from_utf8(&b[p..p + rel]).context("invalid utf8 cstr")?;
    Ok((s.to_string(), p + rel + 1))
}

pub fn decompress(data: &[u8], kind: u32, size: usize) -> Result<Vec<u8>> {
    match kind {
        0 => Ok(data.to_vec()),
        2 | 3 => {
            let out = lz4_flex::block::decompress(data, size)
                .map_err(|e| anyhow::anyhow!("lz4 decompress failed: {e}"))?;
            if out.len() != size {
                bail!("lz4: {} bytes, expected {size}", out.len());
            }
            Ok(out)
        }
        1 => {
            if data.len() < 5 {
                bail!("lzma block too short");
            }
            // Convert raw Unity LZMA (5-byte props+dict_size) to standard LZMA1 header by inserting 8-byte LE size.
            let mut framed = Vec::with_capacity(data.len() + 8);
            framed.extend_from_slice(&data[0..5]);
            framed.extend_from_slice(&(size as u64).to_le_bytes());
            framed.extend_from_slice(&data[5..]);
            let mut out = Vec::with_capacity(size);
            lzma_rs::lzma_decompress(&mut Cursor::new(&framed), &mut out)
                .map_err(|e| anyhow::anyhow!("lzma decompress failed: {e}"))?;
            Ok(out)
        }
        other => bail!("unsupported compression {other}"),
    }
}

pub const DEFAULT_BUNDLE_CHUNK: usize = 128 << 10;

#[derive(Debug, Clone)]
pub struct BundleNode {
    pub path: String,
    pub flags: u32,
    pub data: Vec<u8>,
}

#[derive(Debug, Clone)]
pub struct UnityFsBundle {
    pub fmt: u32,
    pub ver: String,
    pub rev: String,
    pub nodes: Vec<BundleNode>,
}

impl UnityFsBundle {
    pub fn main_node(&self) -> Option<&BundleNode> {
        self.nodes
            .iter()
            .find(|n| !n.path.ends_with(".resS") && !n.path.ends_with(".resource"))
    }
}

/// Reads a UnityFS bundle (format 6-8) including header metadata and node flags.
pub fn read_bundle_full(data: &[u8]) -> Result<UnityFsBundle> {
    if !data.starts_with(b"UnityFS\0") {
        bail!("not a UnityFS bundle");
    }
    let mut p = 8usize;
    let version = rd_u32_be(data, p)?;
    p += 4;
    let (ver, np) = cstr(data, p)?;
    p = np;
    let (rev, np) = cstr(data, p)?;
    p = np;
    let total = rd_i64_be(data, p)?;
    let csize = rd_u32_be(data, p + 8)? as usize;
    let usize = rd_u32_be(data, p + 12)? as usize;
    let flags = rd_u32_be(data, p + 16)?;
    p += 20;
    if version >= 7 {
        p = (p + 15) & !15;
    }
    let info_raw = if flags & 0x80 != 0 {
        let end = if total > 0 && (total as usize) <= data.len() {
            total as usize
        } else {
            data.len()
        };
        data.get(end.saturating_sub(csize)..end)
            .context("trailing bundle info out of bounds")?
    } else {
        let s = data.get(p..p + csize).context("bundle info out of bounds")?;
        p += csize;
        s
    };
    let info = decompress(info_raw, flags & 0x3F, usize)?;
    if flags & 0x200 != 0 {
        p = (p + 15) & !15;
    }
    let mut q = 16usize;
    let nblocks = rd_i32_be(&info, q)? as usize;
    q += 4;
    let mut blocks = Vec::with_capacity(nblocks);
    for _ in 0..nblocks {
        let u = rd_u32_be(&info, q)? as usize;
        let c = rd_u32_be(&info, q + 4)? as usize;
        let f = rd_u16_be(&info, q + 8)? as u32;
        q += 10;
        blocks.push((u, c, f));
    }
    let nnodes = rd_i32_be(&info, q)? as usize;
    q += 4;
    let mut nodes_meta = Vec::with_capacity(nnodes);
    for _ in 0..nnodes {
        let off = rd_i64_be(&info, q)? as usize;
        let sz = rd_i64_be(&info, q + 8)? as usize;
        let nf = rd_u32_be(&info, q + 16)?;
        q += 20;
        let (path, nq) = cstr(&info, q)?;
        q = nq;
        nodes_meta.push((path, off, sz, nf));
    }
    let total_u: usize = blocks.iter().map(|(u, _, _)| *u).sum();
    let mut stream = Vec::with_capacity(total_u);
    for (u, c, f) in blocks {
        let chunk = data.get(p..p + c).context("bundle block out of bounds")?;
        let dec = decompress(chunk, f & 0x3F, u)?;
        stream.extend_from_slice(&dec);
        p += c;
    }
    let mut nodes = Vec::with_capacity(nodes_meta.len());
    for (path, off, sz, nf) in nodes_meta {
        let slice = stream
            .get(off..off + sz)
            .context("bundle node out of bounds")?;
        nodes.push(BundleNode {
            path,
            flags: nf,
            data: slice.to_vec(),
        });
    }
    Ok(UnityFsBundle {
        fmt: version,
        ver,
        rev,
        nodes,
    })
}

/// Writes a UnityFS bundle using 128 KiB raw LZ4 blocks and trailing LZ4 block info (flags `0xC2`).
pub fn write_bundle(bundle: &UnityFsBundle, chunk: usize) -> Result<Vec<u8>> {
    let chunk = if chunk == 0 { DEFAULT_BUNDLE_CHUNK } else { chunk };
    let total_data: usize = bundle.nodes.iter().map(|n| n.data.len()).sum();
    let mut data = Vec::with_capacity(total_data);
    for n in &bundle.nodes {
        data.extend_from_slice(&n.data);
    }

    let mut blocks: Vec<(u32, u32, u16)> = Vec::new();
    let mut parts: Vec<Vec<u8>> = Vec::new();
    for raw in data.chunks(chunk) {
        let c = lz4_flex::block::compress(raw);
        if c.len() < raw.len() {
            blocks.push((raw.len() as u32, c.len() as u32, 2));
            parts.push(c);
        } else {
            blocks.push((raw.len() as u32, raw.len() as u32, 0));
            parts.push(raw.to_vec());
        }
    }

    let mut info = Vec::new();
    info.extend_from_slice(&[0u8; 16]);
    info.extend_from_slice(&(blocks.len() as i32).to_be_bytes());
    for (us, cs, fl) in blocks {
        info.extend_from_slice(&us.to_be_bytes());
        info.extend_from_slice(&cs.to_be_bytes());
        info.extend_from_slice(&fl.to_be_bytes());
    }
    info.extend_from_slice(&(bundle.nodes.len() as i32).to_be_bytes());
    let mut off = 0i64;
    for n in &bundle.nodes {
        info.extend_from_slice(&off.to_be_bytes());
        info.extend_from_slice(&(n.data.len() as i64).to_be_bytes());
        info.extend_from_slice(&n.flags.to_be_bytes());
        info.extend_from_slice(n.path.as_bytes());
        info.push(0);
        off += n.data.len() as i64;
    }

    let cinfo = lz4_flex::block::compress(&info);
    let mut head = Vec::new();
    head.extend_from_slice(b"UnityFS\0");
    head.extend_from_slice(&bundle.fmt.to_be_bytes());
    head.extend_from_slice(bundle.ver.as_bytes());
    head.push(0);
    head.extend_from_slice(bundle.rev.as_bytes());
    head.push(0);
    let hl = head.len() + 20;
    let pad = if bundle.fmt >= 7 {
        ((hl + 15) & !15) - hl
    } else {
        0
    };
    let parts_len: usize = parts.iter().map(|x| x.len()).sum();
    let total = (hl + pad + parts_len + cinfo.len()) as i64;
    head.extend_from_slice(&total.to_be_bytes());
    head.extend_from_slice(&(cinfo.len() as u32).to_be_bytes());
    head.extend_from_slice(&(info.len() as u32).to_be_bytes());
    head.extend_from_slice(&0xC2u32.to_be_bytes());

    let mut out = Vec::with_capacity(total as usize);
    out.extend_from_slice(&head);
    out.resize(out.len() + pad, 0);
    for p in parts {
        out.extend_from_slice(&p);
    }
    out.extend_from_slice(&cinfo);
    Ok(out)
}

/// Reads a UnityFS bundle into `(node path, bytes)` in directory order.
pub fn read_bundle(data: &[u8]) -> Result<Vec<(String, Vec<u8>)>> {
    let b = read_bundle_full(data)?;
    Ok(b.nodes.into_iter().map(|n| (n.path, n.data)).collect())
}

#[derive(Debug, Clone)]
pub struct SerializedObject {
    pub path_id: i64,
    pub class_id: i32,
    pub type_id: u32,
    pub offset: usize,
    pub size: usize,
}

#[derive(Debug, Clone)]
pub struct SerializedFile {
    pub name: String,
    pub data: Vec<u8>,
    pub version: u32,
    pub data_offset: usize,
    pub unity_version: String,
    pub big_endian: bool,
    pub class_ids: Vec<i32>,
    pub objects: Vec<SerializedObject>,
    pub by_id: BTreeMap<i64, (i32, usize, usize)>,
    pub externals: Vec<String>,
}

impl SerializedFile {
    pub fn parse(name: String, data: Vec<u8>) -> Result<Self> {
        if data.len() < 20 {
            bail!("serialized file too short");
        }
        let _msize = rd_u32_be(&data, 0)?;
        let _fsize = rd_u32_be(&data, 4)?;
        let version = rd_u32_be(&data, 8)?;
        let mut doff = rd_u32_be(&data, 12)? as usize;
        let mut p = 16usize;
        if version < 17 {
            bail!("serialized file version {version} not supported");
        }
        let big = *data.get(p).context("endian byte EOF")? != 0;
        p += 4;
        if version >= 22 {
            let _msize64 = rd_u32_be(&data, p)?;
            let _fsize64 = rd_i64_be(&data, p + 4)?;
            doff = rd_i64_be(&data, p + 12)? as usize;
            p += 28;
        }

        let rd_i16 = |p: &mut usize| -> Result<i16> {
            let s = data.get(*p..*p + 2).context("i16 EOF")?;
            *p += 2;
            Ok(if big {
                i16::from_be_bytes([s[0], s[1]])
            } else {
                i16::from_le_bytes([s[0], s[1]])
            })
        };
        let rd_i32 = |p: &mut usize| -> Result<i32> {
            let s = data.get(*p..*p + 4).context("i32 EOF")?;
            *p += 4;
            Ok(if big {
                i32::from_be_bytes([s[0], s[1], s[2], s[3]])
            } else {
                i32::from_le_bytes([s[0], s[1], s[2], s[3]])
            })
        };
        let rd_u32 = |p: &mut usize| -> Result<u32> {
            let s = data.get(*p..*p + 4).context("u32 EOF")?;
            *p += 4;
            Ok(if big {
                u32::from_be_bytes([s[0], s[1], s[2], s[3]])
            } else {
                u32::from_le_bytes([s[0], s[1], s[2], s[3]])
            })
        };
        let rd_i64 = |p: &mut usize| -> Result<i64> {
            let s = data.get(*p..*p + 8).context("i64 EOF")?;
            *p += 8;
            Ok(if big {
                i64::from_be_bytes([s[0], s[1], s[2], s[3], s[4], s[5], s[6], s[7]])
            } else {
                i64::from_le_bytes([s[0], s[1], s[2], s[3], s[4], s[5], s[6], s[7]])
            })
        };

        let (unity_version, np) = cstr(&data, p)?;
        p = np;
        let _target_platform = rd_i32(&mut p)?;
        let tree = *data.get(p).context("type tree flag EOF")?;
        p += 1;
        if tree != 0 {
            bail!("type trees present: not needed by this reader");
        }

        let ntypes = rd_i32(&mut p)? as usize;
        let mut class_ids = Vec::with_capacity(ntypes);
        for _ in 0..ntypes {
            let cid = rd_i32(&mut p)?;
            p += 1; // stripped flag
            let _script_type_idx = rd_i16(&mut p)?;
            if cid == 114 {
                p += 16;
            }
            p += 16;
            class_ids.push(cid);
        }

        let nobj = rd_i32(&mut p)? as usize;
        let mut objects = Vec::with_capacity(nobj);
        let mut by_id = BTreeMap::new();
        for _ in 0..nobj {
            p = (p + 3) & !3;
            let pid = rd_i64(&mut p)?;
            let start = if version >= 22 {
                rd_i64(&mut p)? as usize
            } else {
                rd_u32(&mut p)? as usize
            };
            let size = rd_u32(&mut p)? as usize;
            let tidx = rd_i32(&mut p)? as usize;
            let cid = *class_ids.get(tidx).context("bad type index")?;
            let off = doff + start;
            objects.push(SerializedObject {
                path_id: pid,
                class_id: cid,
                type_id: tidx as u32,
                offset: off,
                size,
            });
            by_id.insert(pid, (cid, off, size));
        }

        let nscripts = rd_i32(&mut p)? as usize;
        for _ in 0..nscripts {
            let _ = rd_i32(&mut p)?;
            p = (p + 3) & !3;
            let _ = rd_i64(&mut p)?;
        }

        let nexts = rd_i32(&mut p)? as usize;
        let mut externals = Vec::with_capacity(nexts);
        for _ in 0..nexts {
            let (_, np) = cstr(&data, p)?;
            p = np + 16;
            let _ = rd_i32(&mut p)?;
            let (epath, np2) = cstr(&data, p)?;
            p = np2;
            externals.push(epath);
        }

        let _ = rd_u64_be;
        Ok(Self {
            name,
            data,
            version,
            data_offset: doff,
            unity_version,
            big_endian: big,
            class_ids,
            objects,
            by_id,
            externals,
        })
    }

    pub fn raw(&self, pid: i64) -> Option<&[u8]> {
        let &(_cid, off, size) = self.by_id.get(&pid)?;
        self.data.get(off..off + size)
    }
}

/// Unity SerializedFile v22 in-place relayout matching `recomp/player/game_settings.py:relayout`.
/// Preserves header/meta bytes, aligns objects to 16 bytes, updates `<qqII` table entries,
/// patches big-endian `fileSize` at bytes `24..32`, and verifies readback.
pub fn relayout_v22(
    raw: &[u8],
    sf: &SerializedFile,
    new_raw: &BTreeMap<i64, Vec<u8>>,
) -> Result<Vec<u8>> {
    if raw.len() < 40 || rd_u32_be(raw, 8)? != 22 {
        bail!("relayout_v22: only SerializedFile version 22 is supported");
    }
    let data_off = rd_u64_be(raw, 32)? as usize;
    if data_off > raw.len() {
        bail!("relayout_v22: data_offset {data_off} exceeds file length {}", raw.len());
    }
    let mut meta = raw[..data_off].to_vec();
    let mut objs: Vec<&SerializedObject> = sf.objects.iter().collect();
    objs.sort_by_key(|o| o.offset);

    let mut body: Vec<u8> = Vec::new();
    let mut pos = 0usize;
    for o in objs {
        let mut old = [0u8; 24];
        old[0..8].copy_from_slice(&o.path_id.to_le_bytes());
        old[8..16].copy_from_slice(&((o.offset - data_off) as i64).to_le_bytes());
        old[16..20].copy_from_slice(&(o.size as u32).to_le_bytes());
        old[20..24].copy_from_slice(&o.type_id.to_le_bytes());

        let matches: Vec<usize> = meta
            .windows(24)
            .enumerate()
            .filter_map(|(i, w)| (w == old).then_some(i))
            .collect();
        if matches.len() != 1 {
            bail!(
                "relayout_v22: object table entry for path_id {} matched {} times",
                o.path_id,
                matches.len()
            );
        }
        let i = matches[0];
        pos = (pos + 15) & !15;
        body.resize(pos, 0);
        let data = new_raw
            .get(&o.path_id)
            .with_context(|| format!("relayout_v22: missing data for path_id {}", o.path_id))?;

        let mut repl = [0u8; 24];
        repl[0..8].copy_from_slice(&o.path_id.to_le_bytes());
        repl[8..16].copy_from_slice(&(pos as i64).to_le_bytes());
        repl[16..20].copy_from_slice(&(data.len() as u32).to_le_bytes());
        repl[20..24].copy_from_slice(&o.type_id.to_le_bytes());
        meta[i..i + 24].copy_from_slice(&repl);

        body.extend_from_slice(data);
        pos += data.len();
    }

    let mut out = Vec::with_capacity(meta.len() + body.len());
    out.extend_from_slice(&meta);
    out.extend_from_slice(&body);
    let total = out.len() as u64;
    out[24..32].copy_from_slice(&total.to_be_bytes());

    let verify = SerializedFile::parse(sf.name.clone(), out.clone())
        .context("relayout_v22: readback parse failed")?;
    for o in &verify.objects {
        let got = verify.raw(o.path_id).context("relayout_v22: readback missing obj")?;
        let exp = new_raw.get(&o.path_id).unwrap();
        if got != exp.as_slice() {
            bail!("relayout_v22: object {} readback differs", o.path_id);
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_unityfs(comp: u32, payload: &[u8]) -> Vec<u8> {
        let mut stream = payload.to_vec();
        // Build block info for one block and one node "test.bin"
        let mut info = Vec::new();
        info.extend_from_slice(&[0u8; 16]); // uncompressed data hash
        info.extend_from_slice(&1i32.to_be_bytes()); // nblocks
        let cblock = match comp {
            0 => stream.clone(),
            2 | 3 => lz4_flex::block::compress(&stream),
            1 => {
                let mut out = Vec::new();
                lzma_rs::lzma_compress(&mut Cursor::new(&stream), &mut out).unwrap();
                // strip 8-byte size field from standard header to match Unity raw LZMA1 format
                let mut raw = Vec::with_capacity(out.len() - 8);
                raw.extend_from_slice(&out[0..5]);
                raw.extend_from_slice(&out[13..]);
                raw
            }
            _ => unreachable!(),
        };
        info.extend_from_slice(&(stream.len() as u32).to_be_bytes());
        info.extend_from_slice(&(cblock.len() as u32).to_be_bytes());
        info.extend_from_slice(&(comp as u16).to_be_bytes());
        info.extend_from_slice(&1i32.to_be_bytes()); // nnodes
        info.extend_from_slice(&0i64.to_be_bytes());
        info.extend_from_slice(&(stream.len() as i64).to_be_bytes());
        info.extend_from_slice(&0u32.to_be_bytes());
        info.extend_from_slice(b"test.bin\0");

        let mut buf = Vec::new();
        buf.extend_from_slice(b"UnityFS\0");
        buf.extend_from_slice(&8u32.to_be_bytes());
        buf.extend_from_slice(b"5.x.x\0");
        buf.extend_from_slice(b"6000.3.3f1\0");
        buf.extend_from_slice(&0i64.to_be_bytes()); // size placeholder
        buf.extend_from_slice(&(info.len() as u32).to_be_bytes());
        buf.extend_from_slice(&(info.len() as u32).to_be_bytes());
        buf.extend_from_slice(&0u32.to_be_bytes()); // flags: inline uncompressed info
        while buf.len() % 16 != 0 {
            buf.push(0);
        }
        buf.extend_from_slice(&info);
        buf.extend_from_slice(&cblock);
        stream.clear();
        buf
    }

    #[test]
    fn unityfs_roundtrip_all_compressions() {
        let payload = b"hello unityfs hello unityfs hello unityfs 0123456789";
        for comp in [0u32, 1, 2] {
            let bundle = make_unityfs(comp, payload);
            let nodes = read_bundle(&bundle).unwrap();
            assert_eq!(nodes.len(), 1);
            assert_eq!(nodes[0].0, "test.bin");
            assert_eq!(nodes[0].1, payload);
        }
    }

    #[test]
    fn write_bundle_and_read_full_roundtrip() {
        let b = UnityFsBundle {
            fmt: 8,
            ver: "5.x.x".into(),
            rev: "6000.3.3f1".into(),
            nodes: vec![
                BundleNode {
                    path: "CAB-test".into(),
                    flags: 4,
                    data: vec![0x42u8; 200_000],
                },
                BundleNode {
                    path: "CAB-test.resS".into(),
                    flags: 0,
                    data: (0..1024u32).flat_map(|x| x.to_le_bytes()).collect(),
                },
            ],
        };
        let packed = write_bundle(&b, DEFAULT_BUNDLE_CHUNK).unwrap();
        let unpacked = read_bundle_full(&packed).unwrap();
        assert_eq!(unpacked.fmt, 8);
        assert_eq!(unpacked.ver, "5.x.x");
        assert_eq!(unpacked.rev, "6000.3.3f1");
        assert_eq!(unpacked.nodes.len(), 2);
        assert_eq!(unpacked.nodes[0].path, "CAB-test");
        assert_eq!(unpacked.nodes[0].flags, 4);
        assert_eq!(unpacked.nodes[0].data, b.nodes[0].data);
        assert_eq!(unpacked.nodes[1].path, "CAB-test.resS");
        assert_eq!(unpacked.nodes[1].data, b.nodes[1].data);
    }

    #[test]
    fn typetree_sfile_roundtrip_and_platform_update() {
        use crate::typetree::{TValue, TypeTreeSFile};

        // Construct a minimal SerializedFile v22 with a single Texture2D-like type tree.
        let mut strings = Vec::new();
        let push_str = |buf: &mut Vec<u8>, s: &str| -> u32 {
            let off = buf.len() as u32;
            buf.extend_from_slice(s.as_bytes());
            buf.push(0);
            off
        };
        let s_group = push_str(&mut strings, "m_MipmapLimitGroupName");
        let s_width = push_str(&mut strings, "m_Width");
        let s_image = push_str(&mut strings, "image data");
        let s_bytes = push_str(&mut strings, "Array");

        // Build 7 nodes:
        // 0: Texture2D (common 874) Base (common 55)
        // 1: string (common 840) m_MipmapLimitGroupName (aligned)
        // 2: int (common 222) m_Width
        // 3: TypelessData (common 894) image data
        // Wait: string in Unity has child Array -> size, data; use Align on string node directly.
        let mk_node = |lvl: u8, ts: u32, ns: u32, sz: i32, mf: i32| -> [u8; 32] {
            let mut n = [0u8; 32];
            n[0..2].copy_from_slice(&1u16.to_le_bytes());
            n[2] = lvl;
            n[4..8].copy_from_slice(&ts.to_le_bytes());
            n[8..12].copy_from_slice(&ns.to_le_bytes());
            n[12..16].copy_from_slice(&sz.to_le_bytes());
            n[20..24].copy_from_slice(&mf.to_le_bytes());
            n
        };
        let _ = s_bytes;
        let nodes = [
            mk_node(0, 0x8000_0000 | 874, 0x8000_0000 | 55, -1, 0),
            mk_node(1, 0x8000_0000 | 840, s_group, -1, 0x4000),
            mk_node(1, 0x8000_0000 | 222, s_width, 4, 0),
            mk_node(1, 0x8000_0000 | 894, s_image, -1, 0),
        ];

        let mut obj1 = Vec::new();
        obj1.extend_from_slice(&0i32.to_le_bytes()); // empty group
        obj1.extend_from_slice(&512i32.to_le_bytes()); // width
        obj1.extend_from_slice(&4i32.to_le_bytes()); // 4 bytes
        obj1.extend_from_slice(&[1, 2, 3, 4]);

        let mut meta = Vec::new();
        meta.extend_from_slice(b"6000.3.3f1\0");
        meta.extend_from_slice(&13i32.to_le_bytes()); // Android
        meta.push(1); // has type trees
        meta.extend_from_slice(&1i32.to_le_bytes()); // 1 type
        meta.extend_from_slice(&28i32.to_le_bytes()); // Texture2D
        meta.push(0); // stripped
        meta.extend_from_slice(&(-1i16).to_le_bytes());
        meta.extend_from_slice(&[0u8; 16]); // old_type_hash
        meta.extend_from_slice(&(nodes.len() as i32).to_le_bytes());
        meta.extend_from_slice(&(strings.len() as i32).to_le_bytes());
        for n in &nodes {
            meta.extend_from_slice(n);
        }
        meta.extend_from_slice(&strings);
        meta.extend_from_slice(&0i32.to_le_bytes()); // deps
        meta.extend_from_slice(&1i32.to_le_bytes()); // 1 object
        while (48 + meta.len()) % 4 != 0 {
            meta.push(0);
        }
        meta.extend_from_slice(&10i64.to_le_bytes()); // path_id
        meta.extend_from_slice(&0i64.to_le_bytes()); // start
        meta.extend_from_slice(&(obj1.len() as u32).to_le_bytes());
        meta.extend_from_slice(&0i32.to_le_bytes()); // type_idx
        meta.extend_from_slice(&0i32.to_le_bytes()); // scripts
        meta.extend_from_slice(&0i32.to_le_bytes()); // externals

        let data_off = (48 + meta.len() + 15) & !15;
        let total = data_off + obj1.len();
        let mut raw = Vec::with_capacity(total);
        raw.extend_from_slice(&[0u8; 8]);
        raw.extend_from_slice(&22u32.to_be_bytes());
        raw.extend_from_slice(&0u32.to_be_bytes());
        raw.push(0); // LE
        raw.extend_from_slice(&[0u8; 3]);
        raw.extend_from_slice(&(meta.len() as u32).to_be_bytes());
        raw.extend_from_slice(&(total as i64).to_be_bytes());
        raw.extend_from_slice(&(data_off as i64).to_be_bytes());
        raw.extend_from_slice(&0i64.to_be_bytes());
        raw.extend_from_slice(&meta);
        raw.resize(data_off, 0);
        raw.extend_from_slice(&obj1);

        let mut sf = TypeTreeSFile::parse(raw).unwrap();
        assert_eq!(sf.target_platform, 13);
        let mut tv = sf.read_tree(10, true).unwrap();
        assert_eq!(tv.field("m_MipmapLimitGroupName").unwrap().as_str(), Some(""));
        assert_eq!(tv.field("m_Width").unwrap().as_i32(), Some(512));
        tv.set_field("m_MipmapLimitGroupName", TValue::Str("RecompWorld".into()));
        sf.write_tree(10, &tv).unwrap();
        sf.set_target_platform(19);
        let saved = sf.write().unwrap();

        let sf2 = TypeTreeSFile::parse(saved).unwrap();
        assert_eq!(sf2.target_platform, 19);
        let tv2 = sf2.read_tree(10, true).unwrap();
        assert_eq!(
            tv2.field("m_MipmapLimitGroupName").unwrap().as_str(),
            Some("RecompWorld")
        );
        assert_eq!(tv2.field("m_Width").unwrap().as_i32(), Some(512));
        assert_eq!(
            tv2.field("image data").unwrap().as_bytes(),
            Some(&[1, 2, 3, 4][..])
        );
    }

    #[test]
    fn relayout_v22_roundtrip() {
        let mut meta = Vec::new();
        meta.extend_from_slice(b"6000.3.3f1\0");
        meta.extend_from_slice(&19i32.to_le_bytes());
        meta.push(0); // no type tree
        meta.extend_from_slice(&1i32.to_le_bytes()); // 1 type
        meta.extend_from_slice(&129i32.to_le_bytes()); // PlayerSettings
        meta.push(0);
        meta.extend_from_slice(&(-1i16).to_le_bytes());
        meta.extend_from_slice(&[0u8; 16]);
        meta.extend_from_slice(&1i32.to_le_bytes()); // 1 obj
        while (48 + meta.len()) % 4 != 0 {
            meta.push(0);
        }
        meta.extend_from_slice(&1i64.to_le_bytes()); // path_id
        meta.extend_from_slice(&0i64.to_le_bytes()); // rel start
        meta.extend_from_slice(&4u32.to_le_bytes()); // size
        meta.extend_from_slice(&0i32.to_le_bytes()); // type_id
        meta.extend_from_slice(&0i32.to_le_bytes()); // scripts
        meta.extend_from_slice(&0i32.to_le_bytes()); // externals

        let doff = (48 + meta.len() + 15) & !15;
        let mut raw = Vec::new();
        raw.extend_from_slice(&[0u8; 8]);
        raw.extend_from_slice(&22u32.to_be_bytes());
        raw.extend_from_slice(&0u32.to_be_bytes());
        raw.push(0);
        raw.extend_from_slice(&[0u8; 3]);
        raw.extend_from_slice(&(meta.len() as u32).to_be_bytes());
        raw.extend_from_slice(&((doff + 4) as i64).to_be_bytes());
        raw.extend_from_slice(&(doff as i64).to_be_bytes());
        raw.extend_from_slice(&0i64.to_be_bytes());
        raw.extend_from_slice(&meta);
        raw.resize(doff, 0);
        raw.extend_from_slice(b"abcd");

        let sf = SerializedFile::parse("globalgamemanagers".into(), raw.clone()).unwrap();
        let mut new_raw = BTreeMap::new();
        new_raw.insert(1, b"abcdefgh1234".to_vec());
        let out = relayout_v22(&raw, &sf, &new_raw).unwrap();
        let sf2 = SerializedFile::parse("globalgamemanagers".into(), out).unwrap();
        assert_eq!(sf2.raw(1), Some(b"abcdefgh1234".as_slice()));
    }
}
