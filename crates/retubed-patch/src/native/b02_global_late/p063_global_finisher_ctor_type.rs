use super::regex_subn;
use crate::lib_helpers::resolve_spec;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::Result;
use regex::Regex;
use std::sync::LazyLock;

const ANCHOR_SPEC: &str =
    "A1:137:1:14:13:e43554d75c1482e4:e43554d75c1482e4522e4cdd:b98df8c87c5197f00decb951";

static CALL_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?m)^(?P<i>[ \t]*)(?P<v>[\w@]+) = new SortedBy\((?P<a>[^()\n]*)\);[^\n]*").unwrap()
});

pub fn run(tree: &mut SourceTree, _ctx: &NativeCtx<'_>) -> Result<(i32, String)> {
    let paths = tree.cs_paths();
    let mut n = 0usize;

    for rel in paths {
        let s = tree.get(&rel).unwrap().to_string();
        let Some(anc) = resolve_spec(&s, ANCHOR_SPEC)? else {
            continue;
        };
        if !s.contains(&anc) {
            continue;
        }
        let mut local_n = 0usize;
        let (t, _) = regex_subn(&CALL_RE, &s, |m| {
            let full = m.get(0).unwrap();
            let v = &m["v"];
            let decl_re = Regex::new(&format!(
                r"\b(?P<t>Sorted(?:Map|By)<[\w.]+>) {} = default;",
                regex::escape(v)
            ))
            .unwrap();
            let Some(last) = decl_re.captures_iter(&s[..full.start()]).last() else {
                return full.as_str().to_string();
            };
            local_n += 1;
            format!(
                "{}{v} = new {}({}); // REPAIRED (port/REPAIRS.md #063): inlined constructor of the declared finisher type",
                &m["i"], &last["t"], &m["a"]
            )
        });
        if t != s {
            tree.set(rel, t);
            n += local_n;
        }
    }

    Ok((0, format!("063: finisher constructors re-typed: {n}\n")))
}
