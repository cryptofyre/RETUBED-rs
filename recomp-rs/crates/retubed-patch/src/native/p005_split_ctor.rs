use super::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::Result;
use fancy_regex::Regex as FancyRegex;
use regex::Regex;
use std::sync::LazyLock;

static BASE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?m)^[ \t]*(?:base|\(\((?:MonoBehaviour|object)\)this\))\.\.ctor\(\);[ \t]*\n")
        .unwrap()
});
static SPLIT: LazyLock<FancyRegex> = LazyLock::new(|| {
    crate::lib_helpers::compile_fancy(
        r"(?P<T>[\w.]+(?:<[^;=()]*>)?) (?P<v>\w+) = \((?P=T)\)FormatterServices\.GetUninitializedObject\(typeof\((?P=T)\)\);\n[ \t]*(?P=v)\.\.ctor\((?P<args>[^;]*)\);",
    )
    .unwrap()
});
static REST: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?m)^.*\.\.ctor\(.*$").unwrap());

pub fn run(tree: &mut SourceTree, _ctx: &NativeCtx<'_>) -> Result<(i32, String)> {
    let results = tree.par_transform_cs(|rel, s| {
        if !s.contains("..ctor(") {
            return (None, (0usize, 0usize, Vec::new()));
        }
        let mut a = 0usize;
        let t = BASE
            .replace_all(s, |_: &regex::Captures<'_>| {
                a += 1;
                ""
            })
            .into_owned();

        let mut b = 0usize;
        let mut out = String::new();
        let mut last = 0usize;
        let mut pos = 0usize;
        while let Ok(Some(caps)) = SPLIT.captures_from_pos(&t, pos) {
            let m = caps.get(0).unwrap();
            let ty = caps.name("T").unwrap().as_str();
            let v = caps.name("v").unwrap().as_str();
            let args = caps.name("args").unwrap().as_str();
            out.push_str(&t[last..m.start()]);
            out.push_str(&format!("{ty} {v} = new {ty}({args});"));
            last = m.end();
            pos = m.end().max(pos + 1);
            b += 1;
        }
        let final_s = if b > 0 {
            out.push_str(&t[last..]);
            out
        } else {
            t
        };

        let mut rest = Vec::new();
        for m in REST.find_iter(&final_s) {
            let line = final_s[..m.start()].bytes().filter(|&x| x == b'\n').count() + 1;
            let trimmed: String = m.as_str().trim().chars().take(100).collect();
            rest.push(format!("{rel}:{line}  {trimmed}"));
        }

        if a > 0 || b > 0 {
            (Some(final_s), (a, b, rest))
        } else {
            (None, (0, 0, rest))
        }
    });

    let mut nb = 0usize;
    let mut ns = 0usize;
    let mut rest = Vec::new();
    for (_, (a, b, r)) in results {
        nb += a;
        ns += b;
        rest.extend(r);
    }

    let mut log = format!(
        "005: base..ctor removed {nb}, split new folded {ns}, left for hand repair {}\n",
        rest.len()
    );
    for r in rest {
        log.push_str(&format!("    {r}\n"));
    }
    Ok((0, log))
}
