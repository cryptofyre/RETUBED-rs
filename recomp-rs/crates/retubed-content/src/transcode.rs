use anyhow::{bail, Context, Result};
use ctt_astcenc::bindings::{astcenc_image, astcenc_type_ASTCENC_TYPE_F16};
use ctt_astcenc::{config_init, Context as AstcContext, Flags, Preset, Profile, Swizzle};
use ctt_intel_texture_compressor::{bc7, RgbaSurface};
use retubed_formats::tiles_clamp;
use retubed_formats::typetree::{TValue, TypeTreeSFile};
use retubed_formats::unityfs::{read_bundle_full, write_bundle, BundleNode, DEFAULT_BUNDLE_CHUNK};
use std::borrow::Cow;
use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap};
use std::ffi::c_void;

pub const TARGET_PLATFORM_STANDALONE_WIN64: i32 = 19;
pub const FMT_RGBA_HALF: i32 = 17;
pub const FMT_BC7: i32 = 25;

const CLASS_TEXTURE2D: i32 = 28;
const CLASS_SHADER: i32 = 48;
const CLASS_CUBEMAP: i32 = 89;

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct TranscodeStats {
    pub bundles: usize,
    pub bc7: usize,
    pub hdr_texture2d: usize,
    pub hdr_cubemap: usize,
    pub ldr_astc_cubemap_left: usize,
    pub tile_clamp_searched: usize,
    pub tile_clamp_programs: usize,
    pub tile_clamp_reads: usize,
    pub tile_clamp_not_searched: usize,
    pub tile_clamp_not_searched_shaders: usize,
}

impl TranscodeStats {
    pub fn merge(&mut self, other: &TranscodeStats) {
        self.bundles += other.bundles;
        self.bc7 += other.bc7;
        self.hdr_texture2d += other.hdr_texture2d;
        self.hdr_cubemap += other.hdr_cubemap;
        self.ldr_astc_cubemap_left += other.ldr_astc_cubemap_left;
        self.tile_clamp_searched += other.tile_clamp_searched;
        self.tile_clamp_programs += other.tile_clamp_programs;
        self.tile_clamp_reads += other.tile_clamp_reads;
        self.tile_clamp_not_searched += other.tile_clamp_not_searched;
        self.tile_clamp_not_searched_shaders += other.tile_clamp_not_searched_shaders;
    }
}

pub fn ldr_astc_block_size(fmt: i32) -> Option<usize> {
    match fmt {
        48 | 54 => Some(4),
        49 | 55 => Some(5),
        50 | 56 => Some(6),
        51 | 57 => Some(8),
        52 | 58 => Some(10),
        53 | 59 => Some(12),
        _ => None,
    }
}

pub fn hdr_astc_block_size(fmt: i32) -> Option<usize> {
    match fmt {
        66 => Some(4),
        67 => Some(5),
        68 => Some(6),
        69 => Some(8),
        70 => Some(10),
        71 => Some(12),
        _ => None,
    }
}

thread_local! {
    static HDR_CTX_CACHE: RefCell<HashMap<u32, AstcContext>> = RefCell::new(HashMap::new());
}

fn with_hdr_ctx<T>(blk: usize, f: impl FnOnce(&mut AstcContext) -> Result<T>) -> Result<T> {
    let key = blk as u32;
    HDR_CTX_CACHE.with(|cell| {
        let mut map = cell.borrow_mut();
        if !map.contains_key(&key) {
            let cfg = config_init(
                Profile::Hdr,
                key,
                key,
                1,
                Preset::Exhaustive,
                Flags::empty(),
            )
            .map_err(|e| anyhow::anyhow!("astcenc config_init({key}x{key}) failed: {e}"))?;
            let ctx = AstcContext::new(&cfg)
                .map_err(|e| anyhow::anyhow!("astcenc Context::new({key}x{key}) failed: {e}"))?;
            map.insert(key, ctx);
        }
        let ctx = map.get_mut(&key).unwrap();
        f(ctx)
    })
}

/// Pad RGBA8 rows (bottom-up storage order) to a multiple of 4 by repeating the last column
/// and last row. Preserves RGB values verbatim even when alpha is 0 (no premultiplication).
pub fn pad4_rgba(rgba: &[u8], w: usize, h: usize) -> (Vec<u8>, usize, usize) {
    let pw = w.div_ceil(4) * 4;
    let ph = h.div_ceil(4) * 4;
    if (pw, ph) == (w, h) || w == 0 || h == 0 {
        return (rgba.to_vec(), pw, ph);
    }
    let row_bytes = w * 4;
    let prow_bytes = pw * 4;
    let mut out = Vec::with_capacity(prow_bytes * ph);
    for y in 0..h {
        let row = &rgba[y * row_bytes..(y + 1) * row_bytes];
        out.extend_from_slice(row);
        let last_px = &row[row_bytes - 4..row_bytes];
        for _ in w..pw {
            out.extend_from_slice(last_px);
        }
    }
    let last_row_start = (h - 1) * prow_bytes;
    for _ in h..ph {
        out.extend_from_within(last_row_start..last_row_start + prow_bytes);
    }
    (out, pw, ph)
}

fn hdr_to_half(
    name: &str,
    raw: &[u8],
    width: usize,
    height: usize,
    images: usize,
    mips: usize,
    blk: usize,
) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    let mut p = 0usize;
    with_hdr_ctx(blk, |ctx| {
        for _ in 0..images {
            let mut w = width;
            let mut h = height;
            for _ in 0..mips {
                let n = w.div_ceil(blk) * h.div_ceil(blk) * 16;
                let block = raw.get(p..p + n).with_context(|| {
                    format!(
                        "{name}: HDR ASTC truncated at offset {p} (need {n}, have {})",
                        raw.len()
                    )
                })?;
                let mut buf = vec![0u8; w * h * 8];
                let mut slice_ptr = buf.as_mut_ptr().cast::<c_void>();
                let mut img = astcenc_image {
                    dim_x: w as u32,
                    dim_y: h as u32,
                    dim_z: 1,
                    data_type: astcenc_type_ASTCENC_TYPE_F16,
                    data: &mut slice_ptr,
                };
                ctx.decompress(block, &mut img, Swizzle::IDENTITY)
                    .map_err(|e| anyhow::anyhow!("{name}: HDR ASTC decompress failed: {e}"))?;
                ctx.decompress_reset()
                    .map_err(|e| anyhow::anyhow!("{name}: HDR ASTC reset failed: {e}"))?;
                out.extend_from_slice(&buf);
                p += n;
                w = (w / 2).max(1);
                h = (h / 2).max(1);
            }
        }
        Ok(())
    })?;
    if p != raw.len() {
        bail!(
            "{name}: consumed {p} of {} bytes (layout assumption broken)",
            raw.len()
        );
    }
    Ok(out)
}

fn ldr_to_bc7(
    name: &str,
    raw: &[u8],
    width: usize,
    height: usize,
    mips: usize,
    blk: usize,
) -> Result<(Vec<u8>, usize)> {
    let settings = bc7::alpha_fast_settings();
    let mut out = Vec::new();
    let mut p = 0usize;
    let mut w = width;
    let mut h = height;
    for _ in 0..mips {
        let n = w.div_ceil(blk) * h.div_ceil(blk) * 16;
        let block = raw.get(p..p + n).with_context(|| {
            format!(
                "{name}: LDR ASTC truncated at offset {p} (need {n}, have {})",
                raw.len()
            )
        })?;
        let mut u32_buf = vec![0u32; w * h];
        texture2ddecoder::decode_astc(block, w, h, blk, blk, &mut u32_buf)
            .map_err(|e| anyhow::anyhow!("{name}: ASTC decode failed: {e}"))?;
        // texture2ddecoder outputs u32::from_le_bytes([B, G, R, A]); swizzle to [R, G, B, A].
        let mut rgba = Vec::with_capacity(w * h * 4);
        for px in u32_buf {
            let [b, g, r, a] = px.to_le_bytes();
            rgba.extend_from_slice(&[r, g, b, a]);
        }
        let (padded, pw, ph) = pad4_rgba(&rgba, w, h);
        let surface = RgbaSurface::new(&padded, pw as u32, ph as u32, (pw * 4) as u32);
        let bc7_bytes = bc7::compress_blocks(&settings, &surface);
        out.extend_from_slice(&bc7_bytes);
        p += n;
        w = (w / 2).max(1);
        h = (h / 2).max(1);
    }
    if p != raw.len() {
        bail!(
            "{name}: consumed {p} of {} bytes (layout assumption broken)",
            raw.len()
        );
    }
    Ok((out, mips))
}

fn basename(p: &str) -> &str {
    p.rsplit(['/', '\\']).next().unwrap_or(p)
}

fn resolve_image_data<'a>(
    tv: &'a TValue,
    nodes: &'a [BundleNode],
    ress_map: &HashMap<String, usize>,
    tex_name: &str,
) -> Result<Cow<'a, [u8]>> {
    if let Some(bytes) = tv.field("image data").and_then(TValue::as_bytes) {
        if !bytes.is_empty() {
            return Ok(Cow::Borrowed(bytes));
        }
    }
    if let Some(stream) = tv.field("m_StreamData") {
        let size = stream
            .field("size")
            .and_then(TValue::as_u32)
            .unwrap_or(0) as usize;
        let path = stream
            .field("path")
            .and_then(TValue::as_str)
            .unwrap_or("");
        let offset = stream
            .field("offset")
            .and_then(TValue::as_i64)
            .unwrap_or(0) as usize;
        if size > 0 && !path.is_empty() {
            let base = basename(path);
            let idx = ress_map
                .get(base)
                .or_else(|| ress_map.get(&base.to_ascii_lowercase()))
                .with_context(|| {
                    format!("{tex_name}: missing stream resource {base:?} (from {path:?})")
                })?;
            let src = &nodes[*idx].data;
            let end = offset
                .checked_add(size)
                .with_context(|| format!("{tex_name}: stream offset overflow"))?;
            let slice = src.get(offset..end).with_context(|| {
                format!(
                    "{tex_name}: stream range {offset}..{end} out of bounds for {base:?} ({} bytes)",
                    src.len()
                )
            })?;
            return Ok(Cow::Borrowed(slice));
        }
    }
    Ok(Cow::Borrowed(&[]))
}

fn clear_stream_data(tv: &mut TValue) {
    if let Some(stream) = tv.field_mut("m_StreamData") {
        if let Some(off) = stream.field_mut("offset") {
            *off = match off {
                TValue::U64(_) => TValue::U64(0),
                TValue::I64(_) => TValue::I64(0),
                TValue::I32(_) => TValue::I32(0),
                _ => TValue::U32(0),
            };
        }
        if let Some(sz) = stream.field_mut("size") {
            *sz = match sz {
                TValue::I32(_) => TValue::I32(0),
                TValue::U64(_) => TValue::U64(0),
                _ => TValue::U32(0),
            };
        }
        stream.set_field("path", TValue::Str(String::new()));
    }
}

fn set_int_field_preserving(tv: &mut TValue, name: &str, val: usize) {
    if let Some(slot) = tv.field_mut(name) {
        *slot = match slot {
            TValue::U32(_) => TValue::U32(val as u32),
            TValue::I64(_) => TValue::I64(val as i64),
            TValue::U64(_) => TValue::U64(val as u64),
            _ => TValue::I32(val as i32),
        };
    }
}

fn read_u32_matrix(val: Option<&TValue>) -> (Vec<Vec<u32>>, bool) {
    let Some(outer) = val.and_then(TValue::as_array) else {
        return (Vec::new(), true);
    };
    let mut is_u32 = true;
    let mut out = Vec::with_capacity(outer.len());
    for row_v in outer {
        if let Some(inner) = row_v.as_array() {
            let mut row = Vec::with_capacity(inner.len());
            for elem in inner {
                if matches!(elem, TValue::I32(_)) {
                    is_u32 = false;
                }
                row.push(elem.as_u32().unwrap_or(0));
            }
            out.push(row);
        } else {
            if matches!(row_v, TValue::I32(_)) {
                is_u32 = false;
            }
            out.push(vec![row_v.as_u32().unwrap_or(0)]);
        }
    }
    (out, is_u32)
}

fn write_u32_matrix(val: &mut TValue, data: &[Vec<u32>], is_u32: bool) {
    let rows = data
        .iter()
        .map(|row| {
            TValue::Array(
                row.iter()
                    .map(|&x| {
                        if is_u32 {
                            TValue::U32(x)
                        } else {
                            TValue::I32(x as i32)
                        }
                    })
                    .collect(),
            )
        })
        .collect();
    *val = TValue::Array(rows);
}

fn collect_vertex_blobs(tree: &TValue) -> BTreeSet<usize> {
    let mut found = BTreeSet::new();
    let Some(subshaders) = tree
        .field("m_ParsedForm")
        .and_then(|pf| pf.field("m_SubShaders"))
        .and_then(TValue::as_array)
    else {
        return found;
    };
    for ss in subshaders {
        let Some(passes) = ss.field("m_Passes").and_then(TValue::as_array) else {
            continue;
        };
        for p in passes {
            let Some(groups) = p
                .field("progVertex")
                .and_then(|pv| pv.field("m_PlayerSubPrograms"))
                .and_then(TValue::as_array)
            else {
                continue;
            };
            for group in groups {
                if let Some(sps) = group.as_array() {
                    for sp in sps {
                        if let Some(idx) = sp.field("m_BlobIndex").and_then(TValue::as_u32) {
                            found.insert(idx as usize);
                        }
                    }
                } else if let Some(idx) = group.field("m_BlobIndex").and_then(TValue::as_u32) {
                    found.insert(idx as usize);
                }
            }
        }
    }
    found
}

fn clamp_shader_object(sf: &mut TypeTreeSFile, pid: i64, stats: &mut TranscodeStats) -> Result<()> {
    let mut tree = sf.read_tree(pid, true)?;
    let vertex_blobs = collect_vertex_blobs(&tree);
    if vertex_blobs.is_empty() {
        return Ok(());
    }
    let name = tree
        .field("m_ParsedForm")
        .and_then(|pf| pf.field("m_Name"))
        .and_then(TValue::as_str)
        .unwrap_or("?")
        .to_string();

    let (mut offs, offs_u32) = read_u32_matrix(tree.field("offsets"));
    let (mut clens, clens_u32) = read_u32_matrix(tree.field("compressedLengths"));
    let (mut dlens, dlens_u32) = read_u32_matrix(tree.field("decompressedLengths"));
    let blob = tree
        .field("compressedBlob")
        .and_then(TValue::as_bytes)
        .unwrap_or(&[])
        .to_vec();

    let (new_blob_opt, st) = tiles_clamp::patch_shader_segments(
        &blob,
        &mut offs,
        &mut clens,
        &mut dlens,
        &vertex_blobs,
    )
    .map_err(|e| anyhow::anyhow!("repair #577: shader {name:?} (path id {pid}): {e}"))?;

    stats.tile_clamp_searched += st.searched;
    stats.tile_clamp_programs += st.programs;
    stats.tile_clamp_reads += st.reads;
    stats.tile_clamp_not_searched += st.not_searched;
    if st.not_searched > 0 {
        stats.tile_clamp_not_searched_shaders += 1;
    }

    if let Some(new_blob) = new_blob_opt {
        if let Some(v) = tree.field_mut("offsets") {
            write_u32_matrix(v, &offs, offs_u32);
        }
        if let Some(v) = tree.field_mut("compressedLengths") {
            write_u32_matrix(v, &clens, clens_u32);
        }
        if let Some(v) = tree.field_mut("decompressedLengths") {
            write_u32_matrix(v, &dlens, dlens_u32);
        }
        tree.set_field("compressedBlob", TValue::Bytes(new_blob));
        sf.write_tree(pid, &tree)?;
    }
    Ok(())
}

fn is_serialized_node(node: &BundleNode) -> bool {
    if node.path.ends_with(".resS") || node.path.ends_with(".resource") {
        return false;
    }
    if node.flags & 4 != 0 {
        return true;
    }
    if node.data.len() < 48 {
        return false;
    }
    let ver = u32::from_be_bytes([node.data[8], node.data[9], node.data[10], node.data[11]]);
    ver == 22
}

/// Patch one UnityFS bundle from the Quest build for a Windows player:
/// - Shaders: clamp Forward+ light tile reads in Vulkan vertex programs
/// - LDR ASTC Texture2D -> BC7 (every mip transcoded individually, edge-padded without premultiply)
/// - HDR ASTC Texture2D / Cubemap -> RGBAHalf (every face and mip decoded via astcenc HDR)
/// - Retarget every SerializedFile to StandaloneWindows64 (19)
/// - Repack UnityFS with 128 KiB LZ4 blocks
pub fn patch_bundle(data: &[u8], stats: &mut TranscodeStats) -> Result<Vec<u8>> {
    let mut bundle = read_bundle_full(data)?;
    let mut ress_map: HashMap<String, usize> = HashMap::new();
    for (i, node) in bundle.nodes.iter().enumerate() {
        let base = basename(&node.path).to_string();
        let lower = base.to_ascii_lowercase();
        ress_map.insert(base, i);
        ress_map.insert(lower, i);
    }

    let node_count = bundle.nodes.len();
    for ni in 0..node_count {
        if !is_serialized_node(&bundle.nodes[ni]) {
            continue;
        }
        let sf_bytes = bundle.nodes[ni].data.clone();
        let mut sf = TypeTreeSFile::parse(sf_bytes)
            .with_context(|| format!("parse SerializedFile {:?}", bundle.nodes[ni].path))?;
        let order = sf.order.clone();

        for pid in order {
            let Some(cid) = sf.class_id(pid) else {
                continue;
            };
            if cid == CLASS_SHADER {
                clamp_shader_object(&mut sf, pid, stats)?;
                continue;
            }
            if cid != CLASS_TEXTURE2D && cid != CLASS_CUBEMAP {
                continue;
            }
            let mut tv = sf.read_tree(pid, true)?;
            let fmt = tv
                .field("m_TextureFormat")
                .and_then(TValue::as_i32)
                .unwrap_or(-1);
            let name = tv
                .field("m_Name")
                .and_then(TValue::as_str)
                .unwrap_or("?")
                .to_string();
            let width = tv
                .field("m_Width")
                .and_then(TValue::as_i32)
                .unwrap_or(0) as usize;
            let height = tv
                .field("m_Height")
                .and_then(TValue::as_i32)
                .unwrap_or(0) as usize;
            let mips = tv
                .field("m_MipCount")
                .and_then(TValue::as_i32)
                .unwrap_or(1)
                .max(1) as usize;
            let images = tv
                .field("m_ImageCount")
                .and_then(TValue::as_i32)
                .unwrap_or(1)
                .max(1) as usize;

            if cid == CLASS_TEXTURE2D {
                if let Some(blk) = ldr_astc_block_size(fmt) {
                    let raw = resolve_image_data(&tv, &bundle.nodes, &ress_map, &name)?;
                    let (bc7_bytes, mip_count) =
                        ldr_to_bc7(&name, &raw, width, height, mips, blk)?;
                    let bc7_len = bc7_bytes.len();
                    tv.set_field("image data", TValue::Bytes(bc7_bytes));
                    set_int_field_preserving(&mut tv, "m_CompleteImageSize", bc7_len);
                    tv.set_field("m_TextureFormat", TValue::I32(FMT_BC7));
                    set_int_field_preserving(&mut tv, "m_MipCount", mip_count);
                    if tv.field("m_MipMap").is_some() {
                        tv.set_field("m_MipMap", TValue::Bool(mip_count > 1));
                    }
                    clear_stream_data(&mut tv);
                    sf.write_tree(pid, &tv)?;
                    stats.bc7 += 1;
                    continue;
                }
            }

            if let Some(blk) = hdr_astc_block_size(fmt) {
                let raw = resolve_image_data(&tv, &bundle.nodes, &ress_map, &name)?;
                let half_bytes = hdr_to_half(&name, &raw, width, height, images, mips, blk)?;
                let per_image = half_bytes.len() / images;
                tv.set_field("image data", TValue::Bytes(half_bytes));
                set_int_field_preserving(&mut tv, "m_CompleteImageSize", per_image);
                tv.set_field("m_TextureFormat", TValue::I32(FMT_RGBA_HALF));
                clear_stream_data(&mut tv);
                sf.write_tree(pid, &tv)?;
                if cid == CLASS_TEXTURE2D {
                    stats.hdr_texture2d += 1;
                } else {
                    stats.hdr_cubemap += 1;
                }
                continue;
            }

            if ldr_astc_block_size(fmt).is_some() {
                stats.ldr_astc_cubemap_left += 1;
            }
        }

        sf.set_target_platform(TARGET_PLATFORM_STANDALONE_WIN64);
        bundle.nodes[ni].data = sf.write()?;
    }

    write_bundle(&bundle, DEFAULT_BUNDLE_CHUNK)
}
