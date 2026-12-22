use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::Result;
use regex::Regex;
use std::fs;
use std::path::Path;
use std::sync::LazyLock;

const WAIT: &str = "4C6431C";
const NEXT: &str = "4BEEDD4";

static DECL_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r#"(?m)^(?P<i>[ \t]*)long (?P<v>bits\d*) = __Rewind\.Opaque<long>\("__native_0x(?P<f>4C6431C|4BEEDD4)\((?P<tok>[^,()]*), (?P<sec>BitConverter\.Int64BitsToDouble\(\(conv\.u8\(conv\.u4\(BitConverter\.SingleToInt32Bits\(Random\.Range\([^()]*\)\)\)\) \| \(0L << 32\)\)\)|[^,]*?), [^"]*\)"\);\n"#,
    )
    .unwrap()
});
static LIT_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[0-9.]+E-3\d\dd$").unwrap());
static FIELD_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"^BitConverter\.Int64BitsToDouble\(\(conv\.u8\(conv\.u4\(BitConverter\.SingleToInt32Bits\((?P<e>this\.\w+|t\d+\.(?P<f>\w+))\)\)\) \| \(0L << 32\)\)\)$",
    )
    .unwrap()
});
static RANGE_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"^BitConverter\.Int64BitsToDouble\(\(conv\.u8\(conv\.u4\(BitConverter\.SingleToInt32Bits\(Random\.Range\(t\d+\.(?P<a>\w+), t\d+\.(?P<b>\w+)\)\)\)\) \| \(0L << 32\)\)\)$",
    )
    .unwrap()
});
static CONST_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"^BitConverter\.Int64BitsToDouble\(\(conv\.u8\(conv\.u4\(__load4\((?P<va>\d+)L\)\)\) \| \(0L << 32\)\)\)$",
    )
    .unwrap()
});
static TOK_IDENT_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\A(?:this\.\w+|\w+)\z").unwrap());

struct ElfCache<'a> {
    path: Option<&'a Path>,
    loaded: bool,
    data: Option<Vec<u8>>,
}

impl<'a> ElfCache<'a> {
    fn new(path: Option<&'a Path>) -> Self {
        Self {
            path,
            loaded: false,
            data: None,
        }
    }

    fn rodata_float(&mut self, va: u64) -> Option<f32> {
        if !self.loaded {
            self.loaded = true;
            self.data = self.path.and_then(|p| fs::read(p).ok());
        }
        let d = self.data.as_deref()?;
        if d.len() < 0x3a {
            return None;
        }
        let phoff = u64::from_le_bytes(d[0x20..0x28].try_into().ok()?) as usize;
        let phentsize = u16::from_le_bytes(d[0x36..0x38].try_into().ok()?) as usize;
        let phnum = u16::from_le_bytes(d[0x38..0x3a].try_into().ok()?) as usize;
        if phentsize < 56 {
            return None;
        }
        for i in 0..phnum {
            let base = phoff.checked_add(i.checked_mul(phentsize)?)?;
            let end = base.checked_add(56)?;
            if end > d.len() {
                return None;
            }
            let typ = u32::from_le_bytes(d[base..base + 4].try_into().ok()?);
            let off = u64::from_le_bytes(d[base + 8..base + 16].try_into().ok()?);
            let vaddr = u64::from_le_bytes(d[base + 16..base + 24].try_into().ok()?);
            let filesz = u64::from_le_bytes(d[base + 32..base + 40].try_into().ok()?);
            if typ == 1 && va >= vaddr && va < vaddr.saturating_add(filesz) {
                let foff = off.checked_add(va - vaddr)? as usize;
                let fend = foff.checked_add(4)?;
                if fend > d.len() {
                    return None;
                }
                let bits: [u8; 4] = d[foff..fend].try_into().ok()?;
                return Some(f32::from_le_bytes(bits));
            }
        }
        None
    }
}

/// Format an `f64` identically to Python's `f'{val:.{p}g}'` for `p >= 1`.
fn py_format_g(val: f64, p: usize) -> String {
    if val.is_nan() {
        return "nan".to_string();
    }
    let sign = if val.is_sign_negative() { "-" } else { "" };
    let abs = val.abs();
    if abs.is_infinite() {
        return format!("{sign}inf");
    }
    if abs == 0.0 {
        return format!("{sign}0");
    }
    let prec = p.saturating_sub(1);
    let sci = format!("{abs:.prec$e}");
    let (mant, exp_str) = sci.split_once('e').expect("e in scientific format");
    let exp: i32 = exp_str.parse().expect("valid exponent");
    let digits: String = mant.chars().filter(|&c| c != '.').collect();

    if exp < -4 || exp >= p as i32 {
        let mut chars = digits.chars();
        let first = chars.next().unwrap();
        let frac = chars.as_str().trim_end_matches('0');
        let exp_fmt = format!("e{exp:+03}");
        if frac.is_empty() {
            format!("{sign}{first}{exp_fmt}")
        } else {
            format!("{sign}{first}.{frac}{exp_fmt}")
        }
    } else if exp >= 0 {
        let split = (exp + 1) as usize;
        let int_part = &digits[..split];
        let frac_part = digits[split..].trim_end_matches('0');
        if frac_part.is_empty() {
            format!("{sign}{int_part}")
        } else {
            format!("{sign}{int_part}.{frac_part}")
        }
    } else {
        let zeros = (-exp - 1) as usize;
        let mut frac = "0".repeat(zeros);
        frac.push_str(&digits);
        let frac = frac.trim_end_matches('0');
        format!("{sign}0.{frac}")
    }
}

fn outer_field(file_text: &str, x: &str) -> Option<String> {
    if !file_text.contains("CG__4__this") {
        return None;
    }
    let pat = format!(
        r"(?m)^\t+(?:\[[^\]]*\]\s*)*(?:public|private|internal|protected)[^;\n(=]*\b{}\s*[;=]",
        regex::escape(x)
    );
    let re = Regex::new(&pat).ok()?;
    if re.is_match(file_text) {
        Some(format!("CG__4__this.{x}"))
    } else {
        None
    }
}

fn seconds_literal(sec: &str, file_text: &str, elf: &mut ElfCache<'_>) -> Option<String> {
    if let Some(rm) = RANGE_RE.captures(sec) {
        let a = outer_field(file_text, &rm["a"])?;
        let b = outer_field(file_text, &rm["b"])?;
        return Some(format!("UnityEngine.Random.Range({a}, {b})"));
    }
    if let Some(fm) = FIELD_RE.captures(sec) {
        return match fm.name("f") {
            None => Some(fm["e"].to_string()),
            Some(f) => outer_field(file_text, f.as_str()),
        };
    }
    if let Some(cm) = CONST_RE.captures(sec) {
        let va: u64 = cm["va"].parse().ok()?;
        let f = elf.rodata_float(va)?;
        let f_d = f as f64;
        let mut chosen = None;
        for p in 1..10 {
            let r = py_format_g(f_d, p);
            if let Ok(parsed) = r.parse::<f64>() {
                if (parsed as f32) == f {
                    chosen = Some(r);
                    break;
                }
            }
        }
        let r = chosen?;
        let out = if r.contains('.') || r.contains('e') {
            format!("{r}f")
        } else {
            format!("{r}.0f")
        };
        return Some(out);
    }
    if !LIT_RE.is_match(sec) {
        return None;
    }
    let v: f64 = sec[..sec.len() - 1].parse().ok()?;
    // Subnormal double unit = 2^-1074 = f64::from_bits(1)
    let n = (v / f64::from_bits(1)).round_ties_even() as i64;
    let mut best: Option<String> = None;
    for k in (n - 2)..(n + 3) {
        let bits = (k as u64) as u32;
        let f = f32::from_bits(bits);
        let f_d = f as f64;
        let mut r_final = String::new();
        for p in 1..10 {
            let r = py_format_g(f_d, p);
            let matched = r
                .parse::<f64>()
                .map(|parsed| (parsed as f32).to_bits() == bits)
                .unwrap_or(false);
            r_final = r;
            if matched {
                break;
            }
        }
        if best.as_ref().map_or(true, |b| r_final.len() < b.len()) {
            best = Some(r_final);
        }
    }
    let mut best = best?;
    if !best.contains('e') && !best.contains('.') {
        best.push_str(".0");
    }
    best.push('f');
    Some(best)
}

fn parse_token(t: &str) -> Option<&str> {
    let t = t.trim();
    if matches!(t, "0L" | "0" | "0d") {
        Some("")
    } else if TOK_IDENT_RE.is_match(t) {
        Some(t)
    } else {
        None
    }
}

fn tail_400_chars(s: &str, start: usize) -> &str {
    let rest = &s[start..];
    match rest.char_indices().nth(400) {
        Some((idx, _)) => &rest[..idx],
        None => rest,
    }
}

pub fn run(tree: &mut SourceTree, ctx: &NativeCtx<'_>) -> Result<(i32, String)> {
    let mut elf = ElfCache::new(ctx.libil2cpp_path);
    let mut wait_cnt = 0usize;
    let mut next_cnt = 0usize;
    let mut skip_sec = 0usize;
    let mut skip_tok = 0usize;
    let mut skip_use = 0usize;
    let mut files = 0usize;

    let needle_wait = format!("__native_0x{WAIT}");
    let needle_next = format!("__native_0x{NEXT}");

    let paths = tree.cs_paths();
    for rel in paths {
        let orig = tree.get(&rel).unwrap();
        if !orig.contains(&needle_wait) && !orig.contains(&needle_next) {
            continue;
        }
        let orig_owned = orig.to_string();
        let mut s = orig_owned.clone();
        let mut pos = 0usize;

        while let Some(m) = DECL_RE.captures_at(&s, pos) {
            let full = m.get(0).unwrap();
            let ms = full.start();
            let me = full.end();
            let v = m["v"].to_string();
            let f_id = m["f"].to_string();
            let tok_raw = m["tok"].to_string();
            let sec_raw = m["sec"].to_string();

            let tail = tail_400_chars(&s, me);
            let use_re = Regex::new(&format!(
                r"\A([ \t]*[^\n]*?)__Rewind\.Reference<(?:UnityEngine\.)?Awaitable>\({v}\)"
            ))
            .unwrap();
            let use_cap = use_re.captures(tail);
            let tok = parse_token(&tok_raw).map(str::to_string);

            let (call, is_wait) = if f_id == WAIT {
                match seconds_literal(sec_raw.trim(), &orig_owned, &mut elf) {
                    Some(sec) => {
                        let c = match tok.as_deref() {
                            Some("") | None => format!("Awaitable.WaitForSecondsAsync({sec})"),
                            Some(t) => format!("Awaitable.WaitForSecondsAsync({sec}, {t})"),
                        };
                        (c, true)
                    }
                    None => {
                        skip_sec += 1;
                        pos = me;
                        continue;
                    }
                }
            } else {
                let c = format!("Awaitable.NextFrameAsync({})", tok.as_deref().unwrap_or(""));
                (c, false)
            };

            if tok.is_none() {
                skip_tok += 1;
                pos = me;
                continue;
            }

            let v_re = Regex::new(&format!(r"\b{v}\b")).unwrap();
            let Some(uc) = use_cap else {
                skip_use += 1;
                pos = me;
                continue;
            };
            let u0 = uc.get(0).unwrap();
            if v_re.is_match(&tail[u0.end()..]) {
                skip_use += 1;
                pos = me;
                continue;
            }
            let prefix = uc.get(1).unwrap().as_str().to_string();
            let start_use = me + u0.start();
            let end_use = me + u0.end();

            let new_s = format!(
                "{}{}{}{} /* REPAIRED (port/REPAIRS.md #073) */{}",
                &s[..ms],
                &s[me..start_use],
                prefix,
                call,
                &s[end_use..]
            );
            s = new_s;
            if is_wait {
                wait_cnt += 1;
            } else {
                next_cnt += 1;
            }
            pos = ms;
        }

        if s != orig_owned {
            tree.set(rel, s);
            files += 1;
        }
    }

    Ok((
        0,
        format!(
            "073: Awaitable waits restored {{'wait': {wait_cnt}, 'next': {next_cnt}, 'skipped_register_seconds': {skip_sec}, 'skipped_token': {skip_tok}, 'skipped_use': {skip_use}}} in {files} files"
        ),
    ))
}
