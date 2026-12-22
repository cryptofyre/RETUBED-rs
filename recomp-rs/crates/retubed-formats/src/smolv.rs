use thiserror::Error;

pub const SMOL_MAGIC: u32 = 0x534D_4F4C; // "SMOL" (bytes "LOMS" little-endian)
pub const SPIRV_MAGIC: u32 = 0x0723_0203;
pub const VERSION: u32 = 1;

const OP_DECORATE: u32 = 71;
const OP_MEMBER_DECORATE: u32 = 72;
const OP_VECTOR_SHUFFLE: u32 = 79;
const OP_SHUFFLE_COMPACT: u32 = 13;
const OP_LOAD: u32 = 61;
const OP_ACCESS_CHAIN: u32 = 65;

const TABLE: &[u8] = concat!(
    "0000110000000001000000000000000000011100000010001101112100010001000100011100100110011001100110011001100110011001",
    "1001100110011001100110011001100110011001100100011100110011001100119011011100110011001100110011901100110011011100",
    "0000119011001101110011110021000000001101110011001100110011000001000110000000000011001111112111211190111111211110",
    "1100110011001121112111311131112111211131113111211131113111210031111011101110112011101120111011101100111011101110",
    "1110111011101110111011101110111011101110111011111110110011101110112011201120112011201120112011201120112011201120",
    "1120112011201120112011201120112011201120112011201120110011101110111011101110111011101120112011201120112011201120",
    "1110113011201120112011201120112011201120112011201120112011201120112011201120112011201120112011201100110011201120",
    "1120112011201120111011401130113011101110110011001100110011001100110011001100110011001100000000000000000011001100",
    "0030002011001100000011001100110011001100110011001100110011001100110011001100110011001100002100111000001000310000",
    "0000000000000000000000001100110000001100110011001100110011001100110011001100110011001100110011001100110011001100",
    "0000000011001100110011001100000000001100110011001100110011001100110000000000110011000000000011001100112111211131",
    "1131112111211131113111211131113111100000110000001100110011001100110011001100110011010021110000010001111111111111",
    "1111111111111111111111111111111111111111111111111111111111111111111111111111111111111111111111111111111111111111",
    "111111111111",
)
.as_bytes();

const OPS: u32 = (TABLE.len() / 4) as u32;

#[derive(Debug, Error)]
#[error("{0}")]
pub struct SmolvError(pub String);

#[inline]
fn swap_op(op: u32) -> u32 {
    match op {
        71 => 0,
        0 => 71,
        61 => 1,
        1 => 61,
        62 => 2,
        2 => 62,
        65 => 3,
        3 => 65,
        79 => 4,
        4 => 79,
        72 => 7,
        7 => 72,
        248 => 8,
        8 => 248,
        59 => 9,
        9 => 59,
        133 => 10,
        10 => 133,
        129 => 11,
        11 => 129,
        32 => 14,
        14 => 32,
        127 => 15,
        15 => 127,
        _ => op,
    }
}

#[inline]
fn field(op: u32, k: usize) -> u32 {
    if op < OPS {
        (TABLE[op as usize * 4 + k] - b'0') as u32
    } else {
        0
    }
}

#[inline]
pub fn has_result(op: u32) -> bool {
    field(op, 0) != 0
}

#[inline]
pub fn has_type(op: u32) -> bool {
    field(op, 1) != 0
}

#[inline]
fn delta_count(op: u32) -> u32 {
    field(op, 2)
}

#[inline]
fn var_rest(op: u32) -> bool {
    field(op, 3) != 0
}

#[inline]
fn decoration_extra(dec: u32) -> i32 {
    if dec == 0 || (2..=5).contains(&dec) {
        0
    } else if (29..=37).contains(&dec) {
        1
    } else {
        -1
    }
}

#[inline]
fn zig(i: u32) -> u32 {
    let s = (i as i32 >> 31) as u32;
    (i << 1) ^ s
}

#[inline]
fn unzig(u: u32) -> u32 {
    if u & 1 != 0 {
        (u >> 1) ^ u32::MAX
    } else {
        u >> 1
    }
}

#[inline]
fn encode_len(op: u32, n: u32) -> i64 {
    let mut r = n as i64 - 1;
    if op == OP_VECTOR_SHUFFLE || op == OP_SHUFFLE_COMPACT {
        r -= 4;
    }
    if op == OP_DECORATE {
        r -= 2;
    }
    if op == OP_LOAD || op == OP_ACCESS_CHAIN {
        r -= 3;
    }
    r
}

#[inline]
fn decode_len(op: u32, n: u32) -> u32 {
    let mut r = n.wrapping_add(1);
    if op == OP_VECTOR_SHUFFLE || op == OP_SHUFFLE_COMPACT {
        r = r.wrapping_add(4);
    }
    if op == OP_DECORATE {
        r = r.wrapping_add(2);
    }
    if op == OP_LOAD || op == OP_ACCESS_CHAIN {
        r = r.wrapping_add(3);
    }
    r
}

#[inline]
fn write_varint(out: &mut Vec<u8>, mut v: u32) {
    while v > 127 {
        out.push(((v & 127) | 128) as u8);
        v >>= 7;
    }
    out.push((v & 127) as u8);
}

struct Reader<'a> {
    b: &'a [u8],
    p: usize,
}

impl<'a> Reader<'a> {
    fn varint(&mut self) -> u32 {
        let mut v = 0u32;
        let mut shift = 0u32;
        while self.p < self.b.len() {
            let x = self.b[self.p];
            self.p += 1;
            if shift < 32 {
                v |= ((x & 127) as u32) << shift;
            }
            shift += 7;
            if x & 128 == 0 {
                break;
            }
        }
        v
    }

    fn u32(&mut self) -> Result<u32, SmolvError> {
        let s = self
            .b
            .get(self.p..self.p + 4)
            .ok_or_else(|| SmolvError("SMOL-V: truncated".into()))?;
        self.p += 4;
        Ok(u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
    }

    fn byte(&mut self) -> Result<u8, SmolvError> {
        let v = *self
            .b
            .get(self.p)
            .ok_or_else(|| SmolvError("SMOL-V: truncated".into()))?;
        self.p += 1;
        Ok(v)
    }
}

pub fn decoded_size(smolv: &[u8]) -> usize {
    if smolv.len() < 24 {
        return 0;
    }
    let magic = u32::from_le_bytes([smolv[0], smolv[1], smolv[2], smolv[3]]);
    let ver = u32::from_le_bytes([smolv[4], smolv[5], smolv[6], smolv[7]]);
    let spv = ver & 0x00FF_FFFF;
    if magic != SMOL_MAGIC || !(0x0001_0000..=0x0001_0600).contains(&spv) || (ver >> 24) > VERSION {
        return 0;
    }
    u32::from_le_bytes([smolv[20], smolv[21], smolv[22], smolv[23]]) as usize
}

pub fn decode(smolv: &[u8]) -> Result<Vec<u8>, SmolvError> {
    let size = decoded_size(smolv);
    if size == 0 {
        return Err(SmolvError(
            "not SMOL-V (or an encoding version this decoder does not know)".into(),
        ));
    }
    let mut r = Reader { b: smolv, p: 4 };
    let ver = r.u32()?;
    let smol_version = ver >> 24;
    let mut out = vec![
        SPIRV_MAGIC,
        ver & 0x00FF_FFFF,
        r.u32()?,
        r.u32()?,
        r.u32()?,
    ];
    r.p += 4;
    if smol_version != 0 && smol_version != 1 {
        return Err(SmolvError(format!(
            "SMOL-V encoding version {smol_version}"
        )));
    }
    let mut prev_result = 0u32;
    let mut prev_decorate = 0u32;

    while r.p < smolv.len() {
        let val = r.varint();
        let n_raw = ((val >> 20) << 4) | ((val >> 4) & 0xF);
        let op_raw = ((val >> 4) & 0xFFF0) | (val & 0xF);
        let mut op = swap_op(op_raw);
        let n = decode_len(op, n_raw);
        let swizzle = op == OP_SHUFFLE_COMPACT;
        if swizzle {
            op = OP_VECTOR_SHUFFLE;
        }
        out.push((n << 16) | op);
        let mut k = 1u32;
        if has_type(op) {
            out.push(r.varint());
            k += 1;
        }
        if has_result(op) {
            prev_result = prev_result.wrapping_add(unzig(r.varint()));
            out.push(prev_result);
            k += 1;
        }
        if op == OP_DECORATE || op == OP_MEMBER_DECORATE {
            prev_decorate = prev_decorate.wrapping_add(unzig(r.varint()));
            out.push(prev_decorate);
            k += 1;
        }
        if op == OP_MEMBER_DECORATE {
            let count = r.byte()? as u32;
            let mut prev_index = 0u32;
            let mut prev_offset = 0u32;
            for m in 0..count {
                let index = r.varint().wrapping_add(prev_index);
                prev_index = index;
                let dec = r.varint();
                let extra = decoration_extra(dec);
                let mlen = if extra == -1 {
                    r.varint().wrapping_add(4)
                } else {
                    (4 + extra) as u32
                };
                if m != 0 {
                    out.push((mlen << 16) | op);
                    out.push(prev_decorate);
                }
                out.push(index);
                out.push(dec);
                if dec == 35 {
                    if mlen != 5 {
                        return Err(SmolvError(
                            "SMOL-V: Offset decoration of an unexpected length".into(),
                        ));
                    }
                    prev_offset = r.varint().wrapping_add(prev_offset);
                    out.push(prev_offset);
                } else {
                    for _ in 4..mlen {
                        out.push(r.varint());
                    }
                }
            }
            continue;
        }
        for _ in 0..delta_count(op) {
            if k >= n {
                break;
            }
            out.push(prev_result.wrapping_sub(unzig(r.varint())));
            k += 1;
        }
        if swizzle && n <= 9 {
            let s = r.byte()? as u32;
            for (i, sh) in [(5u32, 6u32), (6, 4), (7, 2), (8, 0)] {
                if n > i {
                    out.push((s >> sh) & 3);
                }
            }
        } else if var_rest(op) {
            for _ in k..n {
                out.push(r.varint());
            }
        } else {
            for _ in k..n {
                out.push(r.u32()?);
            }
        }
    }

    let mut data = Vec::with_capacity(out.len() * 4);
    for w in out {
        data.extend_from_slice(&w.to_le_bytes());
    }
    if data.len() != size {
        return Err(SmolvError(format!(
            "SMOL-V: decoded {} bytes, the header says {size}",
            data.len()
        )));
    }
    Ok(data)
}

pub fn encode(spirv: &[u8]) -> Result<Vec<u8>, SmolvError> {
    if spirv.len() % 4 != 0 || spirv.len() < 20 {
        return Err(SmolvError("not SPIR-V (size)".into()));
    }
    let w: Vec<u32> = spirv
        .chunks_exact(4)
        .map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]]))
        .collect();
    if w[0] != SPIRV_MAGIC || !(0x0001_0000..=0x0001_0600).contains(&w[1]) {
        return Err(SmolvError("not SPIR-V (header)".into()));
    }
    let mut out = Vec::with_capacity(spirv.len());
    for word in [
        SMOL_MAGIC,
        (w[1] & 0x00FF_FFFF) + (VERSION << 24),
        w[2],
        w[3],
        w[4],
        spirv.len() as u32,
    ] {
        out.extend_from_slice(&word.to_le_bytes());
    }
    let mut prev_result = 0u32;
    let mut prev_decorate = 0u32;
    let mut i = 5usize;
    let end = w.len();

    while i < end {
        let n = w[i] >> 16;
        let mut op = w[i] & 0xFFFF;
        if n < 1 || i + n as usize > end {
            return Err(SmolvError("SPIR-V: malformed instruction".into()));
        }
        let words = &w[i..i + n as usize];
        let mut swizzle = 0u8;
        if op == OP_VECTOR_SHUFFLE && n <= 9 {
            let s = [
                if n > 5 { words[5] } else { 0 },
                if n > 6 { words[6] } else { 0 },
                if n > 7 { words[7] } else { 0 },
                if n > 8 { words[8] } else { 0 },
            ];
            if s.iter().all(|&x| x < 4) {
                op = OP_SHUFFLE_COMPACT;
                swizzle = ((s[0] << 6) | (s[1] << 4) | (s[2] << 2) | s[3]) as u8;
            }
        }
        let ln = encode_len(op, n);
        if !(0..=0xFFFF).contains(&ln) {
            return Err(SmolvError(
                "SPIR-V: instruction too short for its op".into(),
            ));
        }
        let ln = ln as u32;
        let rop = swap_op(op);
        write_varint(
            &mut out,
            ((ln >> 4) << 20) | ((rop >> 4) << 8) | ((ln & 0xF) << 4) | (rop & 0xF),
        );
        let mut k = 1usize;
        if has_type(op) {
            if k >= n as usize {
                return Err(SmolvError("SPIR-V: missing type".into()));
            }
            write_varint(&mut out, words[k]);
            k += 1;
        }
        if has_result(op) {
            if k >= n as usize {
                return Err(SmolvError("SPIR-V: missing result".into()));
            }
            write_varint(&mut out, zig(words[k].wrapping_sub(prev_result)));
            prev_result = words[k];
            k += 1;
        }
        if op == OP_DECORATE || op == OP_MEMBER_DECORATE {
            if k >= n as usize {
                return Err(SmolvError("SPIR-V: missing decoration target".into()));
            }
            write_varint(&mut out, zig(words[k].wrapping_sub(prev_decorate)));
            prev_decorate = words[k];
            k += 1;
        }
        if op == OP_MEMBER_DECORATE {
            let target = words[k - 1];
            let mut j = i;
            let mut prev_index = 0u32;
            let mut prev_offset = 0u32;
            let count_at = out.len();
            out.push(0);
            let mut count = 0u8;
            while j < end && count < 255 {
                let mn = w[j] >> 16;
                let mop = w[j] & 0xFFFF;
                if mn < 1 || j + mn as usize > end {
                    return Err(SmolvError("SPIR-V: malformed instruction".into()));
                }
                if mop != OP_MEMBER_DECORATE {
                    break;
                }
                if mn < 4 {
                    return Err(SmolvError("SPIR-V: short MemberDecorate".into()));
                }
                if w[j + 1] != target {
                    break;
                }
                let index = w[j + 2];
                write_varint(&mut out, index.wrapping_sub(prev_index));
                prev_index = index;
                let dec = w[j + 3];
                write_varint(&mut out, dec);
                let extra = decoration_extra(dec);
                if extra == -1 {
                    write_varint(&mut out, mn - 4);
                } else if extra + 4 != mn as i32 {
                    return Err(SmolvError(
                        "SPIR-V: MemberDecorate of an unexpected length".into(),
                    ));
                }
                if dec == 35 {
                    if mn != 5 {
                        return Err(SmolvError(
                            "SPIR-V: Offset decoration of an unexpected length".into(),
                        ));
                    }
                    write_varint(&mut out, w[j + 4].wrapping_sub(prev_offset));
                    prev_offset = w[j + 4];
                } else {
                    for &x in &w[j + 4..j + mn as usize] {
                        write_varint(&mut out, x);
                    }
                }
                j += mn as usize;
                count += 1;
            }
            out[count_at] = count;
            i = j;
            continue;
        }
        for _ in 0..delta_count(op) {
            if k >= n as usize {
                break;
            }
            write_varint(&mut out, zig(prev_result.wrapping_sub(words[k])));
            k += 1;
        }
        if op == OP_SHUFFLE_COMPACT {
            out.push(swizzle);
        } else if var_rest(op) {
            for &x in &words[k..] {
                write_varint(&mut out, x);
            }
        } else {
            for &x in &words[k..] {
                out.extend_from_slice(&x.to_le_bytes());
            }
        }
        i += n as usize;
    }
    Ok(out)
}
