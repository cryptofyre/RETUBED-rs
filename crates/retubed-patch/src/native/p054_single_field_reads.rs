use super::{col_idx, diag_rel_path, NativeCtx};
use crate::lib_helpers::{block_end, compile_fancy};
use crate::vfs::SourceTree;
use anyhow::Result;
use regex::Regex;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::LazyLock;

const PRIM: &[&str] = &[
    "byte", "sbyte", "short", "ushort", "int", "uint", "long", "ulong", "float", "double", "nint",
    "nuint", "char",
];

static MSG: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"Cannot convert type '(?P<A>[^']+)' to '(?P<B>[^']+)'").unwrap());
static STRUCT_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?m)^(?P<i>\t+)(?:\[[^\n]*\][ \t]*)*(?:(?:public|private|internal|protected|readonly|unsafe|partial)\s+)*struct (?P<n>\w+)[^\n{]*\n(?P<i2>\t+)\{",
    )
    .unwrap()
});
static FIELD_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?m)^\t+(?:\[[^\n]*\][ \t]*)*(?:(?:public|private|internal|protected|readonly|volatile)\s+)+(?P<t>[\w.<>\[\],? ]+?) (?P<f>\w+)(?: = [^;\n]+)?;",
    )
    .unwrap()
});
static GENERICS_ALL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"<.*>").unwrap());
static STATIC_OR_CONST: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\bstatic\b|\bconst\b").unwrap());

fn one_field_structs(tree: &SourceTree) -> HashMap<String, (String, String)> {
    let mut res: HashMap<String, BTreeSet<(String, String)>> = HashMap::new();
    for rel in tree.cs_paths() {
        let Some(s) = tree.get(&rel) else { continue };
        if !s.contains("struct ") {
            continue;
        }
        for m in STRUCT_RE.captures_iter(s) {
            if &m["i"] != &m["i2"] {
                continue;
            }
            let m0 = m.get(0).unwrap();
            let name = m.name("n").unwrap().as_str();
            if let Ok(end) = block_end(s, m0.end() - 1) {
                let body = &s[m0.end()..end - 1];
                let mut depth = 0i32;
                let mut own = Vec::new();
                for line in body.split('\n') {
                    if depth == 0 {
                        own.push(line);
                    }
                    depth += line.matches('{').count() as i32 - line.matches('}').count() as i32;
                }
                let joined = own.join("\n");
                let mut fields = Vec::new();
                for fc in FIELD_RE.captures_iter(&joined) {
                    let fm = fc.get(0).unwrap();
                    let t_str = fc.name("t").unwrap().as_str().trim();
                    if !STATIC_OR_CONST.is_match(fm.as_str())
                        && !matches!(t_str, "static" | "const")
                    {
                        fields.push((
                            t_str.to_string(),
                            fc.name("f").unwrap().as_str().to_string(),
                        ));
                    }
                }
                if fields.len() == 1 {
                    res.entry(name.to_string())
                        .or_default()
                        .insert(fields.pop().unwrap());
                }
            }
        }
    }
    res.into_iter()
        .filter_map(|(k, mut v)| {
            if v.len() == 1 {
                v.pop_first().map(|pair| (k, pair))
            } else {
                None
            }
        })
        .collect()
}

pub fn run(tree: &mut SourceTree, ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let Some(gate) = ctx.gate.as_deref_mut() else {
        return Ok((0, "054: SKIPPED - needs unity/PortT3\n".into()));
    };
    let structs = one_field_structs(tree);
    let mut total = 0usize;

    for _rnd in 0..3 {
        let mut sites: BTreeMap<String, BTreeSet<(usize, usize, String, String, String)>> =
            BTreeMap::new();
        for (_asm, _rc, errs, _fb) in gate.run_pass(tree, "port054_gate")? {
            for (fnm, ln, col, code, msg) in errs {
                if code != "CS0030" {
                    continue;
                }
                let Some(m) = MSG.captures(&msg) else {
                    continue;
                };
                let b_ty = &m["B"];
                if !PRIM.contains(&b_ty) {
                    continue;
                }
                let stripped = GENERICS_ALL.replace_all(&m["A"], "");
                let sname = stripped.rsplit('.').next().unwrap_or(&stripped);
                let Some((ftype, fname)) = structs.get(sname) else {
                    continue;
                };
                if let Some(rel) = diag_rel_path(tree, &fnm) {
                    sites.entry(rel).or_default().insert((
                        ln,
                        col,
                        b_ty.to_string(),
                        ftype.clone(),
                        fname.clone(),
                    ));
                }
            }
        }
        let mut n = 0usize;
        for (rel, items) in sites {
            let Some(orig) = tree.get(&rel).map(str::to_string) else {
                continue;
            };
            let mut lines: Vec<String> = orig.split('\n').map(str::to_string).collect();
            let mut sorted: Vec<_> = items.into_iter().collect();
            sorted.sort_by(|a, b| (b.0, b.1).cmp(&(a.0, a.1)));
            for (ln, col, b_ty, ftype, fname) in sorted {
                if ln == 0 || ln > lines.len() {
                    continue;
                }
                let line = lines[ln - 1].clone();
                let Some(c) = col_idx(&line, col) else {
                    continue;
                };
                let pat = format!(
                    r"^\({}\)(?P<v>[\w@]+(?:\.[\w@]+)*)(?![\w.(\[])",
                    regex::escape(&b_ty)
                );
                let re = compile_fancy(&pat).unwrap();
                let Some(rest) = line.get(c..) else {
                    continue;
                };
                let Ok(Some(mm)) = re.captures(rest) else {
                    continue;
                };
                let m0 = mm.get(0).unwrap();
                let m_end = m0.end();
                let v = mm.name("v").unwrap().as_str();
                let new_expr = if ftype == "bool" {
                    format!("({v}.{fname} ? ({b_ty})1 : ({b_ty})0)")
                } else if ftype == "float" && b_ty != "float" && b_ty != "double" {
                    format!("({b_ty})(uint)BitConverter.SingleToInt32Bits({v}.{fname})")
                } else if ftype == "double" && b_ty != "float" && b_ty != "double" {
                    format!("({b_ty})BitConverter.DoubleToInt64Bits({v}.{fname})")
                } else {
                    format!("({b_ty}){v}.{fname}")
                };
                let mut nl = line;
                nl.replace_range(c..c + m_end, &new_expr);
                lines[ln - 1] = nl;
                n += 1;
            }
            tree.set(rel, lines.join("\n"));
        }
        total += n;
        if n == 0 {
            break;
        }
    }
    Ok((0, format!("054: one-field struct register reads {total}\n")))
}
