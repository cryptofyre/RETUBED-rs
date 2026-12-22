use super::{fancy_subn, regex_subn};
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::Result;
use fancy_regex::Regex as FancyRegex;
use regex::Regex;
use std::sync::LazyLock;

static EMPTY: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r#"(?m)^[ \t]*if \(\(__Rewind\.Opaque<int>\("__undefined\(\)"\) & 1\) == 0\)\n[ \t]*\{\n[ \t]*\}\n"#,
    )
    .unwrap()
});
static RGCTX: LazyLock<FancyRegex> = LazyLock::new(|| {
    crate::lib_helpers::compile_fancy(
        r#"(?m)^[ \t]*if \(\(__Rewind\.Opaque<int>\("__undefined\(\)"\) & 1\) == 0\)\n[ \t]*\{\n[ \t]*long (\w+) = __Rewind\.Opaque<long>\("__rgctx\(\)"\);\n[ \t]*\}\n[ \t]*else\n[ \t]*\{\n[ \t]*long \1 = __Rewind\.Opaque<long>\("__rgctx\(\)"\);\n[ \t]*\}\n"#,
    )
    .unwrap()
});

pub fn run(tree: &mut SourceTree, _ctx: &NativeCtx<'_>) -> Result<(i32, String)> {
    let results = tree.par_transform_cs(|_rel, s| {
        if !s.contains("__undefined()\") & 1) == 0)") {
            return (None, (0usize, 0usize, 0usize, 0usize));
        }
        let (t1, b) = fancy_subn(&RGCTX, s, |_| String::new());
        let (t2, a) = regex_subn(&EMPTY, &t1, |_| String::new());
        let left = t2.matches("__undefined()\") & 1) == 0)").count();
        if a > 0 || b > 0 {
            (Some(t2), (a, b, 1usize, left))
        } else {
            (None, (0usize, 0usize, 0usize, left))
        }
    });

    let mut n1 = 0usize;
    let mut n2 = 0usize;
    let mut files = 0usize;
    let mut left = 0usize;
    for (_, (a, b, f, l)) in results {
        n1 += a;
        n2 += b;
        files += f;
        left += l;
    }

    Ok((
        0,
        format!(
            "114: rgctx init guards dropped: {n1} empty, {n2} rgctx-only, in {files} files; {left} left for hand repair\n"
        ),
    ))
}
