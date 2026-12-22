use ctt_astcenc::bindings::{
    astcenc_image, astcenc_type_ASTCENC_TYPE_F16, astcenc_type_ASTCENC_TYPE_U8,
};
use ctt_astcenc::{config_init, Context as AstcContext, Flags, Preset, Profile, Swizzle};
use retubed_content::mipgroups;
use retubed_content::transcode::{
    pad4_rgba, patch_bundle, TranscodeStats, FMT_BC7, FMT_RGBA_HALF,
    TARGET_PLATFORM_STANDALONE_WIN64,
};
use retubed_content::run_textures_stage;
use retubed_formats::hdog::{read_manifest, HdogWriter};
use retubed_formats::typetree::{TValue, TypeTreeSFile};
use retubed_formats::unityfs::{read_bundle_full, write_bundle, BundleNode, UnityFsBundle, DEFAULT_BUNDLE_CHUNK};
use sha2::{Digest, Sha256};
use std::ffi::c_void;
use std::fs;
use tempfile::tempdir;

// ---------------------------------------------------------------------------
// Minimal SerializedFile v22 + TypeTree builder helpers
// ---------------------------------------------------------------------------

struct StrTab {
    buf: Vec<u8>,
}

impl StrTab {
    fn new() -> Self {
        Self { buf: Vec::new() }
    }

    fn push(&mut self, s: &str) -> u32 {
        let off = self.buf.len() as u32;
        self.buf.extend_from_slice(s.as_bytes());
        self.buf.push(0);
        off
    }
}

fn mk_node(lvl: u8, ts: u32, ns: u32, sz: i32, mf: i32) -> [u8; 32] {
    let mut n = [0u8; 32];
    n[0..2].copy_from_slice(&1u16.to_le_bytes());
    n[2] = lvl;
    n[4..8].copy_from_slice(&ts.to_le_bytes());
    n[8..12].copy_from_slice(&ns.to_le_bytes());
    n[12..16].copy_from_slice(&sz.to_le_bytes());
    n[20..24].copy_from_slice(&mf.to_le_bytes());
    n
}

fn wr_str(out: &mut Vec<u8>, s: &str) {
    let b = s.as_bytes();
    out.extend_from_slice(&(b.len() as i32).to_le_bytes());
    out.extend_from_slice(b);
    while out.len() % 4 != 0 {
        out.push(0);
    }
}

fn wr_bytes(out: &mut Vec<u8>, b: &[u8]) {
    out.extend_from_slice(&(b.len() as i32).to_le_bytes());
    out.extend_from_slice(b);
    while out.len() % 4 != 0 {
        out.push(0);
    }
}

struct TypeDef {
    class_id: i32,
    nodes: Vec<[u8; 32]>,
    strings: Vec<u8>,
}

struct ObjDef {
    path_id: i64,
    type_idx: i32,
    data: Vec<u8>,
}

fn build_serialized_file(
    platform: i32,
    types: &[TypeDef],
    objects: &[ObjDef],
    externals: &[&str],
) -> Vec<u8> {
    let mut meta = Vec::new();
    meta.extend_from_slice(b"6000.3.3f1\0");
    meta.extend_from_slice(&platform.to_le_bytes());
    meta.push(1); // has_type_trees
    meta.extend_from_slice(&(types.len() as i32).to_le_bytes());
    for t in types {
        meta.extend_from_slice(&t.class_id.to_le_bytes());
        meta.push(0); // stripped
        meta.extend_from_slice(&(-1i16).to_le_bytes());
        meta.extend_from_slice(&[0u8; 16]); // old_type_hash
        meta.extend_from_slice(&(t.nodes.len() as i32).to_le_bytes());
        meta.extend_from_slice(&(t.strings.len() as i32).to_le_bytes());
        for n in &t.nodes {
            meta.extend_from_slice(n);
        }
        meta.extend_from_slice(&t.strings);
        meta.extend_from_slice(&0i32.to_le_bytes()); // deps
    }

    let mut body = Vec::new();
    let mut entries = Vec::new();
    for o in objects {
        while body.len() % 8 != 0 {
            body.push(0);
        }
        let start = body.len() as i64;
        body.extend_from_slice(&o.data);
        entries.push((o.path_id, start, o.data.len() as u32, o.type_idx));
    }

    meta.extend_from_slice(&(entries.len() as i32).to_le_bytes());
    for (pid, start, size, tidx) in entries {
        while (48 + meta.len()) % 4 != 0 {
            meta.push(0);
        }
        meta.extend_from_slice(&pid.to_le_bytes());
        meta.extend_from_slice(&start.to_le_bytes());
        meta.extend_from_slice(&size.to_le_bytes());
        meta.extend_from_slice(&tidx.to_le_bytes());
    }

    meta.extend_from_slice(&0i32.to_le_bytes()); // scripts
    meta.extend_from_slice(&(externals.len() as i32).to_le_bytes());
    for ext in externals {
        meta.push(0); // temp_empty
        meta.extend_from_slice(&[0u8; 16]); // guid
        meta.extend_from_slice(&0i32.to_le_bytes()); // ext_type
        meta.extend_from_slice(ext.as_bytes());
        meta.push(0);
    }

    let data_off = (48 + meta.len() + 15) & !15;
    let total = data_off + body.len();
    let mut raw = Vec::with_capacity(total);
    raw.extend_from_slice(&[0u8; 8]);
    raw.extend_from_slice(&22u32.to_be_bytes());
    raw.extend_from_slice(&0u32.to_be_bytes());
    raw.push(0); // little-endian
    raw.extend_from_slice(&[0u8; 3]);
    raw.extend_from_slice(&(meta.len() as u32).to_be_bytes());
    raw.extend_from_slice(&(total as i64).to_be_bytes());
    raw.extend_from_slice(&(data_off as i64).to_be_bytes());
    raw.extend_from_slice(&0i64.to_be_bytes());
    raw.extend_from_slice(&meta);
    raw.resize(data_off, 0);
    raw.extend_from_slice(&body);
    raw
}

fn tex_type_def(class_id: i32, include_mipmap_bool: bool, include_image_count: bool) -> TypeDef {
    let mut st = StrTab::new();
    let s_width = st.push("m_Width");
    let s_height = st.push("m_Height");
    let s_complete = st.push("m_CompleteImageSize");
    let s_fmt = st.push("m_TextureFormat");
    let s_mips = st.push("m_MipCount");
    let s_mipmap = st.push("m_MipMap");
    let s_img_cnt = st.push("m_ImageCount");
    let s_ignore = st.push("m_IgnoreMipmapLimit");
    let s_group = st.push("m_MipmapLimitGroupName");
    let s_img = st.push("image data");
    let s_stream = st.push("m_StreamData");
    let s_stream_t = st.push("StreamingInfo");
    let s_off = st.push("offset");
    let s_path = st.push("path");

    const COMMON: u32 = 0x8000_0000;
    let mut nodes = vec![
        mk_node(0, COMMON | 874, COMMON | 55, -1, 0),
        mk_node(1, COMMON | 840, COMMON | 427, -1, 0x4000), // m_Name
        mk_node(1, COMMON | 222, s_width, 4, 0),
        mk_node(1, COMMON | 222, s_height, 4, 0),
        mk_node(1, COMMON | 934, s_complete, 4, 0),
        mk_node(1, COMMON | 222, s_fmt, 4, 0),
        mk_node(1, COMMON | 222, s_mips, 4, 0),
    ];
    if include_mipmap_bool {
        nodes.push(mk_node(1, COMMON | 76, s_mipmap, 1, 0x4000));
    }
    if include_image_count {
        nodes.push(mk_node(1, COMMON | 222, s_img_cnt, 4, 0));
    }
    nodes.push(mk_node(1, COMMON | 76, s_ignore, 1, 0x4000));
    nodes.push(mk_node(1, COMMON | 840, s_group, -1, 0x4000));
    nodes.push(mk_node(1, COMMON | 894, s_img, -1, 0x4000));
    nodes.push(mk_node(1, s_stream_t, s_stream, -1, 0));
    nodes.push(mk_node(2, COMMON | 947, s_off, 8, 0));
    nodes.push(mk_node(2, COMMON | 934, COMMON | 795, 4, 0));
    nodes.push(mk_node(2, COMMON | 840, s_path, -1, 0x4000));

    TypeDef {
        class_id,
        nodes,
        strings: st.buf,
    }
}

#[allow(clippy::too_many_arguments)]
fn encode_tex_obj(
    name: &str,
    w: i32,
    h: i32,
    complete: u32,
    fmt: i32,
    mips: i32,
    mipmap_bool: Option<bool>,
    image_count: Option<i32>,
    ignore_limit: bool,
    group: &str,
    img_data: &[u8],
    stream_off: u64,
    stream_size: u32,
    stream_path: &str,
) -> Vec<u8> {
    let mut out = Vec::new();
    wr_str(&mut out, name);
    out.extend_from_slice(&w.to_le_bytes());
    out.extend_from_slice(&h.to_le_bytes());
    out.extend_from_slice(&complete.to_le_bytes());
    out.extend_from_slice(&fmt.to_le_bytes());
    out.extend_from_slice(&mips.to_le_bytes());
    if let Some(b) = mipmap_bool {
        out.push(if b { 1 } else { 0 });
        while out.len() % 4 != 0 {
            out.push(0);
        }
    }
    if let Some(ic) = image_count {
        out.extend_from_slice(&ic.to_le_bytes());
    }
    out.push(if ignore_limit { 1 } else { 0 });
    while out.len() % 4 != 0 {
        out.push(0);
    }
    wr_str(&mut out, group);
    wr_bytes(&mut out, img_data);
    out.extend_from_slice(&stream_off.to_le_bytes());
    out.extend_from_slice(&stream_size.to_le_bytes());
    wr_str(&mut out, stream_path);
    out
}

fn mat_type_def() -> TypeDef {
    let mut st = StrTab::new();
    let s_sp = st.push("m_SavedProperties");
    let s_spt = st.push("UnityPropertySheet");
    let s_envs = st.push("m_TexEnvs");
    let s_env_t = st.push("UnityTexEnv");
    let s_tex = st.push("m_Texture");
    let s_fid = st.push("m_FileID");
    let s_pid = st.push("m_PathID");
    const COMMON: u32 = 0x8000_0000;
    let nodes = vec![
        mk_node(0, COMMON | 581, COMMON | 55, -1, 0),
        mk_node(1, s_spt, s_sp, -1, 0),
        mk_node(2, COMMON | 241, s_envs, -1, 0),
        mk_node(3, COMMON | 49, COMMON | 49, -1, 0),
        mk_node(4, COMMON | 222, COMMON | 795, 4, 0),
        mk_node(4, COMMON | 543, COMMON | 106, -1, 0),
        mk_node(5, COMMON | 840, COMMON | 155, -1, 0x4000),
        mk_node(5, s_env_t, COMMON | 778, -1, 0),
        mk_node(6, COMMON | 688, s_tex, -1, 0),
        mk_node(7, COMMON | 222, s_fid, 4, 0),
        mk_node(7, COMMON | 814, s_pid, 8, 0),
    ];
    TypeDef {
        class_id: 21,
        nodes,
        strings: st.buf,
    }
}

fn encode_mat_obj(refs: &[(&str, i32, i64)]) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(&(refs.len() as i32).to_le_bytes());
    for (slot, fid, pid) in refs {
        wr_str(&mut out, slot);
        out.extend_from_slice(&fid.to_le_bytes());
        out.extend_from_slice(&pid.to_le_bytes());
    }
    out
}

fn sprite_type_def() -> TypeDef {
    let mut st = StrTab::new();
    let s_rd = st.push("m_RD");
    let s_rdt = st.push("SpriteRenderData");
    let s_tex = st.push("texture");
    let s_alpha = st.push("alphaTexture");
    let s_fid = st.push("m_FileID");
    let s_pid = st.push("m_PathID");
    const COMMON: u32 = 0x8000_0000;
    let nodes = vec![
        mk_node(0, COMMON | 659, COMMON | 55, -1, 0),
        mk_node(1, s_rdt, s_rd, -1, 0),
        mk_node(2, COMMON | 702, s_tex, -1, 0),
        mk_node(3, COMMON | 222, s_fid, 4, 0),
        mk_node(3, COMMON | 814, s_pid, 8, 0),
        mk_node(2, COMMON | 702, s_alpha, -1, 0),
        mk_node(3, COMMON | 222, s_fid, 4, 0),
        mk_node(3, COMMON | 814, s_pid, 8, 0),
    ];
    TypeDef {
        class_id: 213,
        nodes,
        strings: st.buf,
    }
}

fn encode_sprite_obj(tex: (i32, i64), alpha: (i32, i64)) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(&tex.0.to_le_bytes());
    out.extend_from_slice(&tex.1.to_le_bytes());
    out.extend_from_slice(&alpha.0.to_le_bytes());
    out.extend_from_slice(&alpha.1.to_le_bytes());
    out
}

fn atlas_type_def() -> TypeDef {
    let mut st = StrTab::new();
    let s_atlas_t = st.push("SpriteAtlas");
    let s_map = st.push("m_RenderDataMap");
    let s_rdt = st.push("SpriteAtlasData");
    let s_tex = st.push("texture");
    let s_alpha = st.push("alphaTexture");
    let s_fid = st.push("m_FileID");
    let s_pid = st.push("m_PathID");
    const COMMON: u32 = 0x8000_0000;
    let nodes = vec![
        mk_node(0, s_atlas_t, COMMON | 55, -1, 0),
        mk_node(1, COMMON | 241, s_map, -1, 0),
        mk_node(2, COMMON | 49, COMMON | 49, -1, 0),
        mk_node(3, COMMON | 222, COMMON | 795, 4, 0),
        mk_node(3, COMMON | 543, COMMON | 106, -1, 0),
        mk_node(4, COMMON | 840, COMMON | 155, -1, 0x4000),
        mk_node(4, s_rdt, COMMON | 778, -1, 0),
        mk_node(5, COMMON | 702, s_tex, -1, 0),
        mk_node(6, COMMON | 222, s_fid, 4, 0),
        mk_node(6, COMMON | 814, s_pid, 8, 0),
        mk_node(5, COMMON | 702, s_alpha, -1, 0),
        mk_node(6, COMMON | 222, s_fid, 4, 0),
        mk_node(6, COMMON | 814, s_pid, 8, 0),
    ];
    TypeDef {
        class_id: 687_078_895,
        nodes,
        strings: st.buf,
    }
}

fn encode_atlas_obj(entries: &[(&str, (i32, i64), (i32, i64))]) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(&(entries.len() as i32).to_le_bytes());
    for (k, tex, alpha) in entries {
        wr_str(&mut out, k);
        out.extend_from_slice(&tex.0.to_le_bytes());
        out.extend_from_slice(&tex.1.to_le_bytes());
        out.extend_from_slice(&alpha.0.to_le_bytes());
        out.extend_from_slice(&alpha.1.to_le_bytes());
    }
    out
}

fn pack_bundle(nodes: Vec<BundleNode>) -> Vec<u8> {
    let b = UnityFsBundle {
        fmt: 8,
        ver: "5.x.x".into(),
        rev: "6000.3.3f1".into(),
        nodes,
    };
    write_bundle(&b, DEFAULT_BUNDLE_CHUNK).unwrap()
}

fn astc_compress_u8(rgba: &[u8], w: usize, h: usize, blk: u32) -> Vec<u8> {
    let cfg = config_init(Profile::Ldr, blk, blk, 1, Preset::Fast, Flags::empty()).unwrap();
    let mut ctx = AstcContext::new(&cfg).unwrap();
    let mut src = rgba.to_vec();
    let mut slice_ptr = src.as_mut_ptr().cast::<c_void>();
    let mut img = astcenc_image {
        dim_x: w as u32,
        dim_y: h as u32,
        dim_z: 1,
        data_type: astcenc_type_ASTCENC_TYPE_U8,
        data: &mut slice_ptr,
    };
    let out_len = w.div_ceil(blk as usize) * h.div_ceil(blk as usize) * 16;
    let mut out = vec![0u8; out_len];
    ctx.compress(&mut img, Swizzle::IDENTITY, &mut out).unwrap();
    out
}

fn astc_compress_f16(f16_bytes: &[u8], w: usize, h: usize, blk: u32) -> Vec<u8> {
    let cfg = config_init(Profile::Hdr, blk, blk, 1, Preset::Fast, Flags::empty()).unwrap();
    let mut ctx = AstcContext::new(&cfg).unwrap();
    let mut src = f16_bytes.to_vec();
    let mut slice_ptr = src.as_mut_ptr().cast::<c_void>();
    let mut img = astcenc_image {
        dim_x: w as u32,
        dim_y: h as u32,
        dim_z: 1,
        data_type: astcenc_type_ASTCENC_TYPE_F16,
        data: &mut slice_ptr,
    };
    let out_len = w.div_ceil(blk as usize) * h.div_ceil(blk as usize) * 16;
    let mut out = vec![0u8; out_len];
    ctx.compress(&mut img, Swizzle::IDENTITY, &mut out).unwrap();
    out
}

fn f32_to_f16_bits(val: f32) -> u16 {
    let bits = val.to_bits();
    let sign = ((bits >> 31) & 1) as u16;
    let exp = ((bits >> 23) & 0xFF) as i32;
    let mant = bits & 0x7F_FFFF;
    if exp == 0 {
        return sign << 15;
    }
    let new_exp = exp - 127 + 15;
    if new_exp >= 31 {
        return (sign << 15) | 0x7C00;
    }
    if new_exp <= 0 {
        return sign << 15;
    }
    (sign << 15) | ((new_exp as u16) << 10) | ((mant >> 13) as u16)
}

fn f16_bits_to_f32(h: u16) -> f32 {
    let sign = ((h >> 15) & 1) as u32;
    let exp = ((h >> 10) & 0x1F) as i32;
    let mant = (h & 0x3FF) as u32;
    if exp == 0 {
        return if mant == 0 {
            f32::from_bits(sign << 31)
        } else {
            (if sign != 0 { -1.0 } else { 1.0 }) * (mant as f32) * 2f32.powi(-24)
        };
    }
    if exp == 31 {
        return f32::from_bits((sign << 31) | 0x7F80_0000 | (mant << 13));
    }
    let f_exp = (exp - 15 + 127) as u32;
    f32::from_bits((sign << 31) | (f_exp << 23) | (mant << 13))
}

fn sha256_file(path: &std::path::Path) -> String {
    let bytes = fs::read(path).unwrap();
    let mut h = Sha256::new();
    h.update(&bytes);
    hex::encode(h.finalize())
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[test]
fn pad4_rgba_preserves_rgb_at_zero_alpha() {
    // 1x1 texel with A=0 and non-zero RGB (data texture semantics).
    let (p1, w1, h1) = pad4_rgba(&[11, 22, 33, 0], 1, 1);
    assert_eq!((w1, h1), (4, 4));
    assert_eq!(p1.len(), 4 * 4 * 4);
    for px in p1.chunks_exact(4) {
        assert_eq!(px, &[11, 22, 33, 0]);
    }

    // 2x2 texel padded to 4x4 repeating last column and last row.
    let src2 = [
        10, 20, 30, 0, 40, 50, 60, 0, // row 0
        70, 80, 90, 0, 100, 110, 120, 0, // row 1
    ];
    let (p2, w2, h2) = pad4_rgba(&src2, 2, 2);
    assert_eq!((w2, h2), (4, 4));
    // Row 0: [10,20,30,0], [40,50,60,0], [40,50,60,0], [40,50,60,0]
    assert_eq!(&p2[0..16], &[10, 20, 30, 0, 40, 50, 60, 0, 40, 50, 60, 0, 40, 50, 60, 0]);
    // Row 3 (replicated from row 1): [70,80,90,0], [100,110,120,0] x3
    let r3 = &p2[3 * 16..4 * 16];
    assert_eq!(r3, &[70, 80, 90, 0, 100, 110, 120, 0, 100, 110, 120, 0, 100, 110, 120, 0]);

    // 3x3 texel padded to 4x4.
    let mut src3 = Vec::with_capacity(3 * 3 * 4);
    for y in 0..3u8 {
        for x in 0..3u8 {
            src3.extend_from_slice(&[x * 50, y * 60, x + y, 0]);
        }
    }
    let (p3, w3, h3) = pad4_rgba(&src3, 3, 3);
    assert_eq!((w3, h3), (4, 4));
    // Rightmost column of row 0 matches (2, 0).
    assert_eq!(&p3[12..16], &[100, 0, 2, 0]);
    // Bottom-right corner (3, 3) matches (2, 2).
    assert_eq!(&p3[15 * 4..16 * 4], &[100, 120, 4, 0]);
}

#[test]
fn ldr_astc_to_bc7_mipchain_and_channel_order() {
    // 8x8 -> 4x4 -> 2x2 -> 1x1 mip chain, bright red with non-trivial G/B/A to catch any R/B swap.
    let dims = [(8usize, 8usize), (4, 4), (2, 2), (1, 1)];
    let mut astc_stream = Vec::new();
    for (w, h) in dims {
        let mut rgba = Vec::with_capacity(w * h * 4);
        for _ in 0..(w * h) {
            rgba.extend_from_slice(&[240, 30, 50, 180]);
        }
        astc_stream.extend_from_slice(&astc_compress_u8(&rgba, w, h, 4));
    }

    let td = tex_type_def(28, true, false);
    let obj_bytes = encode_tex_obj(
        "test_ldr",
        8,
        8,
        astc_stream.len() as u32,
        54, // ASTC_RGBA_4x4
        4,
        Some(true),
        None,
        false,
        "",
        &[],
        0,
        astc_stream.len() as u32,
        "archive:/CAB-ldr/CAB-ldr.resS",
    );
    let sf_bytes = build_serialized_file(13, &[td], &[ObjDef { path_id: 1, type_idx: 0, data: obj_bytes }], &[]);
    let bundle_bytes = pack_bundle(vec![
        BundleNode { path: "CAB-ldr".into(), flags: 4, data: sf_bytes },
        BundleNode { path: "CAB-ldr.resS".into(), flags: 0, data: astc_stream },
    ]);

    let mut stats = TranscodeStats::default();
    let patched = patch_bundle(&bundle_bytes, &mut stats).unwrap();
    assert_eq!(stats.bc7, 1);

    let unpacked = read_bundle_full(&patched).unwrap();
    let sf = TypeTreeSFile::parse(unpacked.nodes[0].data.clone()).unwrap();
    assert_eq!(sf.target_platform, TARGET_PLATFORM_STANDALONE_WIN64);
    let tv = sf.read_tree(1, true).unwrap();
    assert_eq!(tv.field("m_TextureFormat").and_then(TValue::as_i32), Some(FMT_BC7));
    assert_eq!(tv.field("m_MipCount").and_then(TValue::as_i32), Some(4));
    assert_eq!(tv.field("m_MipMap").and_then(TValue::as_bool), Some(true));
    let stream = tv.field("m_StreamData").unwrap();
    assert_eq!(stream.field("path").and_then(TValue::as_str), Some(""));
    assert_eq!(stream.field("size").and_then(TValue::as_u32), Some(0));
    assert_eq!(stream.field("offset").and_then(TValue::as_i64), Some(0));

    let bc7_data = tv.field("image data").and_then(TValue::as_bytes).unwrap();
    // Expected BC7 size: 8x8=4 blocks (64B) + 4x4=1 block (16B) + 2x2=1 block (16B) + 1x1=1 block (16B) = 112B.
    assert_eq!(bc7_data.len(), 112);
    assert_eq!(tv.field("m_CompleteImageSize").and_then(TValue::as_u32), Some(112));

    // Verify channel ordering by decoding mip 0 BC7 back with texture2ddecoder (outputs LE [B, G, R, A]).
    let mut decoded = vec![0u32; 8 * 8];
    texture2ddecoder::decode_bc7(&bc7_data[0..64], 8, 8, &mut decoded).unwrap();
    let [b, g, r, a] = decoded[0].to_le_bytes();
    assert!((r as i32 - 240).abs() <= 15, "expected R~240, got ({r},{g},{b},{a})");
    assert!((g as i32 - 30).abs() <= 15, "expected G~30, got ({r},{g},{b},{a})");
    assert!((b as i32 - 50).abs() <= 15, "expected B~50, got ({r},{g},{b},{a})");
    assert!((a as i32 - 180).abs() <= 15, "expected A~180, got ({r},{g},{b},{a})");
}

#[test]
fn hdr_astc_to_rgbahalf_cubemap_size_and_values() {
    // 2 images (e.g. cube subset) x 2 mips (4x4, 2x2) of ASTC_HDR_4x4.
    let images = 2usize;
    let dims = [(4usize, 4usize), (2usize, 2usize)];
    let mut astc_stream = Vec::new();
    for img_idx in 0..images {
        let r_val = if img_idx == 0 { 2.0f32 } else { 4.0f32 };
        for &(w, h) in &dims {
            let mut f16 = Vec::with_capacity(w * h * 8);
            for _ in 0..(w * h) {
                for v in [r_val, 0.5f32, 1.0f32, 1.0f32] {
                    f16.extend_from_slice(&f32_to_f16_bits(v).to_le_bytes());
                }
            }
            astc_stream.extend_from_slice(&astc_compress_f16(&f16, w, h, 4));
        }
    }

    let td = tex_type_def(89, false, true);
    let obj_bytes = encode_tex_obj(
        "test_hdr_cube",
        4,
        4,
        (astc_stream.len() / images) as u32,
        66, // ASTC_HDR_4x4
        2,
        None,
        Some(images as i32),
        false,
        "",
        &astc_stream,
        0,
        0,
        "",
    );
    let sf_bytes = build_serialized_file(13, &[td], &[ObjDef { path_id: 7, type_idx: 0, data: obj_bytes }], &[]);
    let bundle_bytes = pack_bundle(vec![BundleNode {
        path: "CAB-hdr".into(),
        flags: 4,
        data: sf_bytes,
    }]);

    let mut stats = TranscodeStats::default();
    let patched = patch_bundle(&bundle_bytes, &mut stats).unwrap();
    assert_eq!(stats.hdr_cubemap, 1);

    let unpacked = read_bundle_full(&patched).unwrap();
    let sf = TypeTreeSFile::parse(unpacked.nodes[0].data.clone()).unwrap();
    assert_eq!(sf.target_platform, TARGET_PLATFORM_STANDALONE_WIN64);
    let tv = sf.read_tree(7, true).unwrap();
    assert_eq!(tv.field("m_TextureFormat").and_then(TValue::as_i32), Some(FMT_RGBA_HALF));
    let expected_total = images * (4 * 4 * 8 + 2 * 2 * 8);
    let half = tv.field("image data").and_then(TValue::as_bytes).unwrap();
    assert_eq!(half.len(), expected_total);
    assert_eq!(
        tv.field("m_CompleteImageSize").and_then(TValue::as_u32),
        Some((expected_total / images) as u32)
    );

    // Check decoded HDR value > 1.0 preserved (not clipped to LDR).
    let r0 = f16_bits_to_f32(u16::from_le_bytes([half[0], half[1]]));
    let g0 = f16_bits_to_f32(u16::from_le_bytes([half[2], half[3]]));
    assert!((r0 - 2.0).abs() < 0.25, "expected image 0 R~2.0, got {r0}");
    assert!((g0 - 0.5).abs() < 0.15, "expected image 0 G~0.5, got {g0}");
    let img1_off = 4 * 4 * 8 + 2 * 2 * 8;
    let r1 = f16_bits_to_f32(u16::from_le_bytes([half[img1_off], half[img1_off + 1]]));
    assert!((r1 - 4.0).abs() < 0.5, "expected image 1 R~4.0, got {r1}");
}

#[test]
fn mipgroups_multi_bundle_rules_rewrite_and_install() {
    let work_td = tempdir().unwrap();
    let game_td = tempdir().unwrap();
    let work = work_td.path();
    let game = game_td.path();

    // Bundle A holds 6 Texture2D objects in CAB-a:
    //  1: wall_albedo        (512x512, mips=10) - Material ref in CAB-b -> TAGGED
    //  2: ui_button          (512x512, mips=10) - Material + Sprite ref in CAB-b -> NOT tagged
    //  3: atlas_sheet        (512x512, mips=10) - Material + SpriteAtlas ref in CAB-b -> NOT tagged
    //  4: scope_reticle_main (512x512, mips=10) - Material ref, reticle name -> NOT tagged
    //  5: tiny_trim          (256x256, mips=9)  - Material ref, <= SMALL -> NOT tagged
    //  6: script_item_icon   (512x512, mips=10) - No Material ref -> NOT tagged
    let td_tex = tex_type_def(28, false, false);
    let objs_a = vec![
        ObjDef { path_id: 1, type_idx: 0, data: encode_tex_obj("wall_albedo", 512, 512, 4, 25, 10, None, None, false, "", &[1, 2, 3, 4], 0, 0, "") },
        ObjDef { path_id: 2, type_idx: 0, data: encode_tex_obj("ui_button", 512, 512, 4, 25, 10, None, None, false, "", &[1, 2, 3, 4], 0, 0, "") },
        ObjDef { path_id: 3, type_idx: 0, data: encode_tex_obj("atlas_sheet", 512, 512, 4, 25, 10, None, None, false, "", &[1, 2, 3, 4], 0, 0, "") },
        ObjDef { path_id: 4, type_idx: 0, data: encode_tex_obj("scope_reticle_main", 512, 512, 4, 25, 10, None, None, false, "", &[1, 2, 3, 4], 0, 0, "") },
        ObjDef { path_id: 5, type_idx: 0, data: encode_tex_obj("tiny_trim", 256, 256, 4, 25, 9, None, None, false, "", &[1, 2, 3, 4], 0, 0, "") },
        ObjDef { path_id: 6, type_idx: 0, data: encode_tex_obj("script_item_icon", 512, 512, 4, 25, 10, None, None, false, "", &[1, 2, 3, 4], 0, 0, "") },
    ];
    let sf_a = build_serialized_file(19, &[td_tex], &objs_a, &[]);
    let bundle_a = pack_bundle(vec![BundleNode { path: "CAB-a".into(), flags: 4, data: sf_a }]);

    // Bundle B holds Material, Sprite, SpriteAtlas referencing CAB-a via external file id 1.
    let objs_b = vec![
        ObjDef {
            path_id: 100,
            type_idx: 0,
            data: encode_mat_obj(&[
                ("_MainTex", 1, 1),
                ("_UiTex", 1, 2),
                ("_AtlasTex", 1, 3),
                ("_RetTex", 1, 4),
                ("_SmallTex", 1, 5),
            ]),
        },
        ObjDef { path_id: 200, type_idx: 1, data: encode_sprite_obj((1, 2), (0, 0)) },
        ObjDef { path_id: 300, type_idx: 2, data: encode_atlas_obj(&[("sheet", (1, 3), (0, 0))]) },
    ];
    let sf_b = build_serialized_file(
        19,
        &[mat_type_def(), sprite_type_def(), atlas_type_def()],
        &objs_b,
        &["archive:/CAB-a/CAB-a"],
    );
    let bundle_b = pack_bundle(vec![BundleNode { path: "CAB-b".into(), flags: 4, data: sf_b }]);

    // Write footlong.base.hdog, porttest_index.json, and recomp_content.json.
    let hdog_path = work.join("footlong.base.hdog");
    let mut w = HdogWriter::create(&hdog_path).unwrap();
    let cat = serde_json::json!({"ModuleNamespace": "footlong.base", "FileIndex": 0});
    w.add_gzip_json("info", &serde_json::to_vec(&cat).unwrap()).unwrap();
    w.add_entry("bundle_a", *b"UABP", &bundle_a).unwrap();
    w.add_entry("bundle_b", *b"UABP", &bundle_b).unwrap();
    let man0 = w.finish().unwrap();

    let idx = serde_json::json!({
        "container": "footlong.base.hdog",
        "module": "footlong.base",
        "primary": "footlong.base",
        "files": ["footlong.base.hdog"],
        "bundles": [
            {"name": "bundle_a", "offset": man0[1].off, "size": man0[1].size},
            {"name": "bundle_b", "offset": man0[2].off, "size": man0[2].size},
        ],
        "banks": [],
        "scenes": []
    });
    let idx_path = work.join("porttest_index.json");
    fs::write(&idx_path, serde_json::to_vec_pretty(&idx).unwrap()).unwrap();

    let hdog_size = fs::metadata(&hdog_path).unwrap().len();
    let hdog_sha = sha256_file(&hdog_path);
    let idx_size = fs::metadata(&idx_path).unwrap().len();
    let idx_sha = sha256_file(&idx_path);
    let rec = serde_json::json!({
        "version": 1,
        "stages": {
            "bundles": {
                "stage": "bundles",
                "outputs": {
                    "footlong.base.hdog": {"size": hdog_size, "sha256": hdog_sha},
                    "porttest_index.json": {"size": idx_size, "sha256": idx_sha},
                }
            }
        }
    });
    fs::write(work.join("recomp_content.json"), serde_json::to_vec_pretty(&rec).unwrap()).unwrap();

    // First run: tags wall_albedo only, updates index & record, writes stamp, links into game dir.
    let rep1 = run_textures_stage(work, Some(game), Some(2), None, None).unwrap();
    assert!(!rep1.up_to_date);
    assert_eq!(rep1.world_count, 1);
    assert_eq!(rep1.tagged, 1);
    assert_eq!(rep1.files, 1);

    // Inspect rewritten bundle_a.
    let man1 = read_manifest(&hdog_path).unwrap();
    let raw_a = retubed_formats::hdog::read_entry(&hdog_path, man1[1].off, man1[1].size).unwrap();
    let unpacked_a = read_bundle_full(&raw_a).unwrap();
    let parsed_a = TypeTreeSFile::parse(unpacked_a.nodes[0].data.clone()).unwrap();
    for (pid, expected_group) in [
        (1i64, mipgroups::GROUP),
        (2, ""),
        (3, ""),
        (4, ""),
        (5, ""),
        (6, ""),
    ] {
        let tv = parsed_a.read_tree(pid, true).unwrap();
        assert_eq!(
            tv.field("m_MipmapLimitGroupName").and_then(TValue::as_str),
            Some(expected_group),
            "unexpected group for texture {pid}"
        );
    }

    // Verify porttest_index.json updated offsets match manifest.
    let idx1: serde_json::Value = serde_json::from_slice(&fs::read(&idx_path).unwrap()).unwrap();
    assert_eq!(idx1["bundles"][0]["offset"].as_u64(), Some(man1[1].off as u64));
    assert_eq!(idx1["bundles"][0]["size"].as_u64(), Some(man1[1].size as u64));
    assert_eq!(idx1["bundles"][1]["offset"].as_u64(), Some(man1[2].off as u64));

    // Verify recomp_content.json updated sha256 matches rewritten container.
    let rec1: serde_json::Value = serde_json::from_slice(&fs::read(work.join("recomp_content.json")).unwrap()).unwrap();
    let new_sha = sha256_file(&hdog_path);
    assert_eq!(rec1["stages"]["bundles"]["outputs"]["footlong.base.hdog"]["sha256"].as_str(), Some(new_sha.as_str()));

    // Verify stamp has both files map and entries list (for Unity JsonUtility) and game_built passes.
    let stamp1 = mipgroups::read_stamp(work).unwrap();
    assert_eq!(stamp1.version, mipgroups::VERSION);
    assert_eq!(stamp1.group, mipgroups::GROUP);
    assert!(stamp1.files.contains_key("footlong.base.hdog"));
    assert_eq!(stamp1.entries.len(), 1);
    assert!(mipgroups::game_built(game));
    assert!(game.join("footlong.base.hdog").is_file());
    assert!(game.join("recomp_mipgroups.json").is_file());

    // Second run must be idempotent / up_to_date.
    let rep2 = run_textures_stage(work, Some(game), Some(2), None, None).unwrap();
    assert!(rep2.up_to_date);
    assert_eq!(rep2.tagged, 1);
    assert_eq!(rep2.world_count, 1);
    assert_eq!(sha256_file(&hdog_path), new_sha);
}
