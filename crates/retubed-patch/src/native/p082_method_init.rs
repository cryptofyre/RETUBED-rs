use super::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::Result;
use fancy_regex::Regex as FancyRegex;
use regex::Regex;
use std::sync::LazyLock;

static GUARD: LazyLock<FancyRegex> = LazyLock::new(|| {
    crate::lib_helpers::compile_fancy(
        r#"(?m)^(?P<ind>\t+)if \(__Rewind\.Opaque<byte>\("__load1\((?P<a>\d+)L\)"\) == 0\)\n(?P=ind)\{\n(?P=ind)\t__Rewind\.Effect\("__store1\((?P=a)L, 1\)"\);\n(?P=ind)\}\n"#,
    )
    .unwrap()
});
static LOAD: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"__Rewind\.Opaque<byte>\("__load1\(\d{9,}L\)"\)"#).unwrap());
static STORE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"(?m)^\t+__Rewind\.Effect\("__store1\(\d{9,}L, 1\)"\);\n"#).unwrap());

const LOAD_REP: &str =
    "(byte)1 /* REPAIRED (port/REPAIRS.md #082): an IL2CPP method-initialized flag */";

pub fn run(tree: &mut SourceTree, _ctx: &NativeCtx<'_>) -> Result<(i32, String)> {
    let results = tree.par_transform_cs(|_rel, s| {
        if !s.contains("__load1(") && !s.contains("__store1(") {
            return (None, (0usize, false));
        }

        let mut k1 = 0usize;
        let mut out = String::new();
        let mut last = 0usize;
        let mut pos = 0usize;
        while let Ok(Some(m)) = GUARD.find_from_pos(s, pos) {
            out.push_str(&s[last..m.start()]);
            last = m.end();
            pos = m.end().max(pos + 1);
            k1 += 1;
        }
        let after_g = if k1 > 0 {
            out.push_str(&s[last..]);
            out
        } else {
            s.to_string()
        };

        let mut k2 = 0usize;
        let after_st = STORE
            .replace_all(&after_g, |_: &regex::Captures<'_>| {
                k2 += 1;
                ""
            })
            .into_owned();

        let mut k3 = 0usize;
        let final_s = LOAD
            .replace_all(&after_st, |_: &regex::Captures<'_>| {
                k3 += 1;
                LOAD_REP
            })
            .into_owned();

        let tot = k1 + k2 + k3;
        if tot > 0 {
            (Some(final_s), (tot, true))
        } else {
            (None, (0, false))
        }
    });

    let mut total = 0usize;
    let mut files = 0usize;
    for (_, (n, ch)) in results {
        total += n;
        if ch {
            files += 1;
        }
    }
    Ok((
        0,
        format!("082: IL2CPP method-initialization flags removed {total} in {files} files\n"),
    ))
}
