use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Result};
use regex::Regex;
use std::sync::LazyLock;

const COMPAT: &str = "using UnityEngine;\n\nnamespace Footlong.PortCompat\n{\n\t// Added by the port (port/REPAIRS.md #011): stand-ins for private UnityEngine natives that IL2CPP inlined into\n\t// game code and that have no exact public equivalent. Not part of the original game.\n\tinternal static class PortCompat\n\t{\n\t\tpublic static Quaternion QuaternionFromEulerRad(Vector3 euler)\n\t\t{\n\t\t\treturn Quaternion.Euler(euler * Mathf.Rad2Deg);\n\t\t}\n\n\t\tpublic static void QuaternionToAxisAngleRad(Quaternion q, out Vector3 axis, out float angleRad)\n\t\t{\n\t\t\tq.ToAngleAxis(out float angleDeg, out axis);\n\t\t\tangleRad = angleDeg * Mathf.Deg2Rad;\n\t\t}\n\t}\n}\n";

static K_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?s)^\(?\(float\)System\.Math\.PI / 180f\)? \* (.+)$|^(.+) \* \(\(float\)System\.Math\.PI / 180f\)$",
    )
    .unwrap()
});
static VEC: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"\b(Vector[23])\.(zero|one|up|down|left|right|forward|back|positiveInfinity|negativeInfinity)Vector\b",
    )
    .unwrap()
});
static FIELD_ASSIGN_START: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\s*\.\s*\w+\s*=[^=]").unwrap());
static Q_INTERNAL: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\bQuaternion\.(Internal_\w+)\(").unwrap());
static PREV_IDENT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[\w.]$").unwrap());
static GEN_CLOSE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[\w.]<[^<>]*$").unwrap());
static UNWRAP_RO: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?s)^ILSpyHelper_AsRefReadOnly\((.*)\)$").unwrap());
static NEW_VEC3: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?s)^new Vector3\((.*)\)$").unwrap());
static CAST_PI: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\(float\)System\.Math\.PI$").unwrap());

fn direct_map(name: &str) -> Option<&'static str> {
    match name {
        "Internal_Slerp" => Some("Slerp"),
        "Internal_SlerpUnclamped" => Some("SlerpUnclamped"),
        "Internal_Lerp" => Some("Lerp"),
        "Internal_Inverse" => Some("Inverse"),
        "Internal_FromToRotation" => Some("FromToRotation"),
        "Internal_LookRotation" => Some("LookRotation"),
        "Internal_AngleAxis" => Some("AngleAxis"),
        _ => None,
    }
}

fn split_args(s: &str, i: usize) -> Result<(Vec<String>, usize)> {
    let b = s.as_bytes();
    let mut depth = 0i32;
    let mut args = Vec::new();
    let mut cur = String::new();
    let mut j = i;
    while j < b.len() {
        let ch = s[j..].chars().next().unwrap();
        let clen = ch.len_utf8();
        let prev_matches = if j > 0 {
            let pstart = s[..j].char_indices().next_back().map_or(0, |(idx, _)| idx);
            PREV_IDENT.is_match(&s[pstart..j])
        } else {
            false
        };
        if matches!(ch, '(' | '[' | '{' | '<') && !(ch == '<' && !prev_matches) {
            depth += 1;
            if depth == 1 && ch == '(' {
                j += clen;
                continue;
            }
        } else if matches!(ch, ')' | ']' | '}')
            || (ch == '>' && depth > 1 && !cur.is_empty() && GEN_CLOSE.is_match(&cur))
        {
            depth -= 1;
            if depth == 0 {
                args.push(cur.trim().to_string());
                return Ok((args, j + clen));
            }
        } else if ch == ',' && depth == 1 {
            args.push(cur.trim().to_string());
            cur.clear();
            j += clen;
            continue;
        } else if ch == '"' {
            let mut k = j + 1;
            while k < b.len() && b[k] != b'"' {
                k += if b[k] == b'\\' { 2 } else { 1 };
            }
            if k >= b.len() {
                bail!("unterminated string");
            }
            cur.push_str(&s[j..k + 1]);
            j = k + 1;
            continue;
        }
        cur.push(ch);
        j += clen;
    }
    bail!("unbalanced")
}

fn unwrap_arg(a: &str) -> String {
    let mut t = a.trim();
    if let Some(rest) = t.strip_prefix("in ") {
        t = rest.trim();
    }
    if let Some(c) = UNWRAP_RO.captures(t) {
        c[1].trim().to_string()
    } else {
        t.to_string()
    }
}

pub fn run(tree: &mut SourceTree, _ctx: &NativeCtx<'_>) -> Result<(i32, String)> {
    let results = tree.par_transform_cs(|_, orig| {
        if !orig.contains("Vector") && !orig.contains("Quaternion.Internal_") {
            return (None, (0, 0, 0, 0, 0, 0, false));
        }
        let mut vector = 0usize;
        let mut s = if orig.contains("Vector") {
            VEC.replace_all(orig, |caps: &regex::Captures| {
                let m0 = caps.get(0).unwrap();
                if orig[..m0.start()].ends_with("ref ")
                    || FIELD_ASSIGN_START.is_match(&orig[m0.end()..])
                {
                    return m0.as_str().to_string();
                }
                vector += 1;
                format!(
                    "{}.{}",
                    caps.get(1).map_or("", |m| m.as_str()),
                    caps.get(2).map_or("", |m| m.as_str())
                )
            })
            .into_owned()
        } else {
            orig.to_string()
        };

        let mut direct = 0usize;
        let mut euler_exact = 0usize;
        let mut euler_compat = 0usize;
        let mut axisangle = 0usize;
        let mut left = 0usize;
        let mut need_compat = false;

        let mut pos = 0usize;
        while pos <= s.len() {
            let Some(m) = Q_INTERNAL.captures_at(&s, pos) else {
                break;
            };
            let m0 = m.get(0).unwrap();
            let ms = m0.start();
            let me = m0.end();
            let name = m[1].to_string();
            let Ok((args, end)) = split_args(&s, me - 1) else {
                pos = me;
                continue;
            };

            let mut rep: Option<String> = None;
            if let Some(pub_name) = direct_map(&name) {
                let joined = args
                    .iter()
                    .map(|a| unwrap_arg(a))
                    .collect::<Vec<_>>()
                    .join(", ");
                rep = Some(format!("Quaternion.{pub_name}({joined})"));
                direct += 1;
            } else if name == "Internal_FromEulerRad" && args.len() == 1 {
                let v = unwrap_arg(&args[0]);
                if let Some(vm) = NEW_VEC3.captures(&v) {
                    if let Ok((comps, _)) = split_args(&format!("({})", &vm[1]), 0) {
                        let mut degs: Option<Vec<String>> = Some(Vec::new());
                        for c in &comps {
                            let ct = c.trim();
                            if let Some(km) = K_RE.captures(ct) {
                                let g = km.get(1).or_else(|| km.get(2)).unwrap().as_str().trim();
                                degs.as_mut().unwrap().push(g.to_string());
                            } else if ct == "0f" || ct == "0" {
                                degs.as_mut().unwrap().push("0f".to_string());
                            } else if CAST_PI.is_match(ct) {
                                degs.as_mut().unwrap().push("180f".to_string());
                            } else {
                                degs = None;
                                break;
                            }
                        }
                        if let Some(mut ds) = degs {
                            if ds.len() == 2 {
                                ds.push("0f".to_string());
                            }
                            if ds.len() == 3 {
                                rep = Some(format!("Quaternion.Euler({})", ds.join(", ")));
                                euler_exact += 1;
                            }
                        }
                    }
                }
                if rep.is_none() {
                    rep = Some(format!(
                        "Footlong.PortCompat.PortCompat.QuaternionFromEulerRad({v})"
                    ));
                    euler_compat += 1;
                    need_compat = true;
                }
            } else if name == "Internal_ToAxisAngleRad" && args.len() == 3 {
                rep = Some(format!(
                    "Footlong.PortCompat.PortCompat.QuaternionToAxisAngleRad({}, {}, {})",
                    unwrap_arg(&args[0]),
                    args[1],
                    args[2]
                ));
                axisangle += 1;
                need_compat = true;
            }

            if let Some(r) = rep {
                let rlen = r.len();
                s.replace_range(ms..end, &r);
                pos = ms + rlen;
            } else {
                left += 1;
                pos = me;
            }
        }

        let changed = (s != orig).then_some(s);
        (
            changed,
            (direct, euler_exact, euler_compat, axisangle, vector, left, need_compat),
        )
    });

    let (mut d, mut ee, mut ec, mut aa, mut v, mut l, mut need_compat) =
        (0, 0, 0, 0, 0, 0, false);
    for (_, (di, eei, eci, aai, vi, li, nc)) in results {
        d += di;
        ee += eei;
        ec += eci;
        aa += aai;
        v += vi;
        l += li;
        need_compat |= nc;
    }

    if need_compat {
        tree.set("Footlong/PortCompat/PortCompat.cs", COMPAT.to_string());
    }
    Ok((
        0,
        format!(
            "011: {{'direct': {d}, 'euler_exact': {ee}, 'euler_compat': {ec}, 'axisangle': {aa}, 'vector': {v}, 'left': {l}}}\n"
        ),
    ))
}
