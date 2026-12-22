//! Native port of `recomp/player/mipgroups.py`: tag world textures with the `RecompWorld`
//! mipmap limit group across multi-file `.hdog` containers.

use anyhow::{bail, Context, Result};
use rayon::prelude::*;
use rayon::ThreadPoolBuilder;
use regex::Regex;
use retubed_core::progress::{emit_log, CancelToken, ProgressEvent, ProgressSink};
use retubed_formats::hdog::{read_entry, read_manifest, HdogEntry};
use retubed_formats::typetree::{TValue, TypeTreeSFile};
use retubed_formats::unityfs::{read_bundle_full, write_bundle, BundleNode, DEFAULT_BUNDLE_CHUNK};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::Path;
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

pub const GROUP: &str = "RecompWorld";
pub const SMALL: i32 = 256;
pub const STAMP: &str = "recomp_mipgroups.json";
pub const RECORD: &str = "recomp_content.json";
pub const INDEX: &str = "porttest_index.json";
pub const VERSION: u32 = 1;
pub const RULE: u32 = 1;
pub const BUNDLE_KINDS: &[[u8; 4]] = &[*b"UABR", *b"UABP"];
pub const LARGEST_FILE: u64 = (3.75 * 1073741824.0) as u64;
pub const MARGIN: u64 = 256 << 20;

const CLASS_MATERIAL: i32 = 21;
const CLASS_TEXTURE2D: i32 = 28;
const CLASS_SPRITE: i32 = 213;
const CLASS_SPRITE_ATLAS: i32 = 687_078_895;

const COPY_CHUNK: usize = 8 << 20;
const MAX_HDOG_SIZE: u64 = 1u64 << 32;

fn data_name_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"(?i)reticle|noise|lut").expect("valid regex"))
}

pub fn tool_hash() -> String {
    let mut h = Sha256::new();
    h.update(format!("retubed-content::mipgroups::v{VERSION}::r{RULE}").as_bytes());
    hex::encode(h.finalize())
}

#[derive(Debug, Clone)]
pub struct TexInfo {
    pub name: String,
    pub width: i32,
    pub height: i32,
    pub mips: i32,
    pub ignore: bool,
    pub group: String,
}

#[derive(Debug, Clone)]
pub struct BundleScan {
    pub bundle: String,
    pub tex: Vec<((String, i64), TexInfo)>,
    pub mat: Vec<(String, i64)>,
    pub spr: Vec<(String, i64)>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileMeta {
    pub size: u64,
    pub sha256: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StampEntry {
    pub name: String,
    pub size: u64,
    pub sha256: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MipStamp {
    pub version: u32,
    pub tool: String,
    #[serde(default = "default_rule")]
    pub rule: u32,
    pub group: String,
    #[serde(default)]
    pub partial: bool,
    #[serde(default)]
    pub world: usize,
    #[serde(default)]
    pub tagged: usize,
    #[serde(default)]
    pub files: BTreeMap<String, FileMeta>,
    #[serde(default)]
    pub entries: Vec<StampEntry>,
    #[serde(default)]
    pub record: Option<String>,
    #[serde(default)]
    pub seconds: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bundles: Option<Vec<String>>,
}

fn default_rule() -> u32 {
    1
}

/// RULE for one texture: returns true if it belongs in `RecompWorld`.
pub fn is_world(tex: &TexInfo, used_by_material: bool, used_by_sprite: bool) -> bool {
    if tex.mips.max(1) <= 1 || tex.ignore || !tex.group.is_empty() {
        return false;
    }
    if !used_by_material || used_by_sprite {
        return false;
    }
    if tex.width.max(tex.height) <= SMALL {
        return false;
    }
    !data_name_re().is_match(&tex.name)
}

/// Compute the `(CAB_name, path_id)` set of world textures across all bundles.
pub fn world_set(scans: &[BundleScan]) -> HashSet<(String, i64)> {
    let mut mat: HashSet<(String, i64)> = HashSet::new();
    let mut spr: HashSet<(String, i64)> = HashSet::new();
    let mut tex: HashMap<(String, i64), &TexInfo> = HashMap::new();
    for s in scans {
        for (k, v) in &s.tex {
            tex.insert(k.clone(), v);
        }
        for k in &s.mat {
            mat.insert(k.clone());
        }
        for k in &s.spr {
            spr.insert(k.clone());
        }
    }
    tex.into_iter()
        .filter(|(k, v)| is_world(v, mat.contains(k), spr.contains(k)))
        .map(|(k, _)| k)
        .collect()
}

fn is_bundle_kind(fourcc: &[u8; 4]) -> bool {
    BUNDLE_KINDS.iter().any(|k| k == fourcc)
}

fn is_serialized_node(node: &BundleNode) -> bool {
    if node.path.ends_with(".resS") || node.path.ends_with(".resource") {
        return false;
    }
    if node.flags & 4 != 0 {
        return true;
    }
    node.data.len() >= 48
        && u32::from_be_bytes([node.data[8], node.data[9], node.data[10], node.data[11]]) == 22
}

fn resolve_pptr(sf: &TypeTreeSFile, self_name: &str, pptr: Option<&TValue>) -> Option<(String, i64)> {
    let p = pptr?;
    let fid = p.field("m_FileID").and_then(TValue::as_i32).unwrap_or(0);
    let pid = p.field("m_PathID").and_then(TValue::as_i64).unwrap_or(0);
    sf.resolve_pptr(self_name, fid, pid)
}

fn iter_map_values<'a>(val: Option<&'a TValue>) -> impl Iterator<Item = &'a TValue> {
    val.and_then(TValue::as_array)
        .into_iter()
        .flatten()
        .filter_map(|kv| match kv {
            TValue::Struct(_) => kv.field("second"),
            TValue::Array(arr) if arr.len() == 2 => Some(&arr[1]),
            _ => None,
        })
}

/// Scan one UnityFS bundle for Texture2D entries and Material/Sprite/SpriteAtlas texture refs.
pub fn scan_bundle_native(bundle_name: &str, data: &[u8]) -> Result<BundleScan> {
    let bundle = read_bundle_full(data)?;
    let mut tex = Vec::new();
    let mut mat = Vec::new();
    let mut spr = Vec::new();

    for node in &bundle.nodes {
        if !is_serialized_node(node) {
            continue;
        }
        let sf = TypeTreeSFile::parse(node.data.clone())
            .with_context(|| format!("mipgroups scan {:?} in {}", node.path, bundle_name))?;
        let self_name = node.path.rsplit(['/', '\\']).next().unwrap_or(&node.path);

        for &pid in &sf.order {
            let Some(cid) = sf.class_id(pid) else {
                continue;
            };
            match cid {
                CLASS_TEXTURE2D => {
                    let tv = sf.read_tree(pid, false)?;
                    let info = TexInfo {
                        name: tv
                            .field("m_Name")
                            .and_then(TValue::as_str)
                            .unwrap_or("")
                            .to_string(),
                        width: tv.field("m_Width").and_then(TValue::as_i32).unwrap_or(0),
                        height: tv.field("m_Height").and_then(TValue::as_i32).unwrap_or(0),
                        mips: tv.field("m_MipCount").and_then(TValue::as_i32).unwrap_or(1),
                        ignore: tv
                            .field("m_IgnoreMipmapLimit")
                            .and_then(TValue::as_bool)
                            .unwrap_or(false),
                        group: tv
                            .field("m_MipmapLimitGroupName")
                            .and_then(TValue::as_str)
                            .unwrap_or("")
                            .to_string(),
                    };
                    tex.push(((self_name.to_string(), pid), info));
                }
                CLASS_MATERIAL => {
                    let tv = sf.read_tree(pid, false)?;
                    let tex_envs = tv
                        .field("m_SavedProperties")
                        .and_then(|sp| sp.field("m_TexEnvs"));
                    for v in iter_map_values(tex_envs) {
                        if let Some(r) = resolve_pptr(&sf, self_name, v.field("m_Texture")) {
                            mat.push(r);
                        }
                    }
                }
                CLASS_SPRITE => {
                    let tv = sf.read_tree(pid, false)?;
                    if let Some(rd) = tv.field("m_RD") {
                        for k in ["texture", "alphaTexture"] {
                            if let Some(r) = resolve_pptr(&sf, self_name, rd.field(k)) {
                                spr.push(r);
                            }
                        }
                    }
                }
                CLASS_SPRITE_ATLAS => {
                    let tv = sf.read_tree(pid, false)?;
                    for v in iter_map_values(tv.field("m_RenderDataMap")) {
                        for k in ["texture", "alphaTexture"] {
                            if let Some(r) = resolve_pptr(&sf, self_name, v.field(k)) {
                                spr.push(r);
                            }
                        }
                    }
                }
                _ => {}
            }
        }
    }

    Ok(BundleScan {
        bundle: bundle_name.to_string(),
        tex,
        mat,
        spr,
    })
}

/// Tag every Texture2D matching `keys` inside one UnityFS bundle with `m_MipmapLimitGroupName = group`.
/// Returns `(Some(repacked_bytes), count)` when changed, or `(None, 0)` when untouched.
pub fn tag_bundle_native(
    data: &[u8],
    keys: &HashSet<(String, i64)>,
    group: &str,
) -> Result<(Option<Vec<u8>>, usize)> {
    let mut bundle = read_bundle_full(data)?;
    let mut total = 0usize;

    for node in &mut bundle.nodes {
        if !is_serialized_node(node) {
            continue;
        }
        let self_name = node
            .path
            .rsplit(['/', '\\'])
            .next()
            .unwrap_or(&node.path)
            .to_string();
        if !keys.iter().any(|(cab, _)| cab == &self_name) {
            continue;
        }
        let mut sf = TypeTreeSFile::parse(node.data.clone())
            .with_context(|| format!("mipgroups tag {:?}", node.path))?;
        let mut node_changed = false;
        let order = sf.order.clone();
        for pid in order {
            if sf.class_id(pid) != Some(CLASS_TEXTURE2D) {
                continue;
            }
            if !keys.contains(&(self_name.clone(), pid)) {
                continue;
            }
            let mut tv = sf.read_tree(pid, true)?;
            if tv.field("m_MipmapLimitGroupName").and_then(TValue::as_str) == Some(group) {
                continue;
            }
            if tv.set_field("m_MipmapLimitGroupName", TValue::Str(group.to_string())) {
                sf.write_tree(pid, &tv)?;
                node_changed = true;
                total += 1;
            }
        }
        if node_changed {
            node.data = sf.write()?;
        }
    }

    if total == 0 {
        return Ok((None, 0));
    }
    Ok((Some(write_bundle(&bundle, DEFAULT_BUNDLE_CHUNK)?), total))
}

fn sha256_file(path: &Path) -> Result<String> {
    let mut f = File::open(path).with_context(|| format!("open {}", path.display()))?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; COPY_CHUNK];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(hex::encode(h.finalize()))
}

fn write_json_atomic<T: Serialize>(path: &Path, val: &T) -> Result<()> {
    let tmp = path.with_file_name(format!(
        "{}.tmp",
        path.file_name().unwrap_or_default().to_string_lossy()
    ));
    let bytes = serde_json::to_vec_pretty(val)?;
    fs::write(&tmp, bytes)?;
    fs::rename(&tmp, path)?;
    Ok(())
}

fn write_str7(out: &mut impl Write, s: &str, h: &mut Sha256) -> Result<()> {
    let b = s.as_bytes();
    let mut n = b.len();
    let mut hdr = Vec::with_capacity(5);
    loop {
        let mut x = (n & 0x7F) as u8;
        n >>= 7;
        if n != 0 {
            x |= 0x80;
        }
        hdr.push(x);
        if n == 0 {
            break;
        }
    }
    out.write_all(&hdr)?;
    h.update(&hdr);
    out.write_all(b)?;
    h.update(b);
    Ok(())
}

#[cfg(windows)]
fn free_disk_space(path: &Path) -> Option<u64> {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    #[link(name = "kernel32")]
    extern "system" {
        fn GetDiskFreeSpaceExW(
            lp_directory_name: *const u16,
            lp_free_bytes_available_to_caller: *mut u64,
            lp_total_number_of_bytes: *mut u64,
            lp_total_number_of_free_bytes: *mut u64,
        ) -> i32;
    }
    let dir = if path.is_dir() {
        path
    } else {
        path.parent().unwrap_or(path)
    };
    let wide: Vec<u16> = OsStr::new(dir)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let mut avail = 0u64;
    let mut total = 0u64;
    let mut free = 0u64;
    let ok = unsafe { GetDiskFreeSpaceExW(wide.as_ptr(), &mut avail, &mut total, &mut free) };
    if ok != 0 {
        Some(avail)
    } else {
        None
    }
}

#[cfg(not(windows))]
fn free_disk_space(_path: &Path) -> Option<u64> {
    None
}

/// Converted module files in `content` (from `recomp_content.json` outputs, else `footlong.base*.hdog`).
pub fn module_files(content: &Path) -> Vec<String> {
    let mut files: Vec<String> = Vec::new();
    if let Ok(text) = fs::read_to_string(content.join(RECORD)) {
        if let Ok(val) = serde_json::from_str::<serde_json::Value>(&text) {
            if let Some(stages) = val.get("stages").and_then(|v| v.as_object()) {
                for s in ["bundles", "addons"] {
                    if let Some(outs) = stages
                        .get(s)
                        .and_then(|st| st.get("outputs"))
                        .and_then(|o| o.as_object())
                    {
                        for name in outs.keys() {
                            if name.ends_with(".hdog") && !files.contains(name) {
                                files.push(name.clone());
                            }
                        }
                    }
                }
            }
        }
    }
    if files.is_empty() {
        if let Ok(rd) = fs::read_dir(content) {
            for ent in rd.flatten() {
                let name = ent.file_name().to_string_lossy().into_owned();
                if name.starts_with("footlong.base") && name.ends_with(".hdog") {
                    files.push(name);
                }
            }
        }
        files.sort();
    }
    files.into_iter().filter(|n| content.join(n).is_file()).collect()
}

pub fn clean_parts(content: &Path) {
    let Ok(rd) = fs::read_dir(content) else {
        return;
    };
    for ent in rd.flatten() {
        let name = ent.file_name().to_string_lossy().into_owned();
        if name.ends_with(".hdog.part") || name.ends_with(".link") {
            let _ = fs::remove_file(ent.path());
        }
    }
}

fn update_index(content: &Path, first_manifest: &[HdogEntry], only_if_changed: bool) -> Result<Option<(u64, String)>> {
    let p = content.join(INDEX);
    let Ok(text) = fs::read_to_string(&p) else {
        return Ok(None);
    };
    let Ok(mut idx) = serde_json::from_str::<serde_json::Value>(&text) else {
        return Ok(None);
    };
    let by: HashMap<&str, &HdogEntry> = first_manifest
        .iter()
        .map(|e| (e.name.as_str(), e))
        .collect();
    let mut changed = false;
    if let Some(bundles) = idx.get_mut("bundles").and_then(|v| v.as_array_mut()) {
        for b in bundles {
            let Some(name) = b.get("name").and_then(|v| v.as_str()).map(str::to_string) else {
                continue;
            };
            if let Some(e) = by.get(name.as_str()) {
                let cur_off = b.get("offset").and_then(|v| v.as_u64());
                let cur_sz = b.get("size").and_then(|v| v.as_u64());
                if (cur_off, cur_sz) != (Some(e.off as u64), Some(e.size as u64)) {
                    b["offset"] = serde_json::json!(e.off);
                    b["size"] = serde_json::json!(e.size);
                    changed = true;
                }
            }
        }
    }
    if only_if_changed && !changed {
        return Ok(None);
    }
    write_json_atomic(&p, &idx)?;
    let size = fs::metadata(&p)?.len();
    let sha = sha256_file(&p)?;
    Ok(Some((size, sha)))
}

fn record_lists(content: &Path, name: &str) -> bool {
    let Ok(text) = fs::read_to_string(content.join(RECORD)) else {
        return false;
    };
    let Ok(man) = serde_json::from_str::<serde_json::Value>(&text) else {
        return false;
    };
    man.get("stages")
        .and_then(|v| v.as_object())
        .map_or(false, |stages| {
            stages.values().any(|st| {
                st.get("outputs")
                    .and_then(|o| o.as_object())
                    .map_or(false, |outs| outs.contains_key(name))
            })
        })
}

fn recorded_sha(content: &Path, name: &str) -> Option<String> {
    let text = fs::read_to_string(content.join(RECORD)).ok()?;
    let man = serde_json::from_str::<serde_json::Value>(&text).ok()?;
    let size = fs::metadata(content.join(name)).ok()?.len();
    for st in man.get("stages")?.as_object()?.values() {
        if let Some(meta) = st.get("outputs").and_then(|o| o.get(name)) {
            if meta.get("size").and_then(|v| v.as_u64()) == Some(size) {
                return meta.get("sha256").and_then(|v| v.as_str()).map(str::to_string);
            }
        }
    }
    None
}

fn update_record(content: &Path, name: &str, size: u64, sha: &str) {
    let p = content.join(RECORD);
    let Ok(text) = fs::read_to_string(&p) else {
        return;
    };
    let Ok(mut man) = serde_json::from_str::<serde_json::Value>(&text) else {
        return;
    };
    let mut changed = false;
    if let Some(stages) = man.get_mut("stages").and_then(|v| v.as_object_mut()) {
        for st in stages.values_mut() {
            if let Some(outs) = st.get_mut("outputs").and_then(|o| o.as_object_mut()) {
                if outs.contains_key(name) {
                    outs.insert(
                        name.to_string(),
                        serde_json::json!({ "size": size, "sha256": sha }),
                    );
                    changed = true;
                }
            }
        }
    }
    if changed {
        let _ = write_json_atomic(&p, &man);
    }
}

pub fn read_stamp(content: &Path) -> Option<MipStamp> {
    let text = fs::read_to_string(content.join(STAMP)).ok()?;
    serde_json::from_str(&text).ok()
}

pub fn up_to_date(content: &Path, verify: bool) -> bool {
    let Some(st) = read_stamp(content) else {
        return false;
    };
    if st.version != VERSION || st.rule != RULE || st.partial {
        return false;
    }
    let mut files = module_files(content);
    if files.is_empty() {
        return false;
    }
    files.sort();
    let mut stamped: Vec<String> = st.files.keys().cloned().collect();
    stamped.sort();
    if files != stamped {
        return false;
    }
    for n in &files {
        let p = content.join(n);
        let Ok(meta) = fs::metadata(&p) else {
            return false;
        };
        let Some(rec) = st.files.get(n) else {
            return false;
        };
        if meta.len() != rec.size {
            return false;
        }
        if verify {
            let Ok(sha) = sha256_file(&p) else {
                return false;
            };
            if sha != rec.sha256 {
                return false;
            }
        }
    }
    true
}

/// What the game itself checks (`RecompGraphics.ReadBuilt`).
pub fn game_built(game_content: &Path) -> bool {
    let Some(st) = read_stamp(game_content) else {
        return false;
    };
    if st.version != VERSION || st.group != GROUP || st.entries.is_empty() {
        return false;
    }
    for e in &st.entries {
        let p = game_content.join(&e.name);
        let Ok(meta) = fs::metadata(&p) else {
            return false;
        };
        if !meta.is_file() || meta.len() != e.size {
            return false;
        }
    }
    true
}

pub fn need_bytes(content: &Path) -> u64 {
    let files = if content.is_dir() {
        module_files(content)
    } else {
        Vec::new()
    };
    if !files.is_empty() && up_to_date(content, false) {
        return 0;
    }
    let max_size = files
        .iter()
        .filter_map(|n| fs::metadata(content.join(n)).ok().map(|m| m.len()))
        .max()
        .unwrap_or(LARGEST_FILE);
    max_size + MARGIN
}

pub fn record_ours(content: &Path) -> bool {
    if !up_to_date(content, false) {
        return false;
    }
    let want = read_stamp(content).and_then(|s| s.record);
    match want {
        None => true,
        Some(w) => sha256_file(&content.join(RECORD)).ok().as_deref() == Some(w.as_str()),
    }
}

/// Hard-link `src` to `dst` (copy fallback when the filesystem refuses hard links), atomically.
pub fn place(src: &Path, dst: &Path) -> Result<()> {
    let tmp = dst.with_file_name(format!(
        "{}.link",
        dst.file_name().unwrap_or_default().to_string_lossy()
    ));
    if tmp.exists() {
        let _ = fs::remove_file(&tmp);
    }
    if fs::hard_link(src, &tmp).is_err() {
        fs::copy(src, &tmp).with_context(|| {
            format!("copy {} -> {}", src.display(), tmp.display())
        })?;
    }
    fs::rename(&tmp, dst)
        .with_context(|| format!("replace {}", dst.display()))?;
    Ok(())
}

/// Rewrite one `.hdog` container swapping entries named in `replace` with what `next_replacement`
/// yields in the file's entry order (`None` keeps original bytes verbatim).
pub fn rewrite_container<F>(
    path: &Path,
    replace: &HashSet<String>,
    mut next_replacement: F,
    mut step: impl FnMut(u64),
) -> Result<(Vec<HdogEntry>, u64, String)>
where
    F: FnMut(&str) -> Result<Option<Vec<u8>>>,
{
    let old = read_manifest(path)?;
    let tmp = path.with_file_name(format!(
        "{}.part",
        path.file_name().unwrap_or_default().to_string_lossy()
    ));
    let mut src = File::open(path).with_context(|| format!("open {}", path.display()))?;
    let mut out = File::create(&tmp).with_context(|| format!("create {}", tmp.display()))?;
    let mut h = Sha256::new();
    let mut pos: u64 = 0;
    let mut done: u64 = 0;
    let mut new_entries: Vec<HdogEntry> = Vec::with_capacity(old.len());
    let mut buf = vec![0u8; COPY_CHUNK];

    out.write_all(b"HDOG\0")?;
    h.update(b"HDOG\0");
    pos += 5;

    for e in &old {
        let off = pos;
        let size: u64;
        let replacement = if is_bundle_kind(&e.fourcc) && replace.contains(&e.name) {
            match next_replacement(&e.name) {
                Ok(r) => r,
                Err(err) => {
                    drop(out);
                    let _ = fs::remove_file(&tmp);
                    return Err(err);
                }
            }
        } else {
            None
        };
        if let Some(data) = replacement {
            if off + data.len() as u64 >= MAX_HDOG_SIZE {
                drop(out);
                let _ = fs::remove_file(&tmp);
                bail!(
                    "{}: past 4 GiB with {}",
                    path.file_name().unwrap_or_default().to_string_lossy(),
                    e.name
                );
            }
            out.write_all(&data)?;
            h.update(&data);
            size = data.len() as u64;
            pos += size;
        } else {
            src.seek(SeekFrom::Start(e.off as u64))?;
            let mut left = e.size as usize;
            while left > 0 {
                let take = left.min(buf.len());
                let n = src.read(&mut buf[..take])?;
                if n == 0 {
                    drop(out);
                    let _ = fs::remove_file(&tmp);
                    bail!(
                        "{}: {} is cut short",
                        path.file_name().unwrap_or_default().to_string_lossy(),
                        e.name
                    );
                }
                out.write_all(&buf[..n])?;
                h.update(&buf[..n]);
                left -= n;
            }
            size = e.size as u64;
            pos += size;
        }
        new_entries.push(HdogEntry {
            name: e.name.clone(),
            off: off as u32,
            size: size as u32,
            fourcc: e.fourcc,
        });
        done += e.size as u64;
        step(done);
    }

    let moff = pos as u32;
    for e in &new_entries {
        let mut hdr = [0u8; 8];
        hdr[0..4].copy_from_slice(&e.off.to_le_bytes());
        hdr[4..8].copy_from_slice(&e.size.to_le_bytes());
        out.write_all(&hdr)?;
        h.update(&hdr);
        pos += 8;
        let nb = e.name.as_bytes();
        let before = pos;
        let mut n = nb.len();
        let mut vlen = 0u64;
        loop {
            n >>= 7;
            vlen += 1;
            if n == 0 {
                break;
            }
        }
        write_str7(&mut out, &e.name, &mut h)?;
        pos = before + vlen + nb.len() as u64;
        out.write_all(&e.fourcc)?;
        h.update(&e.fourcc);
        pos += 4;
    }
    let mut footer = [0u8; 8];
    footer[0..4].copy_from_slice(&(new_entries.len() as u32).to_le_bytes());
    footer[4..8].copy_from_slice(&moff.to_le_bytes());
    out.write_all(&footer)?;
    h.update(&footer);
    pos += 8;
    out.flush()?;
    drop(out);

    let back = read_manifest(&tmp)?;
    let ok = back.len() == new_entries.len()
        && back
            .iter()
            .zip(new_entries.iter())
            .all(|(a, b)| a.name == b.name && a.off == b.off && a.size == b.size);
    if !ok {
        let _ = fs::remove_file(&tmp);
        bail!(
            "{}: the new manifest does not read back",
            path.file_name().unwrap_or_default().to_string_lossy()
        );
    }
    fs::rename(&tmp, path)?;
    Ok((new_entries, pos, hex::encode(h.finalize())))
}

struct PercentReporter<'a> {
    sink: Option<&'a ProgressSink>,
    last_pct: Mutex<i32>,
}

impl<'a> PercentReporter<'a> {
    fn new(sink: Option<&'a ProgressSink>) -> Self {
        Self {
            sink,
            last_pct: Mutex::new(-1),
        }
    }

    fn report(&self, text: &str, frac: Option<f32>) {
        if let Some(f) = frac {
            let pct = (f.clamp(0.0, 1.0) * 100.0) as i32;
            let mut last = self.last_pct.lock().unwrap();
            if pct != *last {
                *last = pct;
                let msg = format!("[mipgroups] {pct} %");
                emit_log(self.sink, msg);
            }
            if let Some(s) = self.sink {
                s(ProgressEvent::StageProgress {
                    stage: "textures".to_string(),
                    fraction: Some(f.clamp(0.0, 1.0)),
                    detail: text.to_string(),
                });
            }
        } else {
            emit_log(self.sink, text.to_string());
        }
    }
}

/// Tag world textures in `content` and write `recomp_mipgroups.json`.
pub fn tag(
    content: &Path,
    requested_jobs: Option<usize>,
    bundles_filter: Option<&HashSet<String>>,
    progress: Option<&ProgressSink>,
    cancel: Option<&CancelToken>,
    mut after_file: Option<&mut dyn FnMut(&str)>,
) -> Result<MipStamp> {
    let t0 = Instant::now();
    clean_parts(content);
    let files = module_files(content);
    if files.is_empty() {
        bail!("{}: no converted module files", content.display());
    }

    let mut entries: Vec<(std::path::PathBuf, String, u32, u32)> = Vec::new();
    for n in &files {
        let p = content.join(n);
        for e in read_manifest(&p)? {
            if is_bundle_kind(&e.fourcc) {
                entries.push((p.clone(), e.name, e.off, e.size));
            }
        }
    }

    let cores = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1);
    let jobs = requested_jobs
        .filter(|&j| j > 0)
        .unwrap_or_else(|| cores.clamp(1, 8));
    let pool = ThreadPoolBuilder::new()
        .num_threads(jobs)
        .thread_name(|i| format!("retubed-mipgroups-{i}"))
        .build()
        .context("create mipgroups thread pool")?;

    let rep = PercentReporter::new(progress);
    rep.report(
        &format!("[mipgroups] reading {} bundles in {} files", entries.len(), files.len()),
        Some(0.0),
    );

    // Pass 1: parallel scan of all bundles.
    let scanned_count = Mutex::new(0usize);
    let total_entries = entries.len().max(1);
    let scans: Vec<BundleScan> = pool.install(|| {
        entries
            .par_iter()
            .map(|(p, name, off, size)| {
                if cancel.map_or(false, CancelToken::is_cancelled) {
                    bail!("mipgroups cancelled");
                }
                let data = read_entry(p, *off, *size)?;
                let scan = scan_bundle_native(name, &data)?;
                let mut c = scanned_count.lock().unwrap();
                *c += 1;
                if *c % 100 == 0 {
                    let frac = 0.15 * (*c as f32) / (total_entries as f32);
                    rep.report(
                        &format!("[mipgroups] read {} of {} bundles", *c, entries.len()),
                        Some(frac),
                    );
                }
                Ok(scan)
            })
            .collect::<Result<Vec<_>>>()
    })?;

    let world = world_set(&scans);
    let already: usize = scans
        .iter()
        .flat_map(|s| s.tex.iter())
        .filter(|(_, info)| info.group == GROUP)
        .count();

    let mut where_map: HashMap<String, HashSet<(String, i64)>> = HashMap::new();
    for s in &scans {
        for (k, _) in &s.tex {
            if world.contains(k) {
                where_map
                    .entry(s.bundle.clone())
                    .or_default()
                    .insert(k.clone());
            }
        }
    }
    if let Some(filter) = bundles_filter {
        where_map.retain(|b, _| filter.contains(b));
    }

    rep.report(
        &format!(
            "[mipgroups] {} world textures; {} bundles to tag ({:.0} s)",
            world.len(),
            where_map.len(),
            t0.elapsed().as_secs_f64()
        ),
        Some(0.15),
    );

    // Pass 2: rewrite one container file at a time, tagging chunks in parallel.
    let mut tagged_now = 0usize;
    let mut written: BTreeMap<String, FileMeta> = BTreeMap::new();
    let total_bytes: u64 = files
        .iter()
        .filter_map(|n| fs::metadata(content.join(n)).ok().map(|m| m.len()))
        .sum::<u64>()
        .max(1);
    let mut base_bytes: u64 = 0;

    for n in &files {
        if cancel.map_or(false, CancelToken::is_cancelled) {
            bail!("mipgroups cancelled");
        }
        let p = content.join(n);
        let fsize = fs::metadata(&p)?.len();
        let man = read_manifest(&p)?;
        let todo: Vec<HdogEntry> = man
            .into_iter()
            .filter(|e| is_bundle_kind(&e.fourcc) && where_map.contains_key(&e.name))
            .collect();

        if !todo.is_empty() {
            let need = fsize + (64 << 20);
            if let Some(free) = free_disk_space(content) {
                if free < need {
                    bail!(
                        "{n}: {} MB of free space needed to rewrite it, {} MB free",
                        need >> 20,
                        free >> 20
                    );
                }
            }

            let replace_set: HashSet<String> = todo.iter().map(|e| e.name.clone()).collect();
            let chunk_size = (2 * jobs).max(1);
            let mut next_chunk = 0usize;
            let mut ready: std::collections::VecDeque<(String, Option<Vec<u8>>)> =
                std::collections::VecDeque::new();
            let mut file_tagged = 0usize;

            let (new_man, size, sha) = rewrite_container(
                &p,
                &replace_set,
                |expected_name| {
                    if ready.is_empty() {
                        if cancel.map_or(false, CancelToken::is_cancelled) {
                            bail!("mipgroups cancelled");
                        }
                        let end = (next_chunk + chunk_size).min(todo.len());
                        let slice = &todo[next_chunk..end];
                        next_chunk = end;
                        let results: Vec<(String, Option<Vec<u8>>, usize)> = pool.install(|| {
                            slice
                                .par_iter()
                                .map(|e| {
                                    let raw = read_entry(&p, e.off, e.size)?;
                                    let keys = &where_map[&e.name];
                                    let (out, k) = tag_bundle_native(&raw, keys, GROUP)?;
                                    Ok((e.name.clone(), out, k))
                                })
                                .collect::<Result<Vec<_>>>()
                        })?;
                        for (name, out, k) in results {
                            file_tagged += k;
                            ready.push_back((name, out));
                        }
                    }
                    let (name, data) = ready
                        .pop_front()
                        .context("internal error: missing replacement entry")?;
                    if name != expected_name {
                        bail!("{n}: {name} came where {expected_name} was expected");
                    }
                    Ok(data)
                },
                |done| {
                    let frac = 0.15 + 0.85 * ((base_bytes + done) as f32) / (total_bytes as f32);
                    rep.report(&format!("[mipgroups] {n}"), Some(frac));
                },
            )?;
            tagged_now += file_tagged;
            update_record(content, n, size, &sha);
            if n == "footlong.base.hdog" {
                if let Some((idx_sz, idx_sha)) = update_index(content, &new_man, false)? {
                    update_record(content, INDEX, idx_sz, &idx_sha);
                }
            }
            rep.report(
                &format!(
                    "[mipgroups] {n}: {} bundles rewritten ({:.0} s)",
                    todo.len(),
                    t0.elapsed().as_secs_f64()
                ),
                None,
            );
            written.insert(n.clone(), FileMeta { size, sha256: sha });
            if let Some(cb) = after_file.as_deref_mut() {
                cb(n);
            }
        } else {
            let mut sha = recorded_sha(content, n);
            if sha.is_none() && record_lists(content, n) {
                let s = sha256_file(&p)?;
                update_record(content, n, fsize, &s);
                sha = Some(s);
            }
            if n == "footlong.base.hdog" {
                let mut r = update_index(content, &read_manifest(&p)?, true)?;
                let ip = content.join(INDEX);
                if r.is_none() && ip.is_file() && record_lists(content, INDEX) {
                    let now_sz = fs::metadata(&ip)?.len();
                    let now_sha = sha256_file(&ip)?;
                    if recorded_sha(content, INDEX).as_deref() != Some(now_sha.as_str()) {
                        r = Some((now_sz, now_sha));
                    }
                }
                if let Some((idx_sz, idx_sha)) = r {
                    update_record(content, INDEX, idx_sz, &idx_sha);
                }
            }
            let final_sha = match sha {
                Some(s) => s,
                None => sha256_file(&p)?,
            };
            written.insert(
                n.clone(),
                FileMeta {
                    size: fsize,
                    sha256: final_sha,
                },
            );
        }
        base_bytes += fsize;
    }

    let entries_list: Vec<StampEntry> = written
        .iter()
        .map(|(n, m)| StampEntry {
            name: n.clone(),
            size: m.size,
            sha256: m.sha256.clone(),
        })
        .collect();
    let rp = content.join(RECORD);
    let record_sha = if rp.is_file() {
        Some(sha256_file(&rp)?)
    } else {
        None
    };
    let stamp = MipStamp {
        version: VERSION,
        tool: tool_hash(),
        rule: RULE,
        group: GROUP.to_string(),
        partial: bundles_filter.is_some(),
        world: world.len(),
        tagged: tagged_now + already,
        files: written,
        entries: entries_list,
        record: record_sha,
        seconds: (t0.elapsed().as_secs_f64() * 10.0).round() / 10.0,
        bundles: bundles_filter.map(|f| {
            let mut v: Vec<String> = f.iter().cloned().collect();
            v.sort();
            v
        }),
    };
    write_json_atomic(&content.join(STAMP), &stamp)?;
    rep.report(
        &format!(
            "[mipgroups] done in {:.0} s: {tagged_now} textures tagged now, {} in the group",
            t0.elapsed().as_secs_f64(),
            tagged_now + already
        ),
        Some(1.0),
    );
    Ok(stamp)
}

/// The build's textures stage: tag `work_content` (only if not already up to date) and link
/// files into `game_content` if present. The game folder's stamp is removed first and placed last.
pub fn build_for_install(
    work_content: &Path,
    game_content: Option<&Path>,
    jobs: Option<usize>,
    progress: Option<&ProgressSink>,
    cancel: Option<&CancelToken>,
) -> Result<(MipStamp, bool)> {
    let linking = game_content.filter(|p| p.is_dir());
    if let Some(gc) = linking {
        let gs = gc.join(STAMP);
        if gs.exists() {
            let _ = fs::remove_file(&gs);
        }
        clean_parts(gc);
    }

    let link_one = |name: &str| -> Result<()> {
        if let Some(gc) = linking {
            let src = work_content.join(name);
            if src.is_file() {
                place(&src, &gc.join(name))?;
            }
        }
        Ok(())
    };

    let (stamp, was_up_to_date) = if up_to_date(work_content, false) {
        let st = read_stamp(work_content).context("read existing mipgroups stamp")?;
        let rep = PercentReporter::new(progress);
        rep.report("[mipgroups] already up to date", Some(1.0));
        (st, true)
    } else {
        let ws = work_content.join(STAMP);
        if ws.exists() {
            let _ = fs::remove_file(&ws);
        }
        let mut after_err: Option<anyhow::Error> = None;
        let mut after_cb = |n: &str| {
            if let Some(gc) = linking {
                if let Err(e) = place(&work_content.join(n), &gc.join(n)) {
                    after_err = Some(e);
                    return;
                }
                if n == "footlong.base.hdog" && work_content.join(INDEX).is_file() {
                    if let Err(e) = place(&work_content.join(INDEX), &gc.join(INDEX)) {
                        after_err = Some(e);
                    }
                }
            }
        };
        let st = tag(work_content, jobs, None, progress, cancel, Some(&mut after_cb))?;
        if let Some(e) = after_err {
            return Err(e);
        }
        (st, false)
    };

    for n in module_files(work_content) {
        link_one(&n)?;
    }
    link_one(RECORD)?;
    link_one(INDEX)?;
    link_one(STAMP)?;
    Ok((stamp, was_up_to_date))
}
