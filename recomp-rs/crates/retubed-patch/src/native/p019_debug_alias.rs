use super::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::Result;
use fancy_regex::Regex as FancyRegex;
use regex::Regex;
use std::sync::LazyLock;

const ALIAS: &str = "using Debug = UnityEngine.Debug;";

static USE: LazyLock<FancyRegex> =
    LazyLock::new(|| crate::lib_helpers::compile_fancy(r"(?<![\w.])Debug\s*\.").unwrap());
static TOP_USING: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?m)^using [\w.]+;\n").unwrap());

pub fn run(tree: &mut SourceTree, _ctx: &NativeCtx<'_>) -> Result<(i32, String)> {
    let results = tree.par_transform_cs(|_rel, s| {
        if s.contains(ALIAS)
            || !s.contains("using System.Diagnostics;\n")
            || !s.contains("using UnityEngine;\n")
            || !USE.is_match(s).unwrap_or(false)
        {
            return (None, false);
        }
        let mut last_end = None;
        for m in TOP_USING.find_iter(s) {
            let prefix = s[..m.start()].trim();
            if !prefix.is_empty() && !s[..m.start()].trim_end().ends_with(';') {
                break;
            }
            last_end = Some(m.end());
        }
        let Some(pos) = last_end else {
            return (None, false);
        };
        let mut out = String::with_capacity(s.len() + ALIAS.len() + 1);
        out.push_str(&s[..pos]);
        out.push_str(ALIAS);
        out.push('\n');
        out.push_str(&s[pos..]);
        (Some(out), true)
    });

    let count = results.iter().filter(|(_, ch)| *ch).count();
    Ok((0, format!("019: Debug alias added to {count} files\n")))
}
