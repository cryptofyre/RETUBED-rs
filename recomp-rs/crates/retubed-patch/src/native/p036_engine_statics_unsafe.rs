use super::{diag_rel_path, NativeCtx};
use crate::lib_helpers::block_end;
use crate::vfs::SourceTree;
use anyhow::Result;
use regex::Regex;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;

const CALLS: &[(&str, &str)] = &[
    ("Matrix4x4.Internal_TRS", "Matrix4x4.TRS"),
    ("Vector3.Internal_Slerp", "Vector3.Slerp"),
    ("Vector3.Internal_RotateTowards", "Vector3.RotateTowards"),
    ("Vector3.Internal_SlerpUnclamped", "Vector3.SlerpUnclamped"),
];

static NON_WORD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\W").unwrap());
static REF_VEC: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\bref Vector([23])\.(zero|one|up|down|left|right|forward|back)Vector\b").unwrap()
});
static VAL_VEC: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\bVector([23])\.(zero|one|up|down|left|right|forward|back|positiveInfinity|negativeInfinity)Vector\b").unwrap()
});
static SIG: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?m)^(?P<ind>\t+)(?:\[[^\n]*\][ \t]*)*(?P<mods>(?:(?:public|private|protected|internal|static|override|virtual|abstract|sealed|extern|async|new|readonly)\s+)*)(?P<rest>[\w<>\[\],.? ]+?\s+\w+\s*(?:<[^>\n]*>)?\s*\([^\n]*\)|\w+\s*\([^\n]*\)|[\w<>\[\],.? ]+\s+\w+)\s*(?:where [^\n]*)?\n(?P<ind2>\t+)\{",
    )
    .unwrap()
});

fn is_control_kw(rest: &str) -> bool {
    let first = rest.split(|c: char| !c.is_alphanumeric() && c != '_').next().unwrap_or("");
    matches!(
        first,
        "while" | "if" | "for" | "foreach" | "switch" | "using" | "lock" | "catch" | "fixed"
            | "return" | "else" | "do" | "try" | "unsafe"
    )
}

fn drop_in_modifiers(s: &str, open_paren: usize) -> Option<(String, usize)> {
    let b = s.as_bytes();
    let mut depth = 0i32;
    let mut i = open_paren;
    let mut out = String::new();
    let mut arg_start = true;
    while i < b.len() {
        let ch = s[i..].chars().next()?;
        let clen = ch.len_utf8();
        if matches!(ch, '(' | '[' | '{') {
            depth += 1;
        } else if matches!(ch, ')' | ']' | '}') {
            depth -= 1;
            if depth == 0 {
                out.push(ch);
                return Some((out, i + clen));
            }
        }
        if depth == 1 && arg_start && s[i..].starts_with("in ") {
            i += 3;
            arg_start = false;
            continue;
        }
        if !ch.is_whitespace() {
            arg_start = depth == 1 && (ch == '(' || ch == ',');
        } else if depth == 1 && out.ends_with(',') {
            arg_start = true;
        }
        out.push(ch);
        i += clen;
    }
    None
}

pub fn run(tree: &mut SourceTree, ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let results = tree.par_transform_cs(|rel, orig| {
        if !orig.contains("Vector") && !orig.contains("Internal_") {
            return (None, (0usize, 0usize));
        }
        let asm = rel.split('/').next().unwrap_or("");
        let cls = format!(
            "global::Footlong.PortCompat.PortRaw_{}",
            NON_WORD.replace_all(asm, "_")
        );
        let mut s = orig.to_string();
        let mut statics = 0usize;
        let mut internal_calls = 0usize;

        s = REF_VEC
            .replace_all(&s, |c: &regex::Captures<'_>| {
                statics += 1;
                format!("ref {cls}.Vector{}_{}", &c[1], &c[2])
            })
            .into_owned();
        s = VAL_VEC
            .replace_all(&s, |c: &regex::Captures<'_>| {
                statics += 1;
                format!("Vector{}.{}", &c[1], &c[2])
            })
            .into_owned();

        for &(old, new_name) in CALLS {
            let needle = format!("{old}(");
            while let Some(i) = s.find(&needle) {
                let Some((args, end)) = drop_in_modifiers(&s, i + old.len()) else {
                    break;
                };
                s.replace_range(i..end, &format!("{new_name}{args}"));
                internal_calls += 1;
            }
        }

        if s != orig {
            (Some(s), (statics, internal_calls))
        } else {
            (None, (statics, internal_calls))
        }
    });

    let mut statics = 0usize;
    let mut internal_calls = 0usize;
    for (_, (a, b)) in results {
        statics += a;
        internal_calls += b;
    }

    let mut unsafe_added = 0usize;
    if let Some(gate) = ctx.gate.as_deref_mut() {
        let mut sites: BTreeMap<String, BTreeSet<usize>> = BTreeMap::new();
        for (_asm, _rc, errs, _fb) in gate.run_pass(tree, "port036_gate")? {
            for (fnm, ln, _col, code, _msg) in errs {
                if code == "CS0214" {
                    if let Some(rel) = diag_rel_path(tree, &fnm) {
                        sites.entry(rel).or_default().insert(ln);
                    }
                }
            }
        }
        for (rel, lns) in sites {
            let Some(mut s) = tree.get(&rel).map(str::to_string) else {
                continue;
            };
            let mut line_off = vec![0usize];
            for (k, b) in s.bytes().enumerate() {
                if b == b'\n' {
                    line_off.push(k + 1);
                }
            }
            let mut spans: Vec<(usize, usize)> = Vec::new();
            for c in SIG.captures_iter(&s) {
                if &c["ind"] != &c["ind2"] || is_control_kw(&c["rest"]) {
                    continue;
                }
                let m = c.get(0).unwrap();
                if let Ok(z) = block_end(&s, m.end() - 1) {
                    spans.push((m.start(), z));
                }
            }
            let mut targets: BTreeSet<usize> = BTreeSet::new();
            for ln in lns {
                if ln == 0 || ln - 1 >= line_off.len() {
                    continue;
                }
                let p = line_off[ln - 1];
                if let Some((st, _)) = spans
                    .iter()
                    .filter(|&&(st, z)| st <= p && p < z)
                    .max_by_key(|&&(st, _)| st)
                {
                    targets.insert(*st);
                }
            }
            let mut sorted: Vec<usize> = targets.into_iter().collect();
            sorted.sort_by(|a, b| b.cmp(a));
            for st in sorted {
                if let Some(c) = SIG.captures_at(&s, st) {
                    if c.get(0).unwrap().start() == st
                        && &c["ind"] == &c["ind2"]
                        && !is_control_kw(&c["rest"])
                    {
                        let mods_m = c.name("mods").unwrap();
                        if mods_m.as_str().split_whitespace().any(|w| w == "unsafe") {
                            continue;
                        }
                        let ins = mods_m.end();
                        s.insert_str(ins, "unsafe ");
                        unsafe_added += 1;
                    }
                }
            }
            tree.set(rel, s);
        }
    }

    Ok((
        0,
        format!(
            "036: {{'statics': {statics}, 'internal_calls': {internal_calls}, 'unsafe': {unsafe_added}}}\n"
        ),
    ))
}
