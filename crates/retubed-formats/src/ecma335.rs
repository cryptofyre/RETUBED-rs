use sha1::{Digest, Sha1};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum MetaError {
    #[error("not a managed assembly: {0}")]
    NotManaged(String),
    #[error("unsupported metadata construct: {0}")]
    Unsupported(String),
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
}

pub type Result<T> = std::result::Result<T, MetaError>;

#[derive(Debug, Clone, Copy)]
#[allow(dead_code)]
enum ColKind {
    U1,
    U2,
    U4,
    Str,
    Guid,
    Blob,
    Table(u8),
    Coded(&'static str),
}

const fn table_schema(tid: u8) -> Option<&'static [ColKind]> {
    use ColKind::*;
    Some(match tid {
        0x00 => &[U2, Str, Guid, Guid, Guid],
        0x01 => &[Coded("ResolutionScope"), Str, Str],
        0x02 => &[U4, Str, Str, Coded("TypeDefOrRef"), Table(0x04), Table(0x06)],
        0x03 => &[Table(0x04)],
        0x04 => &[U2, Str, Blob],
        0x05 => &[Table(0x06)],
        0x06 => &[U4, U2, U2, Str, Blob, Table(0x08)],
        0x07 => &[Table(0x08)],
        0x08 => &[U2, U2, Str],
        0x09 => &[Table(0x02), Coded("TypeDefOrRef")],
        0x0A => &[Coded("MemberRefParent"), Str, Blob],
        0x0B => &[U2, Coded("HasConstant"), Blob],
        0x0C => &[
            Coded("HasCustomAttribute"),
            Coded("CustomAttributeType"),
            Blob,
        ],
        0x0D => &[Coded("HasFieldMarshal"), Blob],
        0x0E => &[U2, Coded("HasDeclSecurity"), Blob],
        0x0F => &[U2, U4, Table(0x02)],
        0x10 => &[U4, Table(0x04)],
        0x11 => &[Blob],
        0x12 => &[Table(0x02), Table(0x14)],
        0x13 => &[Table(0x14)],
        0x14 => &[U2, Str, Coded("TypeDefOrRef")],
        0x15 => &[Table(0x02), Table(0x17)],
        0x16 => &[Table(0x17)],
        0x17 => &[U2, Str, Blob],
        0x18 => &[U2, Table(0x06), Coded("HasSemantics")],
        0x19 => &[
            Table(0x02),
            Coded("MethodDefOrRef"),
            Coded("MethodDefOrRef"),
        ],
        0x1A => &[Str],
        0x1B => &[Blob],
        0x1C => &[U2, Coded("MemberForwarded"), Str, Table(0x1A)],
        0x1D => &[U4, Table(0x04)],
        0x1E => &[U4, U4],
        0x1F => &[U4],
        0x20 => &[U4, U2, U2, U2, U2, U4, Blob, Str, Str],
        0x21 => &[U4],
        0x22 => &[U4, U4, U4],
        0x23 => &[U2, U2, U2, U2, U4, Blob, Str, Str, Blob],
        0x24 => &[U4, Table(0x23)],
        0x25 => &[U4, U4, U4, Table(0x23)],
        0x26 => &[U4, Str, Blob],
        0x27 => &[U4, U4, Str, Str, Coded("Implementation")],
        0x28 => &[U4, U4, Str, Coded("Implementation")],
        0x29 => &[Table(0x02), Table(0x02)],
        0x2A => &[U2, U2, Coded("TypeOrMethodDef"), Str],
        0x2B => &[Coded("MethodDefOrRef"), Blob],
        0x2C => &[Table(0x2A), Coded("TypeDefOrRef")],
        _ => return None,
    })
}

fn coded_spec(name: &str) -> (u8, &'static [Option<u8>]) {
    match name {
        "TypeDefOrRef" => (2, &[Some(0x02), Some(0x01), Some(0x1B)]),
        "HasConstant" => (2, &[Some(0x04), Some(0x08), Some(0x17)]),
        "HasCustomAttribute" => (
            5,
            &[
                Some(0x06),
                Some(0x04),
                Some(0x01),
                Some(0x02),
                Some(0x08),
                Some(0x09),
                Some(0x0A),
                Some(0x00),
                Some(0x0E),
                Some(0x17),
                Some(0x14),
                Some(0x11),
                Some(0x1A),
                Some(0x1B),
                Some(0x20),
                Some(0x23),
                Some(0x26),
                Some(0x27),
                Some(0x28),
                Some(0x2A),
                Some(0x2C),
                Some(0x2B),
            ],
        ),
        "HasFieldMarshal" => (1, &[Some(0x04), Some(0x08)]),
        "HasDeclSecurity" => (2, &[Some(0x02), Some(0x06), Some(0x20)]),
        "MemberRefParent" => (3, &[Some(0x02), Some(0x01), Some(0x1A), Some(0x06), Some(0x1B)]),
        "HasSemantics" => (1, &[Some(0x14), Some(0x17)]),
        "MethodDefOrRef" => (1, &[Some(0x06), Some(0x0A)]),
        "MemberForwarded" => (1, &[Some(0x04), Some(0x06)]),
        "Implementation" => (2, &[Some(0x26), Some(0x23), Some(0x27)]),
        "CustomAttributeType" => (3, &[None, None, Some(0x06), Some(0x0A), None]),
        "ResolutionScope" => (2, &[Some(0x00), Some(0x1A), Some(0x23), Some(0x01)]),
        "TypeOrMethodDef" => (1, &[Some(0x02), Some(0x06)]),
        _ => panic!("unknown coded index {name}"),
    }
}

fn rd_u16(d: &[u8], o: usize) -> Result<u16> {
    let s = d
        .get(o..o + 2)
        .ok_or_else(|| MetaError::NotManaged("truncated u16".into()))?;
    Ok(u16::from_le_bytes([s[0], s[1]]))
}

fn rd_u32(d: &[u8], o: usize) -> Result<u32> {
    let s = d
        .get(o..o + 4)
        .ok_or_else(|| MetaError::NotManaged("truncated u32".into()))?;
    Ok(u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
}

fn rd_u64(d: &[u8], o: usize) -> Result<u64> {
    let s = d
        .get(o..o + 8)
        .ok_or_else(|| MetaError::NotManaged("truncated u64".into()))?;
    Ok(u64::from_le_bytes([
        s[0], s[1], s[2], s[3], s[4], s[5], s[6], s[7],
    ]))
}

struct BlobReader<'a> {
    d: &'a [u8],
    p: usize,
}

impl<'a> BlobReader<'a> {
    fn new(d: &'a [u8]) -> Self {
        Self { d, p: 0 }
    }

    fn u1(&mut self) -> Result<u8> {
        let v = *self
            .d
            .get(self.p)
            .ok_or_else(|| MetaError::NotManaged("blob EOF".into()))?;
        self.p += 1;
        Ok(v)
    }

    fn bytes(&mut self, n: usize) -> Result<&'a [u8]> {
        let s = self
            .d
            .get(self.p..self.p + n)
            .ok_or_else(|| MetaError::NotManaged("blob EOF".into()))?;
        self.p += n;
        Ok(s)
    }

    fn u16(&mut self) -> Result<u16> {
        let b = self.bytes(2)?;
        Ok(u16::from_le_bytes([b[0], b[1]]))
    }

    fn u32(&mut self) -> Result<u32> {
        let b = self.bytes(4)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    fn i8(&mut self) -> Result<i8> {
        Ok(self.u1()? as i8)
    }

    fn i16(&mut self) -> Result<i16> {
        let b = self.bytes(2)?;
        Ok(i16::from_le_bytes([b[0], b[1]]))
    }

    fn i32(&mut self) -> Result<i32> {
        let b = self.bytes(4)?;
        Ok(i32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    fn i64(&mut self) -> Result<i64> {
        let b = self.bytes(8)?;
        Ok(i64::from_le_bytes([
            b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7],
        ]))
    }

    fn u64(&mut self) -> Result<u64> {
        let b = self.bytes(8)?;
        Ok(u64::from_le_bytes([
            b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7],
        ]))
    }

    fn compressed(&mut self) -> Result<u32> {
        let b0 = self.u1()? as u32;
        if b0 & 0x80 == 0 {
            return Ok(b0);
        }
        if b0 & 0xC0 == 0x80 {
            let b1 = self.u1()? as u32;
            return Ok(((b0 & 0x3F) << 8) | b1);
        }
        let b1 = self.u1()? as u32;
        let b2 = self.u1()? as u32;
        let b3 = self.u1()? as u32;
        Ok(((b0 & 0x1F) << 24) | (b1 << 16) | (b2 << 8) | b3)
    }

    fn ser_string(&mut self) -> Result<Option<String>> {
        let peek = *self
            .d
            .get(self.p)
            .ok_or_else(|| MetaError::NotManaged("ser_string EOF".into()))?;
        if peek == 0xFF {
            self.p += 1;
            return Ok(None);
        }
        let n = self.compressed()? as usize;
        let b = self.bytes(n)?;
        let s = std::str::from_utf8(b)
            .map_err(|e| MetaError::NotManaged(format!("invalid utf8 in blob string: {e}")))?;
        Ok(Some(s.to_string()))
    }
}

#[derive(Debug, Clone)]
pub enum AttrElemType {
    Prim(u8),
    Type,
    Array(Box<AttrElemType>),
}

#[derive(Debug, Clone)]
pub enum AttrValue {
    Null,
    Str(String),
    Bool(bool),
    Int(i64),
    UInt(u64),
    Type(Option<String>),
    Array(AttrElemType, Vec<AttrValue>),
}

#[derive(Debug, Clone)]
pub struct AttrTypeName {
    pub namespace: String,
    pub name: String,
    pub outer: Option<Box<AttrTypeName>>,
}

#[derive(Debug, Clone)]
pub struct CustomAttrArg {
    pub kind: &'static str, // "field" | "property"
    pub name: String,
    pub value: AttrValue,
}

#[derive(Debug, Clone)]
pub struct DecodedAssemblyAttr {
    pub attr_type: AttrTypeName,
    pub fixed: Vec<AttrValue>,
    pub named: Vec<CustomAttrArg>,
}

#[derive(Debug, Clone, serde::Serialize)]
#[allow(non_snake_case)]
pub struct RiolMethod {
    pub nameSpace: String,
    pub className: String,
    pub methodName: String,
    pub loadTypes: i32,
}

#[derive(Clone)]
struct TableLayout {
    offset: usize,
    widths: Vec<u8>,
    row_size: usize,
}

/// Zero-copy ECMA-335 PE/CLI metadata reader unifying `derive/ecma335.py` and `player/pe_meta.py`.
pub struct Assembly {
    data: Vec<u8>,
    path: Option<String>,
    sections: Vec<(u32, u32, u32)>, // (va, size, raw_ptr)
    streams: BTreeMap<String, (usize, usize)>,
    rows: BTreeMap<u8, u32>,
    tables: BTreeMap<u8, TableLayout>,
}

impl Assembly {
    pub fn load(path: &Path) -> Result<Self> {
        let data = fs::read(path)?;
        Self::parse(data, Some(path.display().to_string()))
    }

    pub fn parse(data: Vec<u8>, path: Option<String>) -> Result<Self> {
        if data.len() < 0x40 || &data[0..2] != b"MZ" {
            return Err(MetaError::NotManaged("not a PE file".into()));
        }
        let pe = rd_u32(&data, 0x3C)? as usize;
        if data.get(pe..pe + 4) != Some(b"PE\0\0") {
            return Err(MetaError::NotManaged("no PE signature".into()));
        }
        let nsec = rd_u16(&data, pe + 6)? as usize;
        let opt_size = rd_u16(&data, pe + 20)? as usize;
        let opt = pe + 24;
        let magic = rd_u16(&data, opt)?;
        let dd = opt + if magic == 0x10B { 96 } else { 112 };
        let nrva = rd_u32(&data, dd - 4)?;
        if nrva < 15 {
            return Err(MetaError::NotManaged("no CLI data directory".into()));
        }
        let cli_rva = rd_u32(&data, dd + 14 * 8)?;
        if cli_rva == 0 {
            return Err(MetaError::NotManaged("no CLI header (native DLL)".into()));
        }

        let mut sections = Vec::with_capacity(nsec);
        let s0 = opt + opt_size;
        for i in 0..nsec {
            let base = s0 + 40 * i + 8;
            let vsize = rd_u32(&data, base)?;
            let va = rd_u32(&data, base + 4)?;
            let rsize = rd_u32(&data, base + 8)?;
            let rptr = rd_u32(&data, base + 12)?;
            sections.push((va, vsize.max(rsize), rptr));
        }

        let rva_to_off = |rva: u32| -> Result<usize> {
            for &(va, size, raw) in &sections {
                if va <= rva && rva < va.saturating_add(size) {
                    return Ok((raw + (rva - va)) as usize);
                }
            }
            Err(MetaError::NotManaged(format!(
                "RVA 0x{rva:X} outside every section"
            )))
        };

        let cli = rva_to_off(cli_rva)?;
        let md_rva = rd_u32(&data, cli + 8)?;
        let md = rva_to_off(md_rva)?;
        if data.get(md..md + 4) != Some(b"BSJB") {
            return Err(MetaError::NotManaged("bad metadata signature".into()));
        }
        let vlen = rd_u32(&data, md + 12)? as usize;
        let mut p = md + 16 + vlen;
        let nstreams = rd_u16(&data, p + 2)? as usize;
        p += 4;

        let mut streams = BTreeMap::new();
        for _ in 0..nstreams {
            let off = rd_u32(&data, p)? as usize;
            let size = rd_u32(&data, p + 4)? as usize;
            p += 8;
            let e = data[p..]
                .iter()
                .position(|&b| b == 0)
                .ok_or_else(|| MetaError::NotManaged("unterminated stream name".into()))?
                + p;
            let name = String::from_utf8_lossy(&data[p..e]).into_owned();
            p = (e + 4) & !3;
            streams.insert(name, (md + off, size));
        }

        let &(tilde, _) = streams
            .get("#~")
            .or_else(|| streams.get("#-"))
            .ok_or_else(|| MetaError::NotManaged("no #~ or #- metadata stream".into()))?;
        let heap = *data
            .get(tilde + 6)
            .ok_or_else(|| MetaError::NotManaged("truncated metadata header".into()))?;
        let str_w = if heap & 1 != 0 { 4u8 } else { 2u8 };
        let guid_w = if heap & 2 != 0 { 4u8 } else { 2u8 };
        let blob_w = if heap & 4 != 0 { 4u8 } else { 2u8 };
        let valid = rd_u64(&data, tilde + 8)?;
        let mut tp = tilde + 24;

        let mut rows = BTreeMap::new();
        for tid in 0u8..64 {
            if (valid >> tid) & 1 != 0 {
                let cnt = rd_u32(&data, tp)?;
                tp += 4;
                rows.insert(tid, cnt);
            }
        }
        if heap & 0x40 != 0 {
            tp += 4;
        }

        let mut tables = BTreeMap::new();
        for (&tid, &cnt) in &rows {
            let schema = table_schema(tid)
                .ok_or_else(|| MetaError::Unsupported(format!("metadata table 0x{tid:02X}")))?;
            let widths: Vec<u8> = schema
                .iter()
                .map(|c| match *c {
                    ColKind::U1 => 1,
                    ColKind::U2 => 2,
                    ColKind::U4 => 4,
                    ColKind::Str => str_w,
                    ColKind::Guid => guid_w,
                    ColKind::Blob => blob_w,
                    ColKind::Table(t) => {
                        if rows.get(&t).copied().unwrap_or(0) < 0x10000 {
                            2
                        } else {
                            4
                        }
                    }
                    ColKind::Coded(name) => {
                        let (bits, tabs) = coded_spec(name);
                        let m = tabs
                            .iter()
                            .filter_map(|t| *t)
                            .map(|t| rows.get(&t).copied().unwrap_or(0))
                            .max()
                            .unwrap_or(0);
                        if m < (1u32 << (16 - bits)) {
                            2
                        } else {
                            4
                        }
                    }
                })
                .collect();
            let row_size: usize = widths.iter().map(|&w| w as usize).sum();
            tables.insert(
                tid,
                TableLayout {
                    offset: tp,
                    widths,
                    row_size,
                },
            );
            tp += row_size * (cnt as usize);
        }

        Ok(Self {
            data,
            path,
            sections,
            streams,
            rows,
            tables,
        })
    }

    pub fn count(&self, tid: u8) -> u32 {
        self.rows.get(&tid).copied().unwrap_or(0)
    }

    pub fn sections(&self) -> &[(u32, u32, u32)] {
        &self.sections
    }

    fn row(&self, tid: u8, idx: u32) -> Result<Vec<u32>> {
        let lay = self
            .tables
            .get(&tid)
            .ok_or_else(|| MetaError::NotManaged(format!("missing table 0x{tid:02X}")))?;
        let mut q = lay.offset + lay.row_size * (idx as usize - 1);
        let mut out = Vec::with_capacity(lay.widths.len());
        for &w in &lay.widths {
            let v = match w {
                1 => *self
                    .data
                    .get(q)
                    .ok_or_else(|| MetaError::NotManaged("row EOF".into()))? as u32,
                2 => rd_u16(&self.data, q)? as u32,
                4 => rd_u32(&self.data, q)?,
                _ => unreachable!(),
            };
            out.push(v);
            q += w as usize;
        }
        Ok(out)
    }

    fn string(&self, idx: u32) -> Result<String> {
        let &(base, _) = self
            .streams
            .get("#Strings")
            .ok_or_else(|| MetaError::NotManaged("no #Strings stream".into()))?;
        let o = base + idx as usize;
        let end = self.data[o..]
            .iter()
            .position(|&b| b == 0)
            .ok_or_else(|| MetaError::NotManaged("unterminated string".into()))?
            + o;
        Ok(String::from_utf8_lossy(&self.data[o..end]).into_owned())
    }

    fn blob(&self, idx: u32) -> Result<&[u8]> {
        let &(base, _) = self
            .streams
            .get("#Blob")
            .ok_or_else(|| MetaError::NotManaged("no #Blob stream".into()))?;
        let o = base + idx as usize;
        let end = (o + 5).min(self.data.len());
        let mut r = BlobReader::new(&self.data[o..end]);
        let n = r.compressed()? as usize;
        let start = o + r.p;
        self.data
            .get(start..start + n)
            .ok_or_else(|| MetaError::NotManaged("truncated blob".into()))
    }

    fn guid(&self, idx: u32) -> Option<&[u8]> {
        if idx == 0 {
            return None;
        }
        let &(base, _) = self.streams.get("#GUID")?;
        let o = base + 16 * (idx as usize - 1);
        self.data.get(o..o + 16)
    }

    fn decode(coded_name: &str, v: u32) -> (Option<u8>, u32) {
        let (bits, tabs) = coded_spec(coded_name);
        let tag = (v & ((1u32 << bits) - 1)) as usize;
        let row = v >> bits;
        (tabs.get(tag).copied().flatten(), row)
    }

    pub fn name(&self) -> Option<String> {
        if self.count(0x20) == 0 {
            return None;
        }
        let r = self.row(0x20, 1).ok()?;
        self.string(r[7]).ok()
    }

    pub fn version(&self) -> Option<String> {
        if self.count(0x20) == 0 {
            return None;
        }
        let r = self.row(0x20, 1).ok()?;
        Some(format!("{}.{}.{}.{}", r[1], r[2], r[3], r[4]))
    }

    pub fn mvid(&self) -> Option<String> {
        let r = self.row(0x00, 1).ok()?;
        self.guid(r[2]).map(hex::encode)
    }

    pub fn references(&self) -> Result<Vec<(String, String)>> {
        let mut out = Vec::new();
        for i in 1..=self.count(0x23) {
            let r = self.row(0x23, i)?;
            out.push((
                self.string(r[6])?,
                format!("{}.{}.{}.{}", r[0], r[1], r[2], r[3]),
            ));
        }
        Ok(out)
    }

    pub fn assembly_full_name(&self) -> Result<(String, String, String)> {
        let r = self.row(0x20, 1)?;
        let name = self.string(r[7])?;
        let culture_raw = self.string(r[8])?;
        let culture = if culture_raw.is_empty() {
            "neutral".to_string()
        } else {
            culture_raw
        };
        let key = self.blob(r[6])?;
        let token = if key.is_empty() {
            "null".to_string()
        } else {
            let mut h = Sha1::new();
            h.update(key);
            let digest = h.finalize();
            let mut last8 = [0u8; 8];
            for i in 0..8 {
                last8[i] = digest[digest.len() - 1 - i];
            }
            hex::encode(last8)
        };
        let ver = format!("{}.{}.{}.{}", r[1], r[2], r[3], r[4]);
        let full = format!("{name}, Version={ver}, Culture={culture}, PublicKeyToken={token}");
        Ok((name, ver, full))
    }

    fn enclosing_map(&self) -> Result<BTreeMap<u32, u32>> {
        let mut m = BTreeMap::new();
        for i in 1..=self.count(0x29) {
            let r = self.row(0x29, i)?;
            m.insert(r[0], r[1]);
        }
        Ok(m)
    }

    fn method_owner_map(&self) -> Result<Vec<u32>> {
        let n = self.count(0x02) as usize;
        let nm = self.count(0x06) as usize;
        let mut owner = vec![0u32; nm + 1];
        let mut starts = Vec::with_capacity(n);
        for i in 1..=n {
            starts.push(self.row(0x02, i as u32)?[5] as usize);
        }
        for t in 0..n {
            let start = starts[t];
            let end = if t + 1 < n { starts[t + 1] } else { nm + 1 };
            let cap = end.min(nm + 1);
            for m in start..cap {
                owner[m] = (t + 1) as u32;
            }
        }
        Ok(owner)
    }

    fn typedef_slash_name(&self, mut idx: u32, enc: &BTreeMap<u32, u32>) -> Result<(String, String)> {
        let r = self.row(0x02, idx)?;
        let mut ns = self.string(r[2])?;
        let mut nm = self.string(r[1])?;
        while let Some(&outer) = enc.get(&idx) {
            idx = outer;
            let o = self.row(0x02, idx)?;
            nm = format!("{}/{}", self.string(o[1])?, nm);
            ns = self.string(o[2])?;
        }
        Ok((ns, nm))
    }

    fn typeref_simple_name(&self, idx: u32) -> Result<(String, String)> {
        let r = self.row(0x01, idx)?;
        Ok((self.string(r[2])?, self.string(r[1])?))
    }

    pub fn types(&self) -> Result<Vec<(String, String)>> {
        let enc = self.enclosing_map()?;
        let mut out = Vec::with_capacity(self.count(0x02) as usize);
        for i in 1..=self.count(0x02) {
            out.push(self.typedef_slash_name(i, &enc)?);
        }
        Ok(out)
    }

    pub fn runtime_initialize_methods(&self) -> Result<Vec<RiolMethod>> {
        let enc = self.enclosing_map()?;
        let owner = self.method_owner_map()?;
        let mut out = Vec::new();
        for i in 1..=self.count(0x0C) {
            let r = self.row(0x0C, i)?;
            let (ptid, pidx) = Self::decode("HasCustomAttribute", r[0]);
            if ptid != Some(0x06) {
                continue;
            }
            let (tid, tidx) = Self::decode("CustomAttributeType", r[1]);
            let (at_ns, at_name, sig) = match tid {
                Some(0x06) => {
                    let ow = owner.get(tidx as usize).copied().unwrap_or(0);
                    let (ns, nm) = if ow > 0 {
                        self.typedef_slash_name(ow, &enc)?
                    } else {
                        (String::new(), "?".to_string())
                    };
                    (ns, nm, self.blob(self.row(0x06, tidx)?[4])?)
                }
                Some(0x0A) => {
                    let mr = self.row(0x0A, tidx)?;
                    let (mp_tid, mp_idx) = Self::decode("MemberRefParent", mr[0]);
                    let (ns, nm) = match mp_tid {
                        Some(0x01) => self.typeref_simple_name(mp_idx)?,
                        Some(0x02) => self.typedef_slash_name(mp_idx, &enc)?,
                        _ => (String::new(), "?".to_string()),
                    };
                    (ns, nm, self.blob(mr[2])?)
                }
                _ => continue,
            };
            if at_ns != "UnityEngine" || at_name != "RuntimeInitializeOnLoadMethodAttribute" {
                continue;
            }
            let val = self.blob(r[2])?;
            let nparams = sig.get(1).copied().unwrap_or(0);
            if val.get(0..2) != Some(&[1, 0]) {
                return Err(MetaError::NotManaged(format!(
                    "{}: bad custom attribute prolog",
                    self.path.as_deref().unwrap_or("<memory>")
                )));
            }
            let load_types = if nparams == 1 {
                let b = val
                    .get(2..6)
                    .ok_or_else(|| MetaError::NotManaged("truncated RIOL arg".into()))?;
                i32::from_le_bytes([b[0], b[1], b[2], b[3]])
            } else {
                0
            };
            let t = owner.get(pidx as usize).copied().unwrap_or(0);
            let (ns, cls) = self.typedef_slash_name(t, &enc)?;
            let method_name = self.string(self.row(0x06, pidx)?[3])?;
            out.push(RiolMethod {
                nameSpace: ns,
                className: cls,
                methodName: method_name,
                loadTypes: load_types,
            });
        }
        Ok(out)
    }

    fn nested_type_name(&self, table: u8, idx: u32) -> Result<AttrTypeName> {
        let r = self.row(table, idx)?;
        match table {
            0x01 => {
                let (scope_t, scope_i) = Self::decode("ResolutionScope", r[0]);
                let outer = if scope_t == Some(0x01) && scope_i != 0 {
                    Some(Box::new(self.nested_type_name(0x01, scope_i)?))
                } else {
                    None
                };
                Ok(AttrTypeName {
                    namespace: self.string(r[2])?,
                    name: self.string(r[1])?,
                    outer,
                })
            }
            0x02 => {
                let mut outer = None;
                for k in 1..=self.count(0x29) {
                    let nr = self.row(0x29, k)?;
                    if nr[0] == idx {
                        outer = Some(Box::new(self.nested_type_name(0x02, nr[1])?));
                    }
                }
                Ok(AttrTypeName {
                    namespace: self.string(r[2])?,
                    name: self.string(r[1])?,
                    outer,
                })
            }
            _ => Err(MetaError::Unsupported(format!(
                "type in table 0x{table:x}"
            ))),
        }
    }

    /// Decodes assembly-level custom attributes with arguments (matches `derive/ecma335.py`).
    pub fn assembly_attributes_decoded(&self, skip: &[&str]) -> Result<Vec<DecodedAssemblyAttr>> {
        let (_, tabs) = coded_spec("HasCustomAttribute");
        let asm_tag = tabs.iter().position(|&t| t == Some(0x20)).unwrap() as u32;
        let parent_coded = (1u32 << 5) | asm_tag;

        let mut out = Vec::new();
        for k in 1..=self.count(0x0C) {
            let r = self.row(0x0C, k)?;
            if r[0] != parent_coded {
                continue;
            }
            let (t, i) = Self::decode("CustomAttributeType", r[1]);
            let (atype, sig) = match t {
                Some(0x0A) => {
                    let mr = self.row(0x0A, i)?;
                    let (ct, ci) = Self::decode("MemberRefParent", mr[0]);
                    let ct = ct.ok_or_else(|| {
                        MetaError::Unsupported("attribute constructor on a non-type parent".into())
                    })?;
                    if ct != 0x01 && ct != 0x02 {
                        return Err(MetaError::Unsupported(
                            "attribute constructor on a non-type parent".into(),
                        ));
                    }
                    (self.nested_type_name(ct, ci)?, self.blob(mr[2])?)
                }
                Some(0x06) => {
                    let sig = self.blob(self.row(0x06, i)?[4])?;
                    let mut owner = 0u32;
                    for k2 in 1..=self.count(0x02) {
                        if self.row(0x02, k2)?[5] <= i {
                            owner = k2;
                        }
                    }
                    (self.nested_type_name(0x02, owner)?, sig)
                }
                _ => continue,
            };
            if skip.contains(&atype.name.as_str()) {
                continue;
            }
            let params = self.ctor_params(&mut BlobReader::new(sig))?;
            let val = self.blob(r[2])?;
            let (fixed, named) = self.decode_values(&mut BlobReader::new(val), &params)?;
            out.push(DecodedAssemblyAttr {
                attr_type: atype,
                fixed,
                named,
            });
        }
        Ok(out)
    }

    fn sig_type(&self, b: &mut BlobReader<'_>) -> Result<AttrElemType> {
        let e = b.u1()?;
        if (0x02..0x0F).contains(&e) || e == 0x1C {
            return Ok(AttrElemType::Prim(e));
        }
        if e == 0x12 || e == 0x11 {
            let coded = b.compressed()?;
            let (t, i) = Self::decode("TypeDefOrRef", coded);
            let t = t.ok_or_else(|| MetaError::Unsupported("invalid TypeDefOrRef".into()))?;
            let tn = self.nested_type_name(t, i)?;
            if e == 0x12 && tn.namespace == "System" && tn.name == "Type" {
                return Ok(AttrElemType::Type);
            }
            return Err(MetaError::Unsupported(format!(
                "attribute parameter of type {}.{}",
                tn.namespace, tn.name
            )));
        }
        if e == 0x1D {
            return Ok(AttrElemType::Array(Box::new(self.sig_type(b)?)));
        }
        Err(MetaError::Unsupported(format!("signature element 0x{e:x}")))
    }

    fn ctor_params(&self, b: &mut BlobReader<'_>) -> Result<Vec<AttrElemType>> {
        let _cc = b.u1()?;
        let n = b.compressed()? as usize;
        if b.u1()? != 0x01 {
            return Err(MetaError::Unsupported(
                "constructor with a return type".into(),
            ));
        }
        let mut out = Vec::with_capacity(n);
        for _ in 0..n {
            out.push(self.sig_type(b)?);
        }
        Ok(out)
    }

    fn read_tag(&self, b: &mut BlobReader<'_>) -> Result<AttrElemType> {
        let e = b.u1()?;
        match e {
            0x50 => Ok(AttrElemType::Type),
            0x51 => Ok(AttrElemType::Prim(0x1C)),
            0x1D => Ok(AttrElemType::Array(Box::new(self.read_tag(b)?))),
            0x55 => Err(MetaError::Unsupported("enum attribute argument".into())),
            _ => Ok(AttrElemType::Prim(e)),
        }
    }

    fn read_value(&self, b: &mut BlobReader<'_>, t: &AttrElemType) -> Result<AttrValue> {
        match t {
            AttrElemType::Type => Ok(AttrValue::Type(b.ser_string()?)),
            AttrElemType::Array(inner) => {
                let n = b.u32()?;
                if n == 0xFFFF_FFFF {
                    return Ok(AttrValue::Null);
                }
                let mut items = Vec::with_capacity(n as usize);
                for _ in 0..n {
                    items.push(self.read_value(b, inner)?);
                }
                Ok(AttrValue::Array((**inner).clone(), items))
            }
            AttrElemType::Prim(e) => match *e {
                0x1C => {
                    let tag = self.read_tag(b)?;
                    self.read_value(b, &tag)
                }
                0x0E => match b.ser_string()? {
                    None => Ok(AttrValue::Null),
                    Some(s) => Ok(AttrValue::Str(s)),
                },
                0x02 => Ok(AttrValue::Bool(b.u1()? != 0)),
                0x03 | 0x07 => Ok(AttrValue::UInt(b.u16()? as u64)),
                0x04 => Ok(AttrValue::Int(b.i8()? as i64)),
                0x05 => Ok(AttrValue::UInt(b.u1()? as u64)),
                0x06 => Ok(AttrValue::Int(b.i16()? as i64)),
                0x08 => Ok(AttrValue::Int(b.i32()? as i64)),
                0x09 => Ok(AttrValue::UInt(b.u32()? as u64)),
                0x0A => Ok(AttrValue::Int(b.i64()?)),
                0x0B => Ok(AttrValue::UInt(b.u64()?)),
                0x0C | 0x0D => Err(MetaError::Unsupported(
                    "floating-point attribute argument".into(),
                )),
                other => Err(MetaError::Unsupported(format!(
                    "attribute primitive element 0x{other:x}"
                ))),
            },
        }
    }

    fn decode_values(
        &self,
        b: &mut BlobReader<'_>,
        params: &[AttrElemType],
    ) -> Result<(Vec<AttrValue>, Vec<CustomAttrArg>)> {
        if b.u16()? != 1 {
            return Err(MetaError::NotManaged("custom attribute prolog".into()));
        }
        let mut fixed = Vec::with_capacity(params.len());
        for t in params {
            fixed.push(self.read_value(b, t)?);
        }
        let num_named = b.u16()? as usize;
        let mut named = Vec::with_capacity(num_named);
        for _ in 0..num_named {
            let kind = if b.u1()? == 0x53 { "field" } else { "property" };
            let t = self.read_tag(b)?;
            let name = b
                .ser_string()?
                .ok_or_else(|| MetaError::NotManaged("null named arg name".into()))?;
            let value = self.read_value(b, &t)?;
            named.push(CustomAttrArg { kind, name, value });
        }
        Ok((fixed, named))
    }
}
