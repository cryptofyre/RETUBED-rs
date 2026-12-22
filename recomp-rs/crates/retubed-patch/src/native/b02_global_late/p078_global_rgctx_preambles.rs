use crate::lib_helpers::block_end;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::Result;
use regex::Regex;
use std::sync::LazyLock;

static HEAD: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r#"(?m)^[ \t]*if \(__Rewind\.Opaque<long>\("__rgctx\(\)"\) [=!]= 0L(?: \|\| __Rewind\.Opaque<long>\("__rgctx\(\)"\) [=!]= 0L)?\)\s*\{"#,
    )
    .unwrap()
});
static LEAF: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"long \w+ = __Rewind\.Opaque<long>\("__rgctx\(\)"\);"#).unwrap());
static COND: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r#"if \(__Rewind\.Opaque<long>\("__rgctx\(\)"\) [=!]= 0L(?: \|\| __Rewind\.Opaque<long>\("__rgctx\(\)"\) [=!]= 0L)?\)"#,
    )
    .unwrap()
});
static ELSE_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\s*else\s*\{").unwrap());
static FULL_REST: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[\s{}]*(?:else[\s{}]*)*$").unwrap());

fn construct_end(s: &str, open_brace: usize) -> Result<usize> {
    let mut end = block_end(s, open_brace)?;
    while let Some(rest) = ELSE_RE.find(&s[end..]) {
        end = block_end(s, end + rest.end() - 1)?;
    }
    Ok(end)
}

pub fn run(tree: &mut SourceTree, _ctx: &NativeCtx<'_>) -> Result<(i32, String)> {
    let results = tree.par_transform_cs(|_rel, s| -> (Option<String>, Result<(usize, usize)>) {
        if !s.contains("__rgctx()") {
            return (None, Ok((0, 0)));
        }
        let mut out = s.to_string();
        let mut pos = 0usize;
        let mut n = 0usize;
        while let Some(m) = HEAD.find_at(&out, pos) {
            let start = out[..m.start()].rfind('\n').map_or(0, |i| i + 1);
            let mut end = match construct_end(&out, m.end() - 1) {
                Ok(e) => e,
                Err(err) => return (None, Err(err)),
            };
            let body = &out[m.start()..end];
            let no_leaf = LEAF.replace_all(body, "");
            let rest = COND.replace_all(&no_leaf, "");
            if FULL_REST.is_match(&rest) {
                if out[end..].starts_with('\n') {
                    end += 1;
                }
                out.replace_range(start..end, "");
                n += 1;
                pos = start;
            } else {
                pos = m.end();
            }
        }
        if out != s {
            (Some(out), Ok((n, 1)))
        } else {
            (None, Ok((0, 0)))
        }
    });

    let mut n = 0usize;
    let mut files = 0usize;
    for (_, res) in results {
        let (k, f) = res?;
        n += k;
        files += f;
    }

    Ok((
        0,
        format!("078: runtime-generic-context preambles removed {n} in {files} files\n"),
    ))
}
