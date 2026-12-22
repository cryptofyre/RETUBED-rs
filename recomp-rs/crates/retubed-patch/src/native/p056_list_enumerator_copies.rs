use super::{diag_rel_path, qualify_global, NativeCtx};
use crate::vfs::SourceTree;
use anyhow::Result;
use regex::Regex;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;

const TAG: &str = "// REPAIRED (port/REPAIRS.md #056)";
const PREFIXES: &[&str] = &[
    "System",
    "Footlong",
    "UnityEngine",
    "Unity",
    "Habrador_Computational_Geometry",
];

static VAR_DECL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?m)^(?P<i>[ \t]*)[\w.]+<object(?:, object)*>(?:\.\w+)*\.Enumerator (?P<v>\w+) = \([\w.]+<object(?:, object)*>(?:\.\w+)*\.Enumerator\)(?P<e>[^;\n]+\.GetEnumerator\(\));").unwrap()
});
static DSTORE_LINE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^[ \t]*global::Footlong\.PortCompat\.PortRaw_\w+\.Of\(ref (?P<D>[\w@.]+)\)\.(?P<f>_list|_index|_version|_current) = (?P<val>[^;\n]+);[ \t]*\n").unwrap()
});
static DSTORE_ANY: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?m)^[ \t]*global::Footlong\.PortCompat\.PortRaw_\w+\.Of\(ref (?P<D>[\w@.]+)\)\.(?P<f>_list|_index|_version|_current) = (?P<val>[^;\n]+);[ \t]*\n").unwrap()
});
static CAST_STRIP: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\((?:List<object>|object)\)(?:\(object\))?").unwrap());
static SRC_OF_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^global::Footlong\.PortCompat\.PortRaw_\w+\.Of\(ref (?P<S>[\w@.]+)\)\._\w+$").unwrap()
});
static SRC_CUR_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^([\w@.]+)\.Current$").unwrap());
static IDENT_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[\w@]+$").unwrap());
static IMPL_CONV: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"Cannot implicitly convert type '(?P<A>[^']+)' to '(?P<B>[^']+)'").unwrap());
static LHS_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[ \t]*([\w@.]+) = ").unwrap());
static SIX_LINES: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(?:[ \t]*[^\n]*\n){0,6}$").unwrap());

fn source_of(val: &str, lines_text: &str) -> Option<String> {
    let trimmed = CAST_STRIP.replace(val.trim(), "");
    if let Some(m) = SRC_OF_RE.captures(&trimmed) {
        return Some(m["S"].to_string());
    }
    if let Some(m) = SRC_CUR_RE.captures(&trimmed) {
        return Some(m[1].to_string());
    }
    if IDENT_RE.is_match(&trimmed) && !lines_text.is_empty() {
        let pat = format!(
            r"(?m)^[ \t]*[\w.<>, ]+ {} = (?P<rhs>[^;\n]+);",
            regex::escape(&trimmed)
        );
        if let Some(t) = Regex::new(&pat).unwrap().captures(lines_text) {
            return source_of(&t["rhs"], "");
        }
    }
    None
}

fn floor_char(s: &str, mut idx: usize) -> usize {
    if idx >= s.len() {
        return s.len();
    }
    while idx > 0 && !s.is_char_boundary(idx) {
        idx -= 1;
    }
    idx
}

fn fold_file(s: &str) -> (String, usize, usize) {
    let mut out = s.to_string();
    let mut pos = 0usize;
    let mut folds = 0usize;
    let mut scratch = 0usize;

    loop {
        let m_opt = out.get(pos..).and_then(|sub| DSTORE_ANY.captures(sub).map(|c| {
            let m0 = c.get(0).unwrap();
            (pos + m0.start(), pos + m0.end(), c["D"].to_string())
        }));
        let Some((start, m_end, d_var)) = m_opt else {
            break;
        };

        let mut i = start;
        let mut stores: Vec<(usize, usize, String, String)> = Vec::new();
        let mut window_end = start;
        for _ in 0..12 {
            let sub = match out.get(i..) {
                Some(x) => x,
                None => break,
            };
            if let Some(mm) = DSTORE_LINE.captures(sub) {
                let m0 = mm.get(0).unwrap();
                if &mm["D"] == d_var {
                    stores.push((
                        i + m0.start(),
                        i + m0.end(),
                        mm["f"].to_string(),
                        mm["val"].to_string(),
                    ));
                    i += m0.end();
                    window_end = i;
                    continue;
                }
            }
            match sub.find('\n') {
                Some(nl) => i += nl + 1,
                None => break,
            }
        }

        let fields: BTreeSet<&str> = stores.iter().map(|x| x.2.as_str()).collect();
        if fields.len() != 4
            || !fields.contains("_list")
            || !fields.contains("_index")
            || !fields.contains("_version")
            || !fields.contains("_current")
        {
            pos = m_end;
            continue;
        }

        let before_start = floor_char(&out, start.saturating_sub(1500));
        let before = &out[before_start..start];
        let mut srcs: BTreeSet<String> = BTreeSet::new();
        for (_, _, _, val) in &stores {
            if let Some(src) = source_of(val, before) {
                srcs.insert(src);
            }
        }
        if srcs.len() != 1 {
            pos = m_end;
            continue;
        }
        let s_var = srcs.into_iter().next().unwrap();
        let mut rhs = s_var.clone();

        let sm_pat = format!(
            r"(?m)^(?P<i>[ \t]*){} = \((?P<cast>[\w.<>, ]*<object[\w.<>, ]*)\)(?P<expr>[^;\n]+);[ \t]*\n",
            regex::escape(&s_var)
        );
        let sm_re = Regex::new(&sm_pat).unwrap();
        let mut cut: Option<(usize, usize)> = None;
        if let Some(last) = sm_re.captures_iter(before).last() {
            let lm0 = last.get(0).unwrap();
            let between = &before[lm0.end()..];
            if SIX_LINES.is_match(between) {
                rhs = last["expr"].to_string();
                cut = Some((before_start + lm0.start(), before_start + lm0.end()));
                scratch += 1;
            }
        }

        let ind_len = out[start..]
            .bytes()
            .take_while(|&b| b == b' ' || b == b'\t')
            .count();
        let ind = out[start..start + ind_len].to_string();
        let mut new_lines = out[start..window_end].to_string();
        for (a, b, _, _) in stores.iter().rev() {
            new_lines.replace_range(a - start..b - start, "");
        }
        let rep = format!("{ind}{d_var} = {rhs}; {TAG}\n{new_lines}");
        out.replace_range(start..window_end, &rep);
        if let Some((cs, ce)) = cut {
            out.replace_range(cs..ce, "");
        }
        folds += 1;
        pos = 0;
    }

    (out, folds, scratch)
}

pub fn run(tree: &mut SourceTree, ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let results = tree.par_transform_cs(|_rel, orig| {
        if !orig.contains(".GetEnumerator()") && !orig.contains("._version = ") {
            return (None, (0usize, 0usize, 0usize));
        }
        let mut var_cnt = 0usize;
        let s2 = VAR_DECL
            .replace_all(orig, |c: &regex::Captures<'_>| {
                var_cnt += 1;
                format!("{}var {} = {}; {TAG}", &c["i"], &c["v"], &c["e"])
            })
            .into_owned();
        if !s2.contains("._version = ") {
            return if var_cnt > 0 {
                (Some(s2), (var_cnt, 0, 0))
            } else {
                (None, (0, 0, 0))
            };
        }
        let (t, folds, scratch) = fold_file(&s2);
        if t != orig {
            (Some(t), (var_cnt, folds, scratch))
        } else {
            (None, (var_cnt, folds, scratch))
        }
    });

    let mut var_tot = 0usize;
    let mut folds_tot = 0usize;
    let mut scratch_tot = 0usize;
    for (_, (v, f, sc)) in results {
        var_tot += v;
        folds_tot += f;
        scratch_tot += sc;
    }

    let mut retyped = 0usize;
    if let Some(gate) = ctx.gate.as_deref_mut() {
        let mut sites: BTreeMap<String, Vec<(usize, String, String)>> = BTreeMap::new();
        for (_asm, _rc, errs, _fb) in gate.run_pass(tree, "port056_gate")? {
            for (fnm, ln, _col, code, msg) in errs {
                if code != "CS0029" {
                    continue;
                }
                let Some(m) = IMPL_CONV.captures(&msg) else {
                    continue;
                };
                if !m["B"].contains("<object") {
                    continue;
                }
                if let Some(rel) = diag_rel_path(tree, &fnm) {
                    sites
                        .entry(rel)
                        .or_default()
                        .push((ln, m["A"].to_string(), m["B"].to_string()));
                }
            }
        }
        for (rel, items) in sites {
            let Some(orig) = tree.get(&rel).map(str::to_string) else {
                continue;
            };
            let mut lines: Vec<String> = orig.split('\n').map(str::to_string).collect();
            for (ln, a, b) in items {
                if ln == 0 || ln > lines.len() {
                    continue;
                }
                let line = &lines[ln - 1];
                if !line.contains(TAG) {
                    continue;
                }
                let Some(lm) = LHS_RE.captures(line) else {
                    continue;
                };
                let d_name = lm[1].rsplit('.').next().unwrap_or(&lm[1]).to_string();
                let b_src = b.replace("System.Collections.Generic.", "");
                let a_src = qualify_global(&a, PREFIXES);
                let text = lines.join("\n");
                let pat = format!(
                    r"(?m)^(?P<p>[ \t]*(?:(?:public|private|internal|protected)\s+)?){}(?P<q> {}\s*[;=])",
                    regex::escape(&b_src),
                    regex::escape(&d_name)
                );
                let re = Regex::new(&pat).unwrap();
                let mut did = false;
                let updated = re
                    .replace(&text, |mm: &regex::Captures<'_>| {
                        did = true;
                        format!("{}{a_src}{}", &mm["p"], &mm["q"])
                    })
                    .into_owned();
                if did {
                    retyped += 1;
                    lines = updated.split('\n').map(str::to_string).collect();
                }
            }
            tree.set(rel, lines.join("\n"));
        }
    }

    let mut stats = format!("'folds': {folds_tot}, 'scratch': {scratch_tot}, 'retyped': {retyped}");
    if var_tot > 0 {
        stats.push_str(&format!(", 'var': {var_tot}"));
    }
    Ok((0, format!("056: {{{stats}}}\n")))
}
