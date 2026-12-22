use super::{diag_rel_path, NativeCtx};
use crate::lib_helpers::block_end;
use crate::vfs::SourceTree;
use anyhow::Result;
use fancy_regex::Regex as FancyRegex;
use regex::Regex;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;

const TAG: &str = "REPAIRED (port/REPAIRS.md #032)";

static NOISE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^\s*(?:__Rewind\.(?:Note|Effect)\(.*\);|(?:long|ulong|int|byte|uint) \w+(?: = .*)?;|\w+ = .*__Rewind\.Opaque.*;|if \(.*__Rewind\.Opaque.*\)|if \(\(\w+ & 1\) == 0\)|else|\{|\}|)\s*$").unwrap()
});
static CTOR: LazyLock<FancyRegex> = LazyLock::new(|| {
    crate::lib_helpers::compile_fancy(r"(?m)^(?P<ind>\t+)public (?P<name>\w+)\((?P<params>[^)]*)\)\n(?P=ind)\{").unwrap()
});
static FIELD: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?m)^\t+(?:(?:public|private|internal|readonly)\s+)+(?P<type>[\w.<>\[\]]+)\s+(?P<name>\w+);").unwrap()
});
static PADDING: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?m)^[ \t]*[\w.@]+\.padding = [^;\n]+;[^\n]*\n").unwrap());
static PARENS: LazyLock<FancyRegex> = LazyLock::new(|| {
    crate::lib_helpers::compile_fancy(r"\((?P<x>[\w.@]+|\d+(?:\.\d+)?f?) (?P<op><=|>=|<|>|==|!=|\*|/|\+|-) (?P<y>[\w@]+)\)\.(?P<f>[A-Za-z_]\w*)\b(?!\()").unwrap()
});

pub fn run(tree: &mut SourceTree, ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let results = tree.par_transform_cs(|_rel, orig| {
        if !orig.contains("shared")
            && !orig.contains("Klass value used as data")
            && !orig.contains("WriteInstanceFieldData")
            && !orig.contains(".padding = ")
        {
            return (None, (0usize, 0usize));
        }
        let mut s = orig.to_string();
        let mut ctors = 0usize;
        let mut padding = 0usize;

        if s.contains("shared")
            || s.contains("Klass value used as data")
            || s.contains("WriteInstanceFieldData")
        {
            let fields: Vec<String> = FIELD
                .captures_iter(&s)
                .map(|c| c["name"].to_string())
                .collect();
            let mut matches = Vec::new();
            let mut pos = 0usize;
            while let Ok(Some(c)) = CTOR.captures_from_pos(&s, pos) {
                let m0 = c.get(0).unwrap();
                matches.push((
                    m0.start(),
                    m0.end(),
                    c.name("ind").unwrap().as_str().to_string(),
                    c.name("params").unwrap().as_str().to_string(),
                ));
                pos = m0.end().max(pos + 1);
            }
            for (_ms, me, ind_base, raw_params) in matches.into_iter().rev() {
                let o = me - 1;
                let Ok(z) = block_end(&s, o) else {
                    continue;
                };
                let body = &s[o + 1..z - 1];
                if !body.contains("__Rewind.Note")
                    || !body.split('\n').all(|l| NOISE.is_match(l))
                {
                    continue;
                }
                let params: Vec<String> = raw_params
                    .split(',')
                    .map(str::trim)
                    .filter(|p| !p.is_empty())
                    .filter_map(|p| p.split_whitespace().last().map(str::to_string))
                    .collect();
                let norm = |n: &str| n.to_lowercase().trim_start_matches('_').to_string();
                let mut mapping = Vec::new();
                let mut ok = true;
                for p in &params {
                    let cands: Vec<&String> = fields.iter().filter(|fl| norm(fl) == norm(p)).collect();
                    if cands.len() != 1 {
                        ok = false;
                        break;
                    }
                    mapping.push((cands[0].clone(), p.clone()));
                }
                if !ok || mapping.is_empty() {
                    continue;
                }
                let ind = format!("{ind_base}\t");
                let mut new_body = format!(
                    "\n{ind}// {TAG}: fully-shared generic constructor rebuilt (stores its parameters)\n"
                );
                for (fl, p) in mapping {
                    new_body.push_str(&format!("{ind}this.{fl} = {p};\n"));
                }
                new_body.push_str(&ind_base);
                s.replace_range(o + 1..z - 1, &new_body);
                ctors += 1;
            }
        }

        if s.contains(".padding = ") {
            let next = PADDING
                .replace_all(&s, |_: &regex::Captures<'_>| {
                    padding += 1;
                    ""
                })
                .into_owned();
            s = next;
        }

        if s != orig {
            (Some(s), (ctors, padding))
        } else {
            (None, (ctors, padding))
        }
    });

    let mut ctors = 0usize;
    let mut padding = 0usize;
    for (_, (a, b)) in results {
        ctors += a;
        padding += b;
    }

    let mut parens = 0usize;
    if let Some(gate) = ctx.gate.as_deref_mut() {
        let mut sites: BTreeMap<String, BTreeSet<usize>> = BTreeMap::new();
        for (_asm, _rc, errs, _fb) in gate.run_pass(tree, "port032_gate")? {
            for (fnm, ln, _col, code, _msg) in errs {
                if code == "CS0019" {
                    if let Some(rel) = diag_rel_path(tree, &fnm) {
                        sites.entry(rel).or_default().insert(ln);
                    }
                }
            }
        }
        for (rel, lns) in sites {
            let Some(orig) = tree.get(&rel).map(str::to_string) else {
                continue;
            };
            let mut lines: Vec<String> = orig.split('\n').map(str::to_string).collect();
            for ln in lns {
                if ln == 0 || ln > lines.len() {
                    continue;
                }
                let line = &lines[ln - 1];
                let mut out = String::new();
                let mut last = 0usize;
                let mut pos = 0usize;
                let mut n = 0usize;
                while let Ok(Some(c)) = PARENS.captures_from_pos(line, pos) {
                    let m = c.get(0).unwrap();
                    out.push_str(&line[last..m.start()]);
                    out.push_str(&format!(
                        "{} {} {}.{}",
                        c.name("x").unwrap().as_str(),
                        c.name("op").unwrap().as_str(),
                        c.name("y").unwrap().as_str(),
                        c.name("f").unwrap().as_str()
                    ));
                    last = m.end();
                    pos = m.end().max(pos + 1);
                    n += 1;
                }
                if n > 0 {
                    out.push_str(&line[last..]);
                    lines[ln - 1] = out;
                    parens += n;
                }
            }
            tree.set(rel, lines.join("\n"));
        }
    }

    Ok((
        0,
        format!("032: {{'ctors': {ctors}, 'padding': {padding}, 'parens': {parens}}}\n"),
    ))
}
