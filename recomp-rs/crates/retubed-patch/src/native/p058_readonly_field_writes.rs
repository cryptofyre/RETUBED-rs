use super::{col_idx, diag_rel_path, NativeCtx};
use crate::lib_helpers::block_end;
use crate::vfs::SourceTree;
use anyhow::Result;
use regex::Regex;
use std::collections::BTreeSet;
use std::sync::LazyLock;

static TYPE_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?m)^(?P<p>[ \t]*(?:\[[^\n]*\]\s*)*(?:(?:public|private|internal|protected|unsafe|partial)\s+)*)(?P<ro>readonly )?(?P<k>(?:partial )?(?:struct|class|record struct) )\w+").unwrap()
});
static FIELD_AT_COL: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(?:[\w@]+\.)*(?P<f>[\w@]+)").unwrap());

fn deread(orig: &str, name: &str) -> (String, usize) {
    let mut s = orig.to_string();
    let mut n = 0usize;
    let pat = format!(
        r"(?m)^(?P<p>[ \t]*(?:\[[^\n]*\]\s*)*(?:(?:public|private|internal|protected)\s+)*)readonly\s+(?P<t>[\w.<>\[\],? ]+?\s+{}\s*[;=])",
        regex::escape(name)
    );
    let re = crate::lib_helpers::compile_fancy(&pat).unwrap();
    loop {
        let Ok(Some(m)) = re.captures(&s) else {
            return (s, n);
        };
        let m0 = m.get(0).unwrap();
        let pos = m0.start();
        let rep = format!("{}{}", m.name("p").unwrap().as_str(), m.name("t").unwrap().as_str());
        s.replace_range(m0.start()..m0.end(), &rep);
        n += 1;

        let mut best: Option<(usize, usize)> = None;
        for t in TYPE_RE.captures_iter(&s[..pos]) {
            let tm0 = t.get(0).unwrap();
            let Some(rel_b) = s[tm0.end()..].find('{') else {
                continue;
            };
            let Ok(end) = block_end(&s, tm0.end() + rel_b) else {
                continue;
            };
            if tm0.start() < pos && pos < end {
                best = t.name("ro").map(|ro| (ro.start(), ro.end()));
                // Keep innermost matching type even if not readonly
                if best.is_none() {
                    best = Some((0, 0));
                }
            }
        }
        if let Some((rs, re_end)) = best {
            if re_end > rs {
                s.replace_range(rs..re_end, "");
            }
        }
    }
}

pub fn run(tree: &mut SourceTree, ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let Some(gate) = ctx.gate.as_deref_mut() else {
        return Ok((0, "058: SKIPPED - needs unity/PortT3\n".into()));
    };
    let mut total = 0usize;

    for _rnd in 0..3 {
        let mut names: BTreeSet<String> = BTreeSet::new();
        for (_asm, _rc, errs, _fb) in gate.run_pass(tree, "port058_gate")? {
            for (fnm, ln, col, code, _msg) in errs {
                if !matches!(code.as_str(), "CS0191" | "CS1648" | "CS1604") {
                    continue;
                }
                let Some(rel) = diag_rel_path(tree, &fnm) else {
                    continue;
                };
                let Some(text) = tree.get(&rel) else {
                    continue;
                };
                let Some(line) = text.split('\n').nth(ln.saturating_sub(1)) else {
                    continue;
                };
                let Some(c) = col_idx(line, col) else {
                    continue;
                };
                if let Some(rest) = line.get(c..) {
                    if let Some(m) = FIELD_AT_COL.captures(rest) {
                        names.insert(m["f"].to_string());
                    }
                }
            }
        }
        if names.is_empty() {
            break;
        }
        let name_list: Vec<String> = names.into_iter().collect();
        let results = tree.par_transform_cs(|_rel, orig| {
            if !orig.contains("readonly ") {
                return (None, 0usize);
            }
            let mut s = orig.to_string();
            let mut cnt = 0usize;
            for name in &name_list {
                if !s.contains(name.as_str()) {
                    continue;
                }
                let (ns, k) = deread(&s, name);
                s = ns;
                cnt += k;
            }
            if cnt > 0 {
                (Some(s), cnt)
            } else {
                (None, 0)
            }
        });
        let n: usize = results.iter().map(|(_, c)| *c).sum();
        total += n;
        if n == 0 {
            break;
        }
    }
    Ok((0, format!("058: readonly modifiers removed {total}\n")))
}
