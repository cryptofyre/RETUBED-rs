use super::{col_idx, diag_rel_path, NativeCtx};
use crate::lib_helpers::block_end;
use crate::vfs::SourceTree;
use anyhow::Result;
use regex::Regex;
use std::collections::{BTreeMap, HashMap};
use std::sync::LazyLock;

const SINGLE: &[(&str, &str, &str)] = &[
    ("EntityManager", "m_EntityDataAccess", "ptr"),
    ("EntityArchetype", "Archetype", "ptr"),
    ("Parent", "Value", "Entity"),
    ("Child", "Value", "Entity"),
    ("EntityId", "m_Data", "int"),
];
const PAIRS: &[(&str, &str, &str)] = &[
    ("Entity", "Index", "Version"),
    ("Vector2Int", "x", "y"),
    ("int2", "x", "y"),
];
const FPAIRS: &[(&str, &str, &str)] = &[("Vector2", "x", "y"), ("float2", "x", "y")];

static CONV: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"Cannot convert type '(?P<src>[^']+)' to '(?P<dst>[^']+)'").unwrap());
static OPER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"Operator '(?P<op>[^']+)' cannot be applied to operands of type '(?P<a>[^']+)' and '(?P<b>[^']+)'").unwrap()
});
static GENERICS_ALL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"<.*>").unwrap());
static STRUCT_DECL: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\bstruct\s+(\w+)(?:<[^>\n]*>)?[^{\n]*\n?\s*\{").unwrap());
static FLD_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?m)^\t+(?:\[[^\n]*\]\s*)*(?:(?:public|private|internal|protected|readonly)\s+)*([\w.<>\[\]*?]+)\s+(\w+)\s*(?:=[^;]*)?;\s*$").unwrap()
});
static PAIR_A: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(?P<ind>[ \t]*)(?P<x>[\w.@\[\]]+)\.(?P<f1>\w+) = \((?:int|uint)\)(?P<e>[\w.@\[\]()]+);\s*$").unwrap()
});
static PAIR_C: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(?P<ind>[ \t]*)(?P<f1>\w+) = \((?:int|uint)\)(?P<e>[\w.@]+),\s*$").unwrap()
});
static NEW_HDR: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"new (\w+)\s*$").unwrap());

fn simple(t: &str) -> String {
    let stripped = GENERICS_ALL.replace_all(t, "");
    stripped
        .rsplit('.')
        .next()
        .unwrap_or(&stripped)
        .trim_end_matches('?')
        .to_string()
}

fn studio_single_fields(tree: &SourceTree) -> HashMap<String, (String, String)> {
    let mut out = HashMap::new();
    for rel in tree.cs_paths() {
        let Some(s) = tree.get(&rel) else { continue };
        for m in STRUCT_DECL.captures_iter(s) {
            let m0 = m.get(0).unwrap();
            let Some(rel_b) = s[m0.end() - 1..].find('{') else {
                continue;
            };
            let o = m0.end() - 1 + rel_b;
            let Ok(z) = block_end(s, o) else {
                continue;
            };
            let body = &s[o + 1..z - 1];
            let mut flat = String::new();
            let mut depth = 0i32;
            for ch in body.chars() {
                if ch == '{' {
                    depth += 1;
                } else if ch == '}' {
                    depth -= 1;
                } else if depth == 0 {
                    flat.push(ch);
                }
            }
            let mut fields = Vec::new();
            for fc in FLD_RE.captures_iter(&flat) {
                let ft = &fc[1];
                let fnm = &fc[2];
                if matches!(ft, "const" | "static" | "return" | "using" | "event") {
                    continue;
                }
                let sc_pat = format!(r"\b(?:static|const)\b[^\n]*\b{}\b", regex::escape(fnm));
                if Regex::new(&sc_pat).unwrap().is_match(&flat) {
                    continue;
                }
                fields.push((ft.to_string(), fnm.to_string()));
            }
            if fields.len() == 1 {
                let (ft, fnm) = fields.pop().unwrap();
                out.insert(m[1].to_string(), (fnm, ft));
            }
        }
    }
    out
}

fn only_at(line: &str, pat: &str, at: usize, f: impl Fn(&fancy_regex::Captures<'_>) -> String) -> (String, usize) {
    let re = crate::lib_helpers::compile_fancy(pat).unwrap();
    let mut pos = 0usize;
    while let Ok(Some(caps)) = re.captures_from_pos(line, pos) {
        let m = caps.get(0).unwrap();
        if m.start() <= at && at < m.end() {
            let mut out = line.to_string();
            out.replace_range(m.start()..m.end(), &f(&caps));
            return (out, 1);
        }
        pos = m.end().max(pos + 1);
    }
    (line.to_string(), 0)
}

fn rewrite_line(
    line_in: &str,
    src_t: &str,
    single: &HashMap<String, (String, String)>,
    col: usize,
) -> (String, usize) {
    let mut line = line_in.to_string();
    let mut n = 0usize;
    let info = single.get(src_t);
    let Some(at) = col_idx(&line, col) else {
        return (line, 0);
    };

    if let Some((fname, ftype)) = info {
        if ftype == "float" || ftype == "single" {
            let (nl, k) = only_at(
                &line,
                r"BitConverter\.Int32BitsToSingle\(\(int\)(\(?[\w.@]+\)?)\)",
                at,
                |c| format!("{}.{fname}", c.get(1).unwrap().as_str()),
            );
            line = nl;
            n += k;
        }
        if ftype == "double" {
            let (nl, k) = only_at(
                &line,
                r"BitConverter\.Int64BitsToDouble\(\(long\)(\(?[\w.@]+\)?)\)",
                at,
                |c| format!("{}.{fname}", c.get(1).unwrap().as_str()),
            );
            line = nl;
            n += k;
        }
        if ftype != "ptr" {
            let short = ftype.rsplit('.').next().unwrap_or(ftype);
            let pat = format!(
                r"\((?:[\w.]+\.)?{}\)((?:[\w.@]|\[[^\]\n]*\])+)",
                regex::escape(short)
            );
            let (nl, k) = only_at(&line, &pat, at, |c| {
                format!("{}.{fname}", c.get(1).unwrap().as_str())
            });
            line = nl;
            n += k;
        }
    }

    if let Some(&(_, f1, f2)) = FPAIRS.iter().find(|&&(t, _, _)| t == src_t) {
        let (nl, mut k) = only_at(
            &line,
            r"BitConverter\.Int32BitsToSingle\(\(int\)\(\(?(?:ulong|long)?\)?\(?([\w.@]+)\s*>>\s*32\)\)",
            at,
            |c| format!("{}.{f2}", c.get(1).unwrap().as_str()),
        );
        line = nl;
        n += k;
        if k == 0 {
            let (nl, kk) = only_at(
                &line,
                r"BitConverter\.Int32BitsToSingle\(([\w.@]+) >> 32\)",
                at,
                |c| format!("{}.{f2}", c.get(1).unwrap().as_str()),
            );
            line = nl;
            k = kk;
            n += kk;
        }
        if k == 0 {
            let (nl, kk) = only_at(
                &line,
                r"BitConverter\.Int32BitsToSingle\(\(int\)([\w.@]+)\)",
                at,
                |c| format!("{}.{f1}", c.get(1).unwrap().as_str()),
            );
            line = nl;
            k = kk;
            n += kk;
        }
        if k == 0 {
            let (nl, kk) = only_at(
                &line,
                r"(?<![\w.])([\w.@]+) >> 32\b",
                at,
                |c| format!("BitConverter.SingleToInt32Bits({}.{f2})", c.get(1).unwrap().as_str()),
            );
            line = nl;
            k = kk;
            n += kk;
        }
        if k == 0 {
            let (nl, kk) = only_at(
                &line,
                r"\((?:int|uint)\)([\w.@]+)(?![\w.(])",
                at,
                |c| format!("BitConverter.SingleToInt32Bits({}.{f1})", c.get(1).unwrap().as_str()),
            );
            line = nl;
            n += kk;
        }
        return (line, n);
    }

    if let Some(&(_, f1, f2)) = PAIRS.iter().find(|&&(t, _, _)| t == src_t) {
        let (nl, mut k) = only_at(
            &line,
            r"\(int\)\(\(?(?:ulong|long)?\)?\(?([\w.@]+)\s*>>\s*32\)",
            at,
            |c| format!("{}.{f2}", c.get(1).unwrap().as_str()),
        );
        line = nl;
        n += k;
        if k == 0 {
            let (nl, kk) = only_at(&line, r"(?<![\w.])([\w.@]+) >> 32\b", at, |c| {
                format!("{}.{f2}", c.get(1).unwrap().as_str())
            });
            line = nl;
            k = kk;
            n += kk;
        }
        if k == 0 {
            let (nl, kk) = only_at(&line, r"\((?:int|uint)\)([\w.@]+)(?![\w.(])", at, |c| {
                format!("{}.{f1}", c.get(1).unwrap().as_str())
            });
            line = nl;
            n += kk;
        }
    }

    if let Some((fname, ftype)) = info {
        if ftype == "ptr" {
            let (nl, k) = only_at(&line, r"\(nint\)((?:[\w.@]|\(\))+)", at, |c| {
                format!("(nint){}.{fname}", c.get(1).unwrap().as_str())
            });
            line = nl;
            n += k;
        }
        if matches!(
            ftype.as_str(),
            "int" | "uint" | "long" | "ulong" | "short" | "ushort" | "byte"
        ) {
            let (nl, k) = only_at(&line, r"\((?:int|uint|long|ulong)\)((?:[\w.@])+)(?![\w.(])", at, |c| {
                format!("{}.{fname}", c.get(1).unwrap().as_str())
            });
            line = nl;
            n += k;
        }
    }
    (line, n)
}

fn fold_pairs(
    lines: &mut Vec<String>,
    i: usize,
    src_t: &str,
    single: &HashMap<String, (String, String)>,
) -> usize {
    if i >= lines.len() {
        return 0;
    }
    if let Some(a) = PAIR_A.captures(&lines[i]) {
        if i + 1 < lines.len() {
            let b_pat = format!(
                r"^[ \t]*{}\.(?P<f2>\w+) = \(?(?:\((?:int|uint)\))?\(?{}\s*>>\s*32\)?\)?;\s*$",
                regex::escape(&a["x"]),
                regex::escape(&a["e"])
            );
            if let Some(b) = Regex::new(&b_pat).unwrap().captures(&lines[i + 1]) {
                let pair = (&a["f1"], &b["f2"]);
                if let Some(&(tgt, _, _)) = PAIRS.iter().find(|&&(_, p1, p2)| (p1, p2) == pair) {
                    let rhs = if src_t == tgt {
                        Some(a["e"].to_string())
                    } else {
                        single.get(src_t).and_then(|(fnm, ft)| {
                            (simple(ft) == tgt).then(|| format!("{}.{fnm}", &a["e"]))
                        })
                    };
                    if let Some(r) = rhs {
                        lines[i] = format!(
                            "{}{} = {r}; // REPAIRED (port/REPAIRS.md #029): {tgt} held in one register",
                            &a["ind"], &a["x"]
                        );
                        lines.remove(i + 1);
                        return 1;
                    }
                }
            }
        }
    }
    if let Some(c) = PAIR_C.captures(&lines[i]) {
        if i + 1 < lines.len() {
            let d_pat = format!(
                r"^[ \t]*(?P<f2>\w+) = \(?(?:\((?:int|uint)\))?{}\s*>>\s*32\)?\s*$",
                regex::escape(&c["e"])
            );
            if let Some(d) = Regex::new(&d_pat).unwrap().captures(&lines[i + 1]) {
                let pair = (&c["f1"], &d["f2"]);
                if let Some(&(tgt, _, _)) = PAIRS.iter().find(|&&(_, p1, p2)| (p1, p2) == pair) {
                    let mut j = i as isize - 1;
                    while j >= 0 && lines[j as usize].trim() == "{" {
                        j -= 1;
                    }
                    if j >= 0 {
                        if let Some(hdr) = NEW_HDR.captures(&lines[j as usize]) {
                            if &hdr[1] == tgt
                                && i + 2 < lines.len()
                                && lines[i + 2].trim().starts_with('}')
                            {
                                let rhs = if src_t == tgt {
                                    Some(c["e"].to_string())
                                } else {
                                    single.get(src_t).and_then(|(fnm, ft)| {
                                        (simple(ft) == tgt).then(|| format!("{}.{fnm}", &c["e"]))
                                    })
                                };
                                if let Some(r) = rhs {
                                    let close = &lines[i + 2].trim()[1..];
                                    let prefix = &lines[j as usize][..hdr.get(0).unwrap().start()];
                                    lines[j as usize] = format!("{prefix}{r}{close}");
                                    lines.drain((j as usize + 1)..(i + 3));
                                    return 1;
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    0
}

pub fn run(tree: &mut SourceTree, ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let Some(gate) = ctx.gate.as_deref_mut() else {
        return Ok((0, "029: SKIPPED - needs unity/PortT3\n".into()));
    };
    let mut single: HashMap<String, (String, String)> = SINGLE
        .iter()
        .map(|&(k, f, t)| (k.to_string(), (f.to_string(), t.to_string())))
        .collect();
    single.extend(studio_single_fields(tree));

    let mut total = 0usize;
    let mut log = String::new();
    for rnd in 1..=4 {
        let mut res: BTreeMap<String, BTreeMap<usize, Vec<(&str, String, Option<String>, usize)>>> =
            BTreeMap::new();
        for (_asm, _rc, errs, _fb) in gate.run_pass(tree, "port029_gate")? {
            for (f, ln, col, code, msg) in errs {
                let Some(rel) = diag_rel_path(tree, &f) else {
                    continue;
                };
                if code == "CS0030" {
                    if let Some(m) = CONV.captures(&msg) {
                        res.entry(rel).or_default().entry(ln).or_default().push((
                            "conv",
                            simple(&m["src"]),
                            Some(simple(&m["dst"])),
                            col,
                        ));
                    }
                } else if code == "CS0019" {
                    if let Some(m) = OPER.captures(&msg) {
                        if &m["op"] == ">>" || &m["op"] == ">>>" {
                            res.entry(rel).or_default().entry(ln).or_default().push((
                                "shr",
                                simple(&m["a"]),
                                None,
                                col,
                            ));
                        }
                    }
                }
            }
        }

        let mut changed = 0usize;
        for (rel, lines_map) in res {
            let Some(orig) = tree.get(&rel).map(str::to_string) else {
                continue;
            };
            let mut lines: Vec<String> = orig.split('\n').map(str::to_string).collect();
            let mut lns: Vec<usize> = lines_map.keys().copied().collect();
            lns.sort_by(|a, b| b.cmp(a));
            for ln in lns {
                if ln == 0 {
                    continue;
                }
                let i = ln - 1;
                if i >= lines.len() {
                    continue;
                }
                for (kind, src_t, dst_t, col) in &lines_map[&ln] {
                    if *kind == "conv" && matches!(dst_t.as_deref(), Some("int" | "uint")) {
                        let mut k = fold_pairs(&mut lines, i, src_t, &single);
                        if k == 0 && i > 0 {
                            k = fold_pairs(&mut lines, i - 1, src_t, &single);
                        }
                        if k > 0 {
                            changed += k;
                            break;
                        }
                    }
                    if *kind == "shr" {
                        let k = if i > 0 {
                            fold_pairs(&mut lines, i - 1, src_t, &single)
                        } else {
                            0
                        };
                        if k > 0 {
                            changed += k;
                            break;
                        }
                        let (new_l, k2) = rewrite_line(&lines[i], src_t, &single, *col);
                        if k2 > 0 {
                            lines[i] = new_l;
                            changed += k2;
                            break;
                        }
                    }
                    if *kind == "conv" {
                        let (new_l, k) = rewrite_line(&lines[i], src_t, &single, *col);
                        if k > 0 {
                            lines[i] = new_l;
                            changed += k;
                            break;
                        }
                    }
                }
            }
            tree.set(rel, lines.join("\n"));
        }
        total += changed;
        log.push_str(&format!("029: round {rnd}: {changed}\n"));
        if changed == 0 {
            break;
        }
    }
    log.push_str(&format!("029: register-struct sites rewritten {total}\n"));
    Ok((0, log))
}
