use crate::smolv;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use thiserror::Error;

pub const PROGRAM_VERSION: u32 = 202012090;
pub const PROGRAM_VULKAN: u32 = 25;
pub const HASH_AT: usize = 80;
pub const HASH_TAG: &[u8] = b"RETUBED repair 577";
pub const GLSL_UMIN: u32 = 38;
pub const BLOCK_VECTORS: u32 = 1024;

#[derive(Debug, Error)]
pub enum ClampError {
    #[error("{0}")]
    Clamp(String),
    #[error("{0}")]
    NotSearchable(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProgramStatus {
    Other,
    NotSearchable,
    Clean,
    Found,
}

#[derive(Debug, Clone)]
pub struct ProgramLayout {
    pub q: usize,
    pub p: usize,
    pub size: usize,
    pub stages: Vec<(usize, usize)>,
}

#[derive(Debug, Default, Clone)]
pub struct ShaderClampStats {
    pub searched: usize,
    pub programs: usize,
    pub reads: usize,
    pub not_searched: usize,
    pub other: usize,
}

fn instructions(w: &[u32]) -> Result<Vec<Vec<u32>>, ClampError> {
    let mut out = Vec::new();
    let mut i = 5usize;
    while i < w.len() {
        let n = (w[i] >> 16) as usize;
        if n < 1 || i + n > w.len() {
            return Err(ClampError::NotSearchable("SPIR-V: malformed instruction".into()));
        }
        out.push(w[i..i + n].to_vec());
        i += n;
    }
    Ok(out)
}

fn read_spv_string(words: &[u32]) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(words.len() * 4);
    for &w in words {
        bytes.extend_from_slice(&w.to_le_bytes());
    }
    let nul = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    bytes.truncate(nul);
    bytes
}

/// Clamp Forward+ light tile reads (`urp_Tiles`, `urp_ZBins`, `float4[1024]` uniform blocks)
/// in a Vulkan vertex SPIR-V module to `min(index, 1023)`.
pub fn clamp_spirv(spirv: &[u8]) -> Result<(Vec<u8>, usize), ClampError> {
    if spirv.len() % 4 != 0 || spirv.len() < 20 {
        return Err(ClampError::NotSearchable("not SPIR-V".into()));
    }
    let w: Vec<u32> = spirv
        .chunks_exact(4)
        .map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]]))
        .collect();
    if w[0] != smolv::SPIRV_MAGIC {
        return Err(ClampError::NotSearchable("not SPIR-V".into()));
    }
    let ins = instructions(&w)?;
    if !ins
        .iter()
        .any(|x| (x[0] & 0xFFFF) == 15 && x.get(1) == Some(&0))
    {
        return Ok((spirv.to_vec(), 0));
    }

    let mut types: HashMap<u32, (u32, Vec<u32>)> = HashMap::new();
    let mut consts: HashMap<u32, (u32, u32)> = HashMap::new();
    let mut variables: HashMap<u32, (u32, u32)> = HashMap::new();
    let mut defs: HashMap<u32, usize> = HashMap::new();
    let mut glsl: Option<u32> = None;

    for (k, x) in ins.iter().enumerate() {
        let op = x[0] & 0xFFFF;
        if op == 11 && x.len() >= 3 && read_spv_string(&x[2..]) == b"GLSL.std.450" {
            glsl = Some(x[1]);
        } else if matches!(op, 21 | 23 | 28 | 30 | 32) {
            types.insert(x[1], (op, x[2..].to_vec()));
        } else if op == 43 && x.len() == 4 {
            consts.insert(x[2], (x[1], x[3]));
        } else if op == 59 && x.len() >= 4 {
            variables.insert(x[2], (x[1], x[3]));
        }
        if smolv::has_type(op) && smolv::has_result(op) && x.len() >= 3 {
            defs.insert(x[2], k);
        }
    }

    let mut blocks: HashMap<u32, u32> = HashMap::new();
    for (&vid, &(ptr, storage)) in &variables {
        if storage != 2 {
            continue;
        }
        let Some((32, ptr_args)) = types.get(&ptr) else {
            continue;
        };
        let st = ptr_args[1];
        let Some((30, st_args)) = types.get(&st) else {
            continue;
        };
        if st_args.len() != 1 {
            continue;
        }
        let arr = st_args[0];
        let Some((28, arr_args)) = types.get(&arr) else {
            continue;
        };
        let (elem, length) = (arr_args[0], arr_args[1]);
        let Some((23, elem_args)) = types.get(&elem) else {
            continue;
        };
        if elem_args[1] != 4 {
            continue;
        }
        let Some(&(_, len_val)) = consts.get(&length) else {
            continue;
        };
        if len_val != BLOCK_VECTORS {
            continue;
        }
        blocks.insert(vid, len_val);
    }

    if blocks.is_empty() {
        return Ok((spirv.to_vec(), 0));
    }

    let mut uint_t = types
        .iter()
        .find_map(|(&t, (op, args))| (*op == 21 && args == &[32, 0]).then_some(t));

    let is_clamped = |idx: u32, n: u32| -> bool {
        let Some(&dk) = defs.get(&idx) else {
            return false;
        };
        let mut d = &ins[dk];
        if (d[0] & 0xFFFF) == 124 {
            let Some(&dk2) = defs.get(&d[3]) else {
                return false;
            };
            d = &ins[dk2];
        }
        (d[0] & 0xFFFF) == 12
            && d.len() == 7
            && Some(d[3]) == glsl
            && d[4] == GLSL_UMIN
            && consts.get(&d[6]).map_or(false, |&(_, v)| v == n - 1)
    };

    let todo: Vec<usize> = ins
        .iter()
        .enumerate()
        .filter_map(|(k, x)| {
            let op = x[0] & 0xFFFF;
            if (op == 65 || op == 66) && x.len() == 6 {
                if let Some(&n) = blocks.get(&x[3]) {
                    if !is_clamped(x[5], n) {
                        return Some(k);
                    }
                }
            }
            None
        })
        .collect();

    if todo.is_empty() {
        return Ok((spirv.to_vec(), 0));
    }

    let mut bound = w[3];
    let mut fresh = || {
        let id = bound;
        bound += 1;
        id
    };

    let mut new_imports: Vec<Vec<u32>> = Vec::new();
    let mut new_globals: Vec<Vec<u32>> = Vec::new();
    let uint_id = match uint_t {
        Some(t) => t,
        None => {
            let id = fresh();
            uint_t = Some(id);
            new_globals.push(vec![(4 << 16) | 21, id, 32, 0]);
            id
        }
    };
    let _ = uint_t;
    let glsl_id = match glsl {
        Some(g) => g,
        None => {
            let id = fresh();
            let name = b"GLSL.std.450\0\0\0\0";
            let mut v = vec![(6 << 16) | 11, id];
            for ch in name.chunks_exact(4) {
                v.push(u32::from_le_bytes([ch[0], ch[1], ch[2], ch[3]]));
            }
            new_imports.push(v);
            id
        }
    };

    let unique_ns: BTreeSet<u32> = todo.iter().map(|&k| blocks[&ins[k][3]]).collect();
    let mut last: HashMap<u32, u32> = HashMap::new();
    for n in unique_ns {
        let cid = consts
            .iter()
            .find_map(|(&id, &(t, v))| (t == uint_id && v == n - 1).then_some(id))
            .unwrap_or_else(|| {
                let id = fresh();
                new_globals.push(vec![(4 << 16) | 43, uint_id, id, n - 1]);
                id
            });
        last.insert(n, cid);
    }

    let mut result_type: HashMap<u32, u32> = HashMap::new();
    for (&res_id, &k) in &defs {
        result_type.insert(res_id, ins[k][1]);
    }

    let todo_set: BTreeSet<usize> = todo.iter().copied().collect();
    let mut out: Vec<Vec<u32>> = Vec::with_capacity(ins.len() + todo.len() * 3);
    for (k, x) in ins.iter().enumerate() {
        let mut cur = x.clone();
        if todo_set.contains(&k) {
            let idx = cur[5];
            let n = blocks[&cur[3]];
            let t_opt = result_type.get(&idx).copied();
            let m = fresh();
            if t_opt == Some(uint_id) {
                out.push(vec![
                    (7 << 16) | 12,
                    uint_id,
                    m,
                    glsl_id,
                    GLSL_UMIN,
                    idx,
                    last[&n],
                ]);
                cur[5] = m;
            } else {
                let t = t_opt.ok_or_else(|| {
                    ClampError::Clamp("SPIR-V: an index of an unexpected type".into())
                })?;
                match types.get(&t) {
                    Some((21, args)) if args[0] == 32 => {}
                    _ => {
                        return Err(ClampError::Clamp(
                            "SPIR-V: an index of an unexpected type".into(),
                        ));
                    }
                }
                let a = fresh();
                let b = fresh();
                out.push(vec![(4 << 16) | 124, uint_id, a, idx]);
                out.push(vec![
                    (7 << 16) | 12,
                    uint_id,
                    m,
                    glsl_id,
                    GLSL_UMIN,
                    a,
                    last[&n],
                ]);
                out.push(vec![(4 << 16) | 124, t, b, m]);
                cur[5] = b;
            }
        }
        out.push(cur);
    }

    let mut res: Vec<Vec<u32>> = Vec::with_capacity(out.len() + new_imports.len() + new_globals.len());
    for x in out {
        let op = x[0] & 0xFFFF;
        if op == 14 && !new_imports.is_empty() {
            res.append(&mut new_imports);
        }
        if op == 54 && !new_globals.is_empty() {
            res.append(&mut new_globals);
        }
        res.push(x);
    }
    if !new_imports.is_empty() || !new_globals.is_empty() {
        return Err(ClampError::Clamp(
            "SPIR-V: no place for the new declarations".into(),
        ));
    }

    let mut bytes = Vec::with_capacity((5 + res.iter().map(|v| v.len()).sum::<usize>()) * 4);
    for hw in [w[0], w[1], w[2], bound, w[4]] {
        bytes.extend_from_slice(&hw.to_le_bytes());
    }
    for x in res {
        for v in x {
            bytes.extend_from_slice(&v.to_le_bytes());
        }
    }
    Ok((bytes, todo.len()))
}

fn rd_u32(d: &[u8], o: usize) -> Option<u32> {
    let s = d.get(o..o + 4)?;
    Some(u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
}

fn locate(raw: &[u8]) -> Result<Option<ProgramLayout>, ClampError> {
    if raw.len() < 32 {
        return Ok(None);
    }
    let version = rd_u32(raw, 0).unwrap();
    let kind = rd_u32(raw, 4).unwrap();
    if version != PROGRAM_VERSION || kind != PROGRAM_VULKAN {
        return Ok(None);
    }
    let keywords = rd_u32(raw, 24)
        .ok_or_else(|| ClampError::NotSearchable("program blob: header truncated".into()))?;
    let mut p = 28usize;
    for _ in 0..keywords {
        let n = rd_u32(raw, p)
            .ok_or_else(|| ClampError::NotSearchable("program blob: header runs past its end".into()))?
            as usize;
        p = (p + 4 + n + 3) & !3;
    }
    let size = rd_u32(raw, p)
        .ok_or_else(|| ClampError::NotSearchable("program blob: header runs past its end".into()))?
        as usize;
    let q = p + 4;
    let count = (rd_u32(raw, q)
        .ok_or_else(|| ClampError::NotSearchable("program blob: header runs past its end".into()))?
        >> 24) as usize;
    let mut stages = Vec::with_capacity(count);
    for i in 0..count {
        let o = rd_u32(raw, q + 4 + 8 * i)
            .ok_or_else(|| ClampError::NotSearchable("program blob: header runs past its end".into()))?
            as usize;
        let n = rd_u32(raw, q + 8 + 8 * i)
            .ok_or_else(|| ClampError::NotSearchable("program blob: header runs past its end".into()))?
            as usize;
        stages.push((o, n));
    }
    let live: Vec<(usize, usize)> = stages.iter().copied().filter(|&(_, n)| n != 0).collect();
    if live.is_empty()
        || live.iter().map(|&(o, n)| o + n).max().unwrap_or(0) != size
        || q + size > raw.len()
    {
        return Err(ClampError::NotSearchable(
            "program blob: the stages do not end where the data block does".into(),
        ));
    }
    if live.iter().any(|&(o, _)| raw.get(q + o..q + o + 4) != Some(b"LOMS")) {
        return Err(ClampError::NotSearchable(
            "program blob: a stage is not SMOL-V".into(),
        ));
    }
    Ok(Some(ProgramLayout { q, p, size, stages }))
}

pub fn search_program(
    raw: &[u8],
) -> (ProgramStatus, BTreeMap<usize, Vec<u8>>, usize, Option<ProgramLayout>) {
    let info = match locate(raw) {
        Ok(Some(l)) => l,
        Ok(None) => return (ProgramStatus::Other, BTreeMap::new(), 0, None),
        Err(_) => return (ProgramStatus::NotSearchable, BTreeMap::new(), 0, None),
    };
    let mut found = BTreeMap::new();
    let mut total = 0usize;
    for (i, &(o, n)) in info.stages.iter().enumerate() {
        if n == 0 {
            continue;
        }
        let spirv = match smolv::decode(&raw[info.q + o..info.q + o + n]) {
            Ok(s) => s,
            Err(_) => return (ProgramStatus::NotSearchable, BTreeMap::new(), 0, Some(info)),
        };
        let (patched, reads) = match clamp_spirv(&spirv) {
            Ok(p) => p,
            Err(ClampError::NotSearchable(_)) => {
                return (ProgramStatus::NotSearchable, BTreeMap::new(), 0, Some(info));
            }
            Err(_) => return (ProgramStatus::NotSearchable, BTreeMap::new(), 0, Some(info)),
        };
        if reads > 0 {
            found.insert(i, patched);
            total += reads;
        }
    }
    let status = if found.is_empty() {
        ProgramStatus::Clean
    } else {
        ProgramStatus::Found
    };
    (status, found, total, Some(info))
}

pub fn patch_program(raw: &[u8]) -> Result<(Option<Vec<u8>>, usize), ClampError> {
    let (status, found, total, info_opt) = search_program(raw);
    if status != ProgramStatus::Found {
        return Ok((None, 0));
    }
    let info = info_opt.unwrap();
    let live: Vec<usize> = (0..info.stages.len())
        .filter(|&i| info.stages[i].1 != 0)
        .collect();
    if live.iter().map(|&i| info.stages[i].0).min().unwrap_or(0) < HASH_AT + 16 * info.stages.len() {
        return Err(ClampError::Clamp(
            "program blob: the stage hashes are not where they are in the game's programs".into(),
        ));
    }

    let mut new_code: BTreeMap<usize, Vec<u8>> = BTreeMap::new();
    for (&i, patched) in &found {
        let code = smolv::encode(patched).map_err(|e| ClampError::Clamp(e.0))?;
        let back = smolv::decode(&code).map_err(|e| ClampError::Clamp(e.0))?;
        if back != *patched {
            return Err(ClampError::Clamp(
                "SMOL-V: the encoded stage does not decode to the patched program".into(),
            ));
        }
        new_code.insert(i, code);
    }

    let mut order = live;
    order.sort_by_key(|&i| info.stages[i].0);
    let first = info.stages[order[0]].0;
    let mut block = raw[info.q..info.q + first].to_vec();
    let mut pos = first;
    for i in order {
        let (o, n) = info.stages[i];
        if o != pos {
            return Err(ClampError::Clamp(
                "program blob: the stages are not packed one after the other".into(),
            ));
        }
        let code = new_code
            .get(&i)
            .map(Vec::as_slice)
            .unwrap_or(&raw[info.q + o..info.q + o + n]);
        let blen = block.len() as u32;
        let clen = code.len() as u32;
        block[4 + 8 * i..8 + 8 * i].copy_from_slice(&blen.to_le_bytes());
        block[8 + 8 * i..12 + 8 * i].copy_from_slice(&clen.to_le_bytes());
        if new_code.contains_key(&i) {
            let mut h = Sha256::new();
            h.update(HASH_TAG);
            h.update(code);
            let dig = h.finalize();
            block[HASH_AT + 16 * i..HASH_AT + 16 * i + 16].copy_from_slice(&dig[..16]);
        }
        block.extend_from_slice(code);
        pos += n;
    }

    let tail_start = (info.q + info.size + 3) & !3;
    let tail = &raw[tail_start..];
    let mut head = raw[..info.q].to_vec();
    let new_size = block.len() as u32;
    head[info.p..info.p + 4].copy_from_slice(&new_size.to_le_bytes());
    let mut out = head;
    out.extend_from_slice(&block);
    while out.len() % 4 != 0 {
        out.push(0);
    }
    out.extend_from_slice(tail);
    Ok((Some(out), total))
}

/// Patch LZ4-compressed shader segments in place (Phase 3 UnityFS writer hook).
pub fn patch_shader_segments(
    compressed_blob: &[u8],
    offsets: &mut [Vec<u32>],
    compressed_lengths: &mut [Vec<u32>],
    decompressed_lengths: &mut [Vec<u32>],
    vertex_blobs: &BTreeSet<usize>,
) -> Result<(Option<Vec<u8>>, ShaderClampStats), ClampError> {
    let mut stats = ShaderClampStats::default();
    if vertex_blobs.is_empty() {
        return Ok((None, stats));
    }
    let mut new_parts: Vec<Option<Vec<Vec<u8>>>> = Vec::with_capacity(offsets.len());
    let mut changed = false;

    for pi in 0..offsets.len() {
        let mut segs: Vec<Vec<u8>> = Vec::with_capacity(offsets[pi].len());
        let mut ok = true;
        for k in 0..offsets[pi].len() {
            let o = offsets[pi][k] as usize;
            let c = compressed_lengths[pi][k] as usize;
            let d = decompressed_lengths[pi][k] as usize;
            match compressed_blob
                .get(o..o + c)
                .and_then(|src| lz4_flex::block::decompress(src, d).ok())
            {
                Some(dec) => segs.push(dec),
                None => {
                    ok = false;
                    break;
                }
            }
        }
        if !ok || segs.is_empty() {
            stats.not_searched += vertex_blobs.len();
            new_parts.push(None);
            continue;
        }
        let n = rd_u32(&segs[0], 0).unwrap_or(0) as usize;
        let mut table: Vec<(usize, usize, usize)> = Vec::with_capacity(n);
        let mut tbl_ok = true;
        for i in 0..n {
            if let (Some(a), Some(b), Some(c)) = (
                rd_u32(&segs[0], 4 + 12 * i),
                rd_u32(&segs[0], 8 + 12 * i),
                rd_u32(&segs[0], 12 + 12 * i),
            ) {
                table.push((a as usize, b as usize, c as usize));
            } else {
                tbl_ok = false;
                break;
            }
        }
        if !tbl_ok {
            stats.not_searched += vertex_blobs.len();
            new_parts.push(None);
            continue;
        }

        let mut seg_changed = BTreeSet::new();
        for &bi in vertex_blobs {
            if bi >= n {
                continue;
            }
            let (off, ln, sg) = table[bi];
            if sg >= segs.len() || off + ln > segs[sg].len() {
                stats.not_searched += 1;
                continue;
            }
            let raw = segs[sg][off..off + ln].to_vec();
            let (status, _, _, _) = search_program(&raw);
            match status {
                ProgramStatus::Other => {
                    stats.other += 1;
                    continue;
                }
                ProgramStatus::NotSearchable => {
                    stats.not_searched += 1;
                    continue;
                }
                ProgramStatus::Clean => {
                    stats.searched += 1;
                    continue;
                }
                ProgramStatus::Found => {
                    stats.searched += 1;
                }
            }
            let (Some(new_prog), r) = patch_program(&raw)? else {
                continue;
            };
            while segs[sg].len() % 4 != 0 {
                segs[sg].push(0);
            }
            table[bi] = (segs[sg].len(), new_prog.len(), sg);
            segs[sg].extend_from_slice(&new_prog);
            seg_changed.insert(sg);
            stats.programs += 1;
            stats.reads += r;
        }

        if !seg_changed.is_empty() {
            changed = true;
            for (i, &(a, b, c)) in table.iter().enumerate() {
                segs[0][4 + 12 * i..8 + 12 * i].copy_from_slice(&(a as u32).to_le_bytes());
                segs[0][8 + 12 * i..12 + 12 * i].copy_from_slice(&(b as u32).to_le_bytes());
                segs[0][12 + 12 * i..16 + 12 * i].copy_from_slice(&(c as u32).to_le_bytes());
            }
        }
        new_parts.push(Some(segs));
    }

    if !changed {
        return Ok((None, stats));
    }

    let mut blob = Vec::new();
    for (pi, part_opt) in new_parts.into_iter().enumerate() {
        let old_o = offsets[pi].clone();
        let old_c = compressed_lengths[pi].clone();
        let old_d = decompressed_lengths[pi].clone();
        match part_opt {
            None => {
                offsets[pi].clear();
                for k in 0..old_o.len() {
                    let o = old_o[k] as usize;
                    let c = old_c[k] as usize;
                    offsets[pi].push(blob.len() as u32);
                    blob.extend_from_slice(&compressed_blob[o..o + c]);
                }
            }
            Some(segs) => {
                offsets[pi].clear();
                compressed_lengths[pi].clear();
                decompressed_lengths[pi].clear();
                for (k, s) in segs.into_iter().enumerate() {
                    let o = old_o[k] as usize;
                    let c_len = old_c[k] as usize;
                    let d_len = old_d[k] as usize;
                    let same = s.len() == d_len
                        && lz4_flex::block::decompress(&compressed_blob[o..o + c_len], d_len).ok()
                            == Some(s.clone());
                    let comp = if same {
                        compressed_blob[o..o + c_len].to_vec()
                    } else {
                        lz4_flex::block::compress(&s)
                    };
                    offsets[pi].push(blob.len() as u32);
                    compressed_lengths[pi].push(comp.len() as u32);
                    decompressed_lengths[pi].push(s.len() as u32);
                    blob.extend_from_slice(&comp);
                }
            }
        }
    }
    Ok((Some(blob), stats))
}
