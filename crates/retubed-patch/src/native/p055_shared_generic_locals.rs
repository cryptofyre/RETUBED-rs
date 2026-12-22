use super::{col_idx, diag_rel_path, qualify_global, NativeCtx};
use crate::vfs::SourceTree;
use anyhow::Result;
use regex::Regex;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;

const PREFIXES: &[&str] = &[
    "System",
    "Footlong",
    "UnityEngine",
    "Unity",
    "Habrador_Computational_Geometry",
    "TMPro",
    "FMOD",
    "FMODUnity",
    "I2",
    "DG",
    "Sirenix",
];

static MSG: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"Cannot convert type '(?P<A>[^']+)' to '(?P<B>[^']+)'").unwrap());
static CAST_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\((?P<cast>[^()]*(?:\([^()]*\))?[^()]*)\)").unwrap());
static VAR_ASSIGN: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?:(?P<decl>[\w.<>, ]+) )?(?P<v>[\w@]+) = $").unwrap());

pub fn run(tree: &mut SourceTree, ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let Some(gate) = ctx.gate.as_deref_mut() else {
        return Ok((0, "055: SKIPPED - needs unity/PortT3\n".into()));
    };
    let mut sites: BTreeMap<String, Vec<(usize, usize, String, String)>> = BTreeMap::new();
    for (_asm, _rc, errs, _fb) in gate.run_pass(tree, "port055_gate")? {
        for (fnm, ln, col, code, msg) in errs {
            if code != "CS0030" {
                continue;
            }
            let Some(m) = MSG.captures(&msg) else {
                continue;
            };
            let a = &m["A"];
            let b = &m["B"];
            if !b.contains("<object") || a.contains("Int32Enum") || a.starts_with('(') {
                continue;
            }
            if let Some(rel) = diag_rel_path(tree, &fnm) {
                sites
                    .entry(rel)
                    .or_default()
                    .push((ln, col, a.to_string(), b.to_string()));
            }
        }
    }

    let mut n = 0usize;
    for (rel, items) in sites {
        let Some(orig) = tree.get(&rel).map(str::to_string) else {
            continue;
        };
        let mut lines: Vec<String> = orig.split('\n').map(str::to_string).collect();
        let mut by_var: BTreeMap<String, Vec<(usize, usize, String, String, Option<String>)>> =
            BTreeMap::new();
        for (ln, col, a, _b) in items {
            if ln == 0 || ln > lines.len() {
                continue;
            }
            let line = &lines[ln - 1];
            let Some(c) = col_idx(line, col) else {
                continue;
            };
            let Some(rest) = line.get(c..) else {
                continue;
            };
            let Some(mm) = CAST_RE.captures(rest) else {
                continue;
            };
            let pre = &line[..c];
            let Some(vm) = VAR_ASSIGN.captures(pre) else {
                continue;
            };
            let var = vm["v"].to_string();
            let decl = vm.name("decl").map(|x| x.as_str().to_string());
            let cast = mm["cast"].to_string();
            by_var.entry(var).or_default().push((ln, c, a, cast, decl));
        }

        for (v, uses) in by_var {
            let reals: BTreeSet<&str> = uses.iter().map(|u| u.2.as_str()).collect();
            if reals.len() != 1 {
                continue;
            }
            let a_qual = qualify_global(reals.into_iter().next().unwrap(), PREFIXES);
            let cast = uses[0].3.clone();

            let mut decl_done = false;
            for (ln, c, _, _, decl_opt) in &uses {
                if let Some(decl) = decl_opt {
                    if decl.trim() == cast {
                        let line = &mut lines[ln - 1];
                        if let Some(k) = line[..*c].rfind(decl.as_str()) {
                            line.replace_range(k..k + decl.len(), &a_qual);
                            decl_done = true;
                        }
                    }
                }
            }
            if !decl_done {
                let pat = format!(
                    r"(?m)^(?P<pre>[ \t]*(?:(?:public|private|internal|protected)\s+)?){}(?P<post> {}\s*[;=])",
                    regex::escape(&cast),
                    regex::escape(&v)
                );
                let re = Regex::new(&pat).unwrap();
                let text = lines.join("\n");
                let mut replaced = false;
                let updated = re
                    .replace(&text, |m: &regex::Captures<'_>| {
                        replaced = true;
                        format!("{}{a_qual}{}", &m["pre"], &m["post"])
                    })
                    .into_owned();
                if !replaced {
                    continue;
                }
                lines = updated.split('\n').map(str::to_string).collect();
            }

            let mut sorted_uses = uses;
            sorted_uses.sort_by(|x, y| (y.0, y.1).cmp(&(x.0, x.1)));
            let needle = format!("({cast})");
            for (ln, c, _, _, _) in sorted_uses {
                if ln == 0 || ln > lines.len() {
                    continue;
                }
                let line = &mut lines[ln - 1];
                let from = c.saturating_sub(200);
                let mut safe_from = from;
                while safe_from > 0 && !line.is_char_boundary(safe_from) {
                    safe_from -= 1;
                }
                if let Some(rel_k) = line[safe_from..].find(&needle) {
                    let k = safe_from + rel_k;
                    line.replace_range(k..k + needle.len(), "");
                    n += 1;
                }
            }
        }
        tree.set(rel, lines.join("\n"));
    }
    Ok((
        0,
        format!("055: shared-generic variables re-typed, casts dropped {n}\n"),
    ))
}
