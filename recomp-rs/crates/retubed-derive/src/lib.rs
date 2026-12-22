use anyhow::{bail, Context, Result};
use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use retubed_formats::ecma335::{Assembly, AttrElemType, AttrTypeName, AttrValue};
use retubed_formats::il2cpp::Literals;
use retubed_formats::unityfs::{read_bundle, SerializedFile};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use zip::ZipArchive;

pub const DEFAULT_BUILD: &str = "v200599";

const SKIP_ATTRS: &[&str] = &[
    "CompilationRelaxationsAttribute",
    "RuntimeCompatibilityAttribute",
    "DebuggableAttribute",
    "ExtensionAttribute",
    "TargetFrameworkAttribute",
];

const SIRENIX: &[&str] = &[
    "Sirenix.OdinInspector.Attributes",
    "Sirenix.Utilities",
    "Sirenix.Serialization.Config",
    "Sirenix.Serialization",
];
const MARKDIG: &[&str] = &["BrewedInk.MarkdownSupport.Markdig"];

pub struct ApkSource {
    path: PathBuf,
    zip: Option<ZipArchive<File>>,
}

impl ApkSource {
    pub fn open(path: &Path) -> Result<Self> {
        let zip = if path.is_file() {
            let f = File::open(path).with_context(|| format!("open apk {}", path.display()))?;
            Some(ZipArchive::new(f).with_context(|| format!("read zip {}", path.display()))?)
        } else {
            None
        };
        Ok(Self {
            path: path.to_path_buf(),
            zip,
        })
    }

    pub fn read(&mut self, name: &str) -> Result<Vec<u8>> {
        if let Some(ref mut z) = self.zip {
            let mut entry = z
                .by_name(name)
                .with_context(|| format!("{name} not in {}", self.path.display()))?;
            let mut buf = Vec::with_capacity(entry.size() as usize);
            entry.read_to_end(&mut buf)?;
            return Ok(buf);
        }
        let mut p1 = self.path.clone();
        for seg in name.split('/') {
            p1.push(seg);
        }
        if p1.is_file() {
            return Ok(fs::read(&p1)?);
        }
        let base = Path::new(name)
            .file_name()
            .with_context(|| format!("invalid entry {name}"))?;
        let p2 = self.path.join(base);
        if p2.is_file() {
            return Ok(fs::read(&p2)?);
        }
        bail!("{name} not in {}", self.path.display());
    }
}

fn rd_i32_le(d: &[u8], o: usize) -> Result<i32> {
    Ok(i32::from_le_bytes(d.get(o..o + 4).context("i32 EOF")?.try_into()?))
}

fn rd_i64_le(d: &[u8], o: usize) -> Result<i64> {
    Ok(i64::from_le_bytes(d.get(o..o + 8).context("i64 EOF")?.try_into()?))
}

fn rd_f32_le(d: &[u8], o: usize) -> Result<f32> {
    Ok(f32::from_le_bytes(d.get(o..o + 4).context("f32 EOF")?.try_into()?))
}

// --- 185: managed resources ------------------------------------------------------------------
pub fn highlight_table(apk: &mut ApkSource) -> Result<Vec<u8>> {
    let d = apk.read(
        "assets/bin/Data/Managed/Resources/BrewedInk.MarkdownSupport.Highlight.dll-resources.dat",
    )?;
    let hsize = rd_i32_le(&d, 0)? as usize;
    let count = rd_i32_le(&d, 4)? as usize;
    let mut p = 8usize;
    let mut ents = Vec::with_capacity(count);
    for _ in 0..count {
        let size = rd_i32_le(&d, p)? as usize;
        let nlen = rd_i32_le(&d, p + 4)? as usize;
        p += 8;
        let name = std::str::from_utf8(d.get(p..p + nlen).context("res name")?)?.to_string();
        p += nlen;
        ents.push((name, size));
    }
    if p != hsize && p != hsize + 4 {
        bail!("resources header: parsed to {p}, header size {hsize}");
    }
    p = if p == hsize + 4 { hsize + 4 } else { hsize };
    let mut out = String::new();
    for (name, size) in ents {
        let data = d.get(p..p + size).context("res payload")?;
        p += size;
        let mut h = Sha256::new();
        h.update(data);
        let sha = hex::encode(h.finalize());
        out.push_str(&format!("//== RESOURCE {name} {size} {sha}\n"));
        let b = B64.encode(data);
        for chunk in b.as_bytes().chunks(76) {
            out.push_str(std::str::from_utf8(chunk)?);
            out.push('\n');
        }
    }
    if p != d.len() {
        bail!("resources: {} trailing bytes", d.len() - p);
    }
    Ok(out.into_bytes())
}

// --- 134 / 184: assembly attributes ----------------------------------------------------------
fn prim_name(e: u8) -> Result<&'static str> {
    Ok(match e {
        0x02 => "System.Boolean",
        0x03 => "System.Char",
        0x04 => "System.SByte",
        0x05 => "System.Byte",
        0x06 => "System.Int16",
        0x07 => "System.UInt16",
        0x08 => "System.Int32",
        0x09 => "System.UInt32",
        0x0A => "System.Int64",
        0x0B => "System.UInt64",
        0x0E => "System.String",
        0x1C => "System.Object",
        other => bail!("unsupported primitive elem 0x{other:x}"),
    })
}

fn simple_generic_name(n: &str) -> String {
    match n.find('`') {
        None => n.to_string(),
        Some(i) => {
            let arity: usize = n[i + 1..].parse().unwrap_or(1);
            let commas = ",".repeat(arity.saturating_sub(1));
            format!("{}<{commas}>", &n[..i])
        }
    }
}

fn cs_type(t: &AttrTypeName) -> String {
    if let Some(ref outer) = t.outer {
        format!("{}.{}", cs_type(outer), simple_generic_name(&t.name))
    } else if t.namespace.is_empty() {
        format!("global::{}", simple_generic_name(&t.name))
    } else {
        format!("global::{}.{}", t.namespace, simple_generic_name(&t.name))
    }
}

fn cs_type_string(s: &str) -> Result<String> {
    if s.contains('[') {
        bail!("closed generic type argument {s}");
    }
    let first_part = s.split(',').next().unwrap_or(s).trim();
    let mut parts = first_part.split('+');
    let p0 = parts.next().unwrap_or("");
    let (ns, first) = match p0.rfind('.') {
        Some(i) => (&p0[..i], &p0[i + 1..]),
        None => ("", p0),
    };
    let mut out = if ns.is_empty() {
        format!("global::{}", simple_generic_name(first))
    } else {
        format!("global::{ns}.{}", simple_generic_name(first))
    };
    for p in parts {
        out.push('.');
        out.push_str(&simple_generic_name(p));
    }
    Ok(out)
}

fn cs_string_lit(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.encode_utf16() {
        if c == 0x22 || c == 0x5C {
            out.push('\\');
            out.push(c as u8 as char);
        } else if !(32..=126).contains(&c) {
            out.push_str(&format!("\\u{c:04X}"));
        } else {
            out.push(c as u8 as char);
        }
    }
    out.push('"');
    out
}

fn cs_value(v: &AttrValue) -> Result<String> {
    Ok(match v {
        AttrValue::Null => "null".to_string(),
        AttrValue::Str(s) => cs_string_lit(s),
        AttrValue::Bool(b) => if *b { "true" } else { "false" }.to_string(),
        AttrValue::Int(i) => i.to_string(),
        AttrValue::UInt(u) => u.to_string(),
        AttrValue::Type(None) => "null".to_string(),
        AttrValue::Type(Some(s)) => format!("typeof({})", cs_type_string(s)?),
        AttrValue::Array(et, items) => {
            let en = match et {
                AttrElemType::Type => "global::System.Type".to_string(),
                AttrElemType::Prim(e) => format!("global::{}", prim_name(*e)?),
                AttrElemType::Array(_) => bail!("nested array attribute element"),
            };
            let vals: Vec<String> = items.iter().map(cs_value).collect::<Result<_>>()?;
            format!("new {en}[] {{ {} }}", vals.join(", "))
        }
    })
}

fn asm_attr_section(dll_path: &Path) -> Result<Vec<String>> {
    let a = Assembly::load(dll_path)?;
    let (name, version, full) = a.assembly_full_name()?;
    let mut lines = vec![
        format!("//== {name}"),
        format!("// Assembly-level attributes of {full}, read from the game build's metadata."),
        format!("[assembly: global::System.Reflection.AssemblyVersion(\"{version}\")]"),
    ];
    for attr in a.assembly_attributes_decoded(SKIP_ATTRS)? {
        let mut args: Vec<String> = attr.fixed.iter().map(cs_value).collect::<Result<_>>()?;
        for n in &attr.named {
            if n.kind == "property" {
                args.push(format!("{} = {}", n.name, cs_value(&n.value)?));
            }
        }
        for n in &attr.named {
            if n.kind == "field" {
                args.push(format!("{} = {}", n.name, cs_value(&n.value)?));
            }
        }
        lines.push(format!(
            "[assembly: {}({})]",
            cs_type(&attr.attr_type),
            args.join(", ")
        ));
    }
    Ok(lines)
}

pub fn asm_attr_table(dll_dir: &Path, assemblies: &[&str]) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    for asm in assemblies {
        out.extend(asm_attr_section(&dll_dir.join(format!("{asm}.dll")))?);
    }
    Ok((out.join("\n") + "\n").into_bytes())
}

// --- 074: hand poses -------------------------------------------------------------------------
fn aligned_string(raw: &[u8], p: usize, big: bool) -> Result<(String, usize)> {
    let n = if big {
        i32::from_be_bytes(raw.get(p..p + 4).context("str len")?.try_into()?) as usize
    } else {
        i32::from_le_bytes(raw.get(p..p + 4).context("str len")?.try_into()?) as usize
    };
    let s = String::from_utf8_lossy(raw.get(p + 4..p + 4 + n).context("str body")?).into_owned();
    let next = p + 4 + ((n + 3) & !3);
    Ok((s, next))
}

fn read_pose(raw: &[u8], mut q: usize) -> Result<(i32, Vec<[f32; 3]>, Vec<[f32; 4]>, usize)> {
    let hand = rd_i32_le(raw, q)?;
    let n = rd_i32_le(raw, q + 4)? as usize;
    q += 8;
    let mut pos = Vec::with_capacity(n);
    for _ in 0..n {
        pos.push([
            rd_f32_le(raw, q)?,
            rd_f32_le(raw, q + 4)?,
            rd_f32_le(raw, q + 8)?,
        ]);
        q += 12;
    }
    let m = rd_i32_le(raw, q)? as usize;
    q += 4;
    let mut rot = Vec::with_capacity(m);
    for _ in 0..m {
        rot.push([
            rd_f32_le(raw, q)?,
            rd_f32_le(raw, q + 4)?,
            rd_f32_le(raw, q + 8)?,
            rd_f32_le(raw, q + 12)?,
        ]);
        q += 16;
    }
    Ok((hand, pos, rot, q))
}

/// Format JSON matching Python `json.dumps(..., separators=(", ", ": "))` (default).
fn py_json_string(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\x08' => out.push_str("\\b"),
            '\x0c' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn format_py_f32(v: f32) -> String {
    let d = v as f64;
    if d == 0.0 {
        return if d.is_sign_negative() { "-0.0" } else { "0.0" }.to_string();
    }
    // Python formats floats via shortest round-trip repr with `.0` for exact integers.
    let s = serde_json::to_string(&d).unwrap_or_else(|_| format!("{d}"));
    if !s.contains('.') && !s.contains('e') && !s.contains('E') {
        format!("{s}.0")
    } else {
        s
    }
}

fn format_pose_json(hand: i32, pos: &[[f32; 3]], rot: &[[f32; 4]]) -> String {
    let pos_s: Vec<String> = pos
        .iter()
        .map(|p| {
            format!(
                "[{}, {}, {}]",
                format_py_f32(p[0]),
                format_py_f32(p[1]),
                format_py_f32(p[2])
            )
        })
        .collect();
    let rot_s: Vec<String> = rot
        .iter()
        .map(|r| {
            format!(
                "[{}, {}, {}, {}]",
                format_py_f32(r[0]),
                format_py_f32(r[1]),
                format_py_f32(r[2]),
                format_py_f32(r[3])
            )
        })
        .collect();
    format!(
        "{{\"hand\": {hand}, \"pos\": [{}], \"rot\": [{}]}}",
        pos_s.join(", "),
        rot_s.join(", ")
    )
}

pub fn hand_poses(apk: &mut ApkSource) -> Result<Vec<u8>> {
    let bundle = apk.read("assets/bin/Data/data.unity3d")?;
    let files = read_bundle(&bundle)?;
    let mut order = Vec::new();
    let mut sfs: BTreeMap<String, SerializedFile> = BTreeMap::new();
    for (path, data) in files {
        let base = Path::new(&path)
            .file_name()
            .map(|x| x.to_string_lossy().into_owned())
            .unwrap_or_else(|| path.clone());
        if let Ok(sf) = SerializedFile::parse(path, data) {
            if !sfs.contains_key(&base) {
                order.push(base.clone());
            }
            sfs.insert(base, sf);
        }
    }

    let script_class = |sf: &SerializedFile, raw: &[u8]| -> Option<String> {
        let fid = rd_i32_le(raw, 16).ok()?;
        let pid = rd_i64_le(raw, 20).ok()?;
        let target = if fid == 0 {
            sf
        } else {
            let ext = sf.externals.get((fid - 1) as usize)?;
            let base = Path::new(ext).file_name()?.to_string_lossy().into_owned();
            sfs.get(&base)?
        };
        let &(cid, _, _) = target.by_id.get(&pid)?;
        if cid != 115 {
            return None;
        }
        let m = target.raw(pid)?;
        let (_, mut q) = aligned_string(m, 0, target.big_endian).ok()?;
        q += 4 + 16;
        let (cls, _) = aligned_string(m, q, target.big_endian).ok()?;
        Some(cls)
    };

    let mut poses: Vec<(String, String)> = Vec::new();
    for base in &order {
        let sf = &sfs[base];
        for obj in &sf.objects {
            if obj.class_id != 114 {
                continue;
            }
            let Some(raw) = sf.raw(obj.path_id) else {
                continue;
            };
            if raw.len() < 40 || script_class(sf, raw).as_deref() != Some("HandPoseAsset") {
                continue;
            }
            let (name, q) = aligned_string(raw, 28, false)?;
            let (lh, lp, lr, q) = read_pose(raw, q)?;
            let (rh, rp, rr, _) = read_pose(raw, q)?;
            if lp.len() == 26 && rr.len() == 26 {
                let val = format!(
                    "{{\"left\": {}, \"right\": {}}}",
                    format_pose_json(lh, &lp, &lr),
                    format_pose_json(rh, &rp, &rr)
                );
                poses.push((name, val));
            }
        }
    }
    if !poses.iter().any(|(n, _)| n == "ClosedHand") {
        bail!("no ClosedHand HandPoseAsset in data.unity3d");
    }
    let body: Vec<String> = poses
        .into_iter()
        .map(|(n, v)| format!("{}: {v}", py_json_string(&n)))
        .collect();
    Ok(format!("{{\"poses\": {{{}}}}}", body.join(", ")).into_bytes())
}

// --- 050 / 064 / 284: string literals --------------------------------------------------------
pub fn literal_table(
    lits: &Literals,
    keys: &[String],
    build_map: &str,
    quoted: bool,
) -> Result<Vec<u8>> {
    let mut back: BTreeMap<&str, &str> = BTreeMap::new();
    for line in build_map.lines() {
        let line = line.trim_end_matches('\r');
        if let Some(rest) = line.strip_prefix("slot\t") {
            let mut parts = rest.split('\t');
            if let (Some(new_s), Some(ref_s)) = (parts.next(), parts.next()) {
                back.insert(ref_s, new_s);
            }
        }
    }
    let mut out = String::new();
    for k in keys {
        let mapped = back.get(k.as_str()).copied().unwrap_or(k.as_str());
        let va: u64 = mapped
            .parse()
            .with_context(|| format!("invalid literal slot {mapped}"))?;
        let text = lits
            .slot(va)
            .with_context(|| format!("literal slot {k}: not a string literal in this build"))?;
        if quoted {
            out.push_str(&format!("{k}\t{}\n", py_json_string(&text)));
        } else {
            out.push_str(&format!("{k}\t{text}\n"));
        }
    }
    Ok(out.into_bytes())
}

#[derive(Deserialize)]
struct SlotsFile {
    build: String,
    #[serde(rename = "050_string_literals")]
    s050: Vec<String>,
    #[serde(rename = "064_string_literal_loads")]
    s064: Vec<String>,
    #[serde(rename = "284_humanizer_literals")]
    s284: Vec<String>,
}

/// Regenerate all 7 derived tables into `out_dir`. Returns `{filename: lowercase_sha256}`.
pub fn derive(
    apk_path: &Path,
    rewind_dir: &Path,
    out_dir: &Path,
    build_map_path: Option<&Path>,
    build: &str,
    slots_path: &Path,
    port_patches_dir: &Path,
) -> Result<BTreeMap<String, String>> {
    let mut apk = ApkSource::open(apk_path)?;
    let dlls = if rewind_dir.join("assemblies").is_dir() {
        rewind_dir.join("assemblies")
    } else {
        rewind_dir.to_path_buf()
    };
    let bm_path = build_map_path
        .map(Path::to_path_buf)
        .unwrap_or_else(|| port_patches_dir.join(format!("000_build_map.{build}.tsv")));
    let bm = fs::read_to_string(&bm_path)
        .with_context(|| format!("read build map {}", bm_path.display()))?;
    let sl_text = fs::read_to_string(slots_path)
        .with_context(|| format!("read slots {}", slots_path.display()))?;
    let sl: SlotsFile = serde_json::from_str(&sl_text)?;
    if sl.build != build {
        bail!("slots file is for {}, not {build}", sl.build);
    }

    let so = apk.read("lib/arm64-v8a/libil2cpp.so")?;
    let md = apk.read("assets/bin/Data/Managed/Metadata/global-metadata.dat")?;
    let lits = Literals::parse(so, md)?;

    fs::create_dir_all(out_dir)?;
    let jobs: Vec<(String, Vec<u8>)> = vec![
        (
            format!("185_highlight_resources.{build}.txt"),
            highlight_table(&mut apk)?,
        ),
        (
            format!("134_sirenix_assembly_attributes.{build}.cs.txt"),
            asm_attr_table(&dlls, SIRENIX)?,
        ),
        (
            format!("184_markdig_assembly_attributes.{build}.cs.txt"),
            asm_attr_table(&dlls, MARKDIG)?,
        ),
        (
            format!("074_hand_poses.{build}.json"),
            hand_poses(&mut apk)?,
        ),
        (
            format!("050_string_literals.{build}.tsv"),
            literal_table(&lits, &sl.s050, &bm, false)?,
        ),
        (
            format!("064_string_literal_loads.{build}.tsv"),
            literal_table(&lits, &sl.s064, &bm, true)?,
        ),
        (
            format!("284_humanizer_literals.{build}.tsv"),
            literal_table(&lits, &sl.s284, &bm, true)?,
        ),
    ];

    let mut written = BTreeMap::new();
    for (name, data) in jobs {
        let mut h = Sha256::new();
        h.update(&data);
        let sha = hex::encode(h.finalize());
        fs::write(out_dir.join(&name), &data)?;
        written.insert(name, sha);
    }
    Ok(written)
}
