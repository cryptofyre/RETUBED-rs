use super::{col_idx, diag_rel_path, NativeCtx};
use crate::lib_helpers::read_text_lf;
use crate::vfs::SourceTree;
use anyhow::Result;
use regex::Regex;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;

const TYPES: &[&str] = &[
    "NativeArray",
    "NativeArray.Enumerator",
    "NativeSlice",
    "NativeSlice.Enumerator",
    "RaycastHit",
    "Ray",
    "CombineInstance",
    "EntityId",
    "JobHandle",
    "SphericalHarmonicsL2",
    "List",
    "List.Enumerator",
    "HashSet.Enumerator",
    "Dictionary.Enumerator",
    "Dictionary.KeyCollection.Enumerator",
    "RenderTargetIdentifier",
    "RenderTextureDescriptor",
    "Color32",
    "ParticleSystem.MinMaxCurve",
    "KeyValuePair",
    "Nullable",
    "InternedString",
    "TMP_LinkInfo",
];
const CLASS_TYPES: &[&str] = &["List"];
const READONLY_REF: &[&str] = &[
    "CS8330", "CS8329", "CS0192", "CS0199", "CS1605", "CS8331", "CS1657", "CS0206", "CS1510",
];

static NON_WORD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\W").unwrap());
static GENERICS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"<[^<>]*>").unwrap());
static MSG_0122: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"'(?P<sym>[^']+)' is inaccessible due to its protection level").unwrap());
static MSG_1061: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"'(?P<type>[^']+)' does not contain a definition for '(?P<member>\w+)'").unwrap());
static WRITE_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^\s*(?:=(?:[^=]|$)|\+=|-=|\*=|/=|\|=|&=|\^=|<<=|>>=|\+\+|--)").unwrap()
});
static OFREF: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(global::Footlong\.PortCompat\.PortRaw_\w+)\.Of\(ref ").unwrap());
static MEMBER_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\.(\w+)").unwrap());

fn class_name(asm: &str) -> String {
    format!("PortRaw_{}", NON_WORD.replace_all(asm, "_"))
}

fn cls_for(asm: &str) -> String {
    format!("global::Footlong.PortCompat.{}", class_name(asm))
}

fn strip_generics(sym: &str) -> String {
    let mut cur = sym.to_string();
    loop {
        let next = GENERICS.replace_all(&cur, "").into_owned();
        if next == cur {
            return cur;
        }
        cur = next;
    }
}

fn receiver_start(line: &str, dot: usize) -> usize {
    let s = receiver_start_inner(line, dot);
    if s >= 8 && line.get(s - 8..s) == Some("global::") {
        s - 8
    } else {
        s
    }
}

fn receiver_start_inner(line: &str, dot: usize) -> usize {
    let b = line.as_bytes();
    if dot == 0 {
        return 0;
    }
    let mut i = dot as isize - 1;
    while i >= 0 {
        let c = b[i as usize] as char;
        if c.is_ascii_alphanumeric() || c == '_' || c == '@' {
            while i >= 0 {
                let cc = b[i as usize] as char;
                if cc.is_ascii_alphanumeric() || cc == '_' || cc == '@' {
                    i -= 1;
                } else {
                    break;
                }
            }
            if i >= 0 && b[i as usize] == b'.' {
                i -= 1;
                continue;
            }
            return (i + 1) as usize;
        }
        if c == ')' || c == ']' {
            let close = c as u8;
            let open = if c == ')' { b'(' } else { b'[' };
            let mut depth = 0i32;
            while i >= 0 {
                let cb = b[i as usize];
                if cb == close {
                    depth += 1;
                } else if cb == open {
                    depth -= 1;
                    if depth == 0 {
                        break;
                    }
                }
                i -= 1;
            }
            let mut j = i - 1;
            if j >= 0 && b[j as usize] == b'>' {
                let mut d = 0i32;
                while j >= 0 {
                    if b[j as usize] == b'>' {
                        d += 1;
                    } else if b[j as usize] == b'<' {
                        d -= 1;
                        if d == 0 {
                            break;
                        }
                    }
                    j -= 1;
                }
                j -= 1;
            }
            if j >= 0 {
                let jc = b[j as usize] as char;
                if jc.is_ascii_alphanumeric() || jc == '_' || jc == '@' || jc == ']' {
                    i = j;
                    continue;
                }
            }
            return i.max(0) as usize;
        }
        return (i + 1) as usize;
    }
    0
}

fn is_write(line: &str, end: usize) -> bool {
    line.get(end..).map_or(false, |r| WRITE_RE.is_match(r))
}

fn fix_readonly(tree: &mut SourceTree, ro: &BTreeMap<String, BTreeSet<(usize, usize)>>) -> usize {
    let mut n = 0usize;
    for (rel, items) in ro {
        let Some(orig) = tree.get(rel).map(str::to_string) else {
            continue;
        };
        let mut lines: Vec<String> = orig.split('\n').map(str::to_string).collect();
        let mut touched = false;
        let mut sorted: Vec<(usize, usize)> = items.iter().copied().collect();
        sorted.sort_by(|a, b| b.cmp(a));
        for (ln, col) in sorted {
            if ln == 0 || ln > lines.len() {
                continue;
            }
            let mut line = lines[ln - 1].clone();
            let Some(ci) = col_idx(&line, col) else {
                continue;
            };
            let ms: Vec<_> = OFREF.captures_iter(&line).collect();
            for caps in ms.into_iter().rev() {
                let m0 = caps.get(0).unwrap();
                let a = m0.end();
                let b = line.as_bytes();
                let mut depth = 1i32;
                let mut i = a;
                while i < b.len() && depth > 0 {
                    if b[i] == b'(' {
                        depth += 1;
                    } else if b[i] == b')' {
                        depth -= 1;
                    }
                    i += 1;
                }
                if !(m0.start() <= ci && ci <= i) {
                    continue;
                }
                if i == 0 || i - 1 < a {
                    continue;
                }
                let arg = line[a..i - 1].to_string();
                let Some(rest) = line.get(i..) else {
                    break;
                };
                let Some(mm) = MEMBER_RE.captures(rest) else {
                    break;
                };
                if is_write(&line, i + mm.get(0).unwrap().end()) {
                    break;
                }
                let prefix = caps[1].to_string();
                let rep = format!("{prefix}.Get({arg})");
                line.replace_range(m0.start()..i, &rep);
                n += 1;
                touched = true;
                break;
            }
            lines[ln - 1] = line;
        }
        if touched {
            tree.set(rel.clone(), lines.join("\n"));
        }
    }
    n
}

pub fn run(tree: &mut SourceTree, ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let Some(gate) = ctx.gate.as_deref_mut() else {
        return Ok((
            0,
            "028: SKIPPED - needs the Unity T3 project (unity/PortT3) for compiler-guided rewriting\n".into(),
        ));
    };

    let tpl_path = ctx.patches_dir.join("028_portraw_template.cs.txt");
    let tpl = read_text_lf(&tpl_path)?;
    let extra_path = ctx.patches_dir.join("028_portraw_footlong.cs.txt");
    let extra = read_text_lf(&extra_path)?;

    let existing_asms: BTreeSet<String> = tree
        .cs_paths()
        .into_iter()
        .filter_map(|p| p.split('/').next().map(str::to_string))
        .collect();
    let order: Vec<String> = gate.order().to_vec();
    for asm in &order {
        if existing_asms.contains(asm) && asm != "Assembly-CSharp" {
            let rel = format!("{asm}/Footlong/PortCompat/PortRaw.cs");
            tree.set(rel, tpl.replace("__CLASS__", &class_name(asm)));
            if asm == "Footlong" {
                let rel_fl = "Footlong/Footlong/PortCompat/PortRawFootlong.cs".to_string();
                tree.set(rel_fl, extra.replace("__CLASS__", &class_name(asm)));
            }
        }
    }

    let awr_res = tree.par_transform_cs(|_rel, s| {
        if s.contains(".AddWithResize(") {
            let cnt = s.matches(".AddWithResize(").count();
            (Some(s.replace(".AddWithResize(", ".Add(")), cnt)
        } else {
            (None, 0)
        }
    });
    let n_awr: usize = awr_res.iter().map(|(_, c)| *c).sum();
    let mut log = format!("028: List.AddWithResize -> Add: {n_awr}\n");

    let mut total = 0usize;
    for rnd in 1..=7 {
        let pass = gate.run_pass(tree, "port028_gate")?;
        let mut res: BTreeMap<String, Vec<(usize, usize, String, String, bool)>> = BTreeMap::new();
        let mut ro: BTreeMap<String, BTreeSet<(usize, usize)>> = BTreeMap::new();
        for (asm, _rc, errs, _fb) in pass {
            for (f, ln, col, code, msg) in errs {
                let Some(rel) = diag_rel_path(tree, &f) else {
                    continue;
                };
                if READONLY_REF.contains(&code.as_str()) {
                    ro.entry(rel).or_default().insert((ln, col));
                    continue;
                }
                let (mut tname, member) = if code == "CS1061" {
                    let Some(m) = MSG_1061.captures(&msg) else {
                        continue;
                    };
                    (strip_generics(&m["type"]), m["member"].to_string())
                } else if code == "CS0122" {
                    let Some(m) = MSG_0122.captures(&msg) else {
                        continue;
                    };
                    let sym = strip_generics(&m["sym"]);
                    let Some((t, mb)) = sym.rsplit_once('.') else {
                        continue;
                    };
                    (t.to_string(), mb.to_string())
                } else {
                    continue;
                };
                if tname.ends_with('?') {
                    tname = "Nullable".to_string();
                }
                if !TYPES.contains(&tname.as_str()) {
                    continue;
                }
                let is_cls = CLASS_TYPES.contains(&tname.as_str());
                res.entry(rel)
                    .or_default()
                    .push((ln, col, member, asm.clone(), is_cls));
            }
        }

        let mut changed = fix_readonly(tree, &ro);
        for (rel, sites) in res {
            let Some(orig) = tree.get(&rel).map(str::to_string) else {
                continue;
            };
            let mut lines: Vec<String> = orig.split('\n').map(str::to_string).collect();
            let mut by_line: BTreeMap<usize, BTreeSet<(usize, String, String, bool)>> =
                BTreeMap::new();
            for (ln, col, member, asm, is_cls) in sites {
                by_line
                    .entry(ln)
                    .or_default()
                    .insert((col, member, asm, is_cls));
            }
            for (ln, items) in by_line {
                if ln == 0 || ln > lines.len() {
                    continue;
                }
                let mut line = lines[ln - 1].clone();
                let mut taken: Vec<(usize, usize)> = Vec::new();
                let mut sorted: Vec<_> = items.into_iter().collect();
                sorted.sort_by(|a, b| b.cmp(a));
                for (col, member, asm, is_cls) in sorted {
                    let Some(mi) = col_idx(&line, col) else {
                        continue;
                    };
                    if line.get(mi..mi + member.len()) != Some(member.as_str())
                        || mi < 1
                        || line.as_bytes()[mi - 1] != b'.'
                    {
                        continue;
                    }
                    let start = receiver_start(&line, mi - 1);
                    let end = mi + member.len();
                    if taken.iter().any(|&(a, b)| !(end <= a || start >= b)) {
                        continue;
                    }
                    let recv = line[start..mi - 1].to_string();
                    if recv.trim().is_empty() {
                        continue;
                    }
                    let c = cls_for(&asm);
                    let new_expr = if is_cls {
                        format!("{c}.Of({recv}).{member}")
                    } else {
                        let byval = recv.trim_end().ends_with(')');
                        if byval && is_write(&line, end) {
                            continue;
                        }
                        if byval {
                            format!("{c}.Get({recv}).{member}")
                        } else {
                            format!("{c}.Of(ref {recv}).{member}")
                        }
                    };
                    let delta = new_expr.len() as isize - (end - start) as isize;
                    line.replace_range(start..end, &new_expr);
                    for (a, b) in &mut taken {
                        if *a >= end {
                            *a = (*a as isize + delta) as usize;
                            *b = (*b as isize + delta) as usize;
                        }
                    }
                    taken.push((start, start + new_expr.len()));
                    changed += 1;
                }
                lines[ln - 1] = line;
            }
            tree.set(rel, lines.join("\n"));
        }

        total += changed;
        log.push_str(&format!("028: round {rnd}: {changed} accesses rewritten\n"));
        if changed == 0 {
            break;
        }
    }
    log.push_str(&format!("028: engine-struct private field accesses rewritten {total}\n"));
    Ok((0, log))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn statics_compile_and_write_re_matches() {
        let _ = &*NON_WORD;
        let _ = &*GENERICS;
        let _ = &*MSG_0122;
        let _ = &*MSG_1061;
        let _ = &*WRITE_RE;
        let _ = &*OFREF;
        let _ = &*MEMBER_RE;

        assert!(WRITE_RE.is_match(" = 1"));
        assert!(WRITE_RE.is_match(" += 1"));
        assert!(WRITE_RE.is_match("++"));
        assert!(WRITE_RE.is_match(" ="));
        assert!(!WRITE_RE.is_match(" == 1"));
        assert!(!WRITE_RE.is_match(" != 1"));
    }
}
