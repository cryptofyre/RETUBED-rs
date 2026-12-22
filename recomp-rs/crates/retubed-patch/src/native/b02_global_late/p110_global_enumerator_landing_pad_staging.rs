use super::{fancy_subn, regex_subn};
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::Result;
use fancy_regex::Regex as FancyRegex;
use regex::Regex;
use std::sync::LazyLock;

static STAGE: LazyLock<FancyRegex> = LazyLock::new(|| {
    crate::lib_helpers::compile_fancy(
        r#"(?m)^[ \t]*global::Footlong\.PortCompat\.PortRaw_\w+\.Of\(ref (\w+)\)\._list = null;\n[ \t]*global::Footlong\.PortCompat\.PortRaw_\w+\.Of\(ref \1\)\._index = \(int\)__Rewind\.Opaque<long>\("__frame\(\)"\);\n[ \t]*global::Footlong\.PortCompat\.PortRaw_\w+\.Of\(ref \1\)\._version = \(int\)\(\(ulong\)__Rewind\.Opaque<long>\("__frame\(\)"\) >> 32\);\n"#,
    )
    .unwrap()
});
static CATCH: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(\w+) = \(Exception\)\(object\)\(global::Footlong\.PortCompat\.PortRaw_\w+\.Of\(ref (\w+)\)\._list = \(List<[\w.<>]+>\)\(object\)(\w+)\);",
    )
    .unwrap()
});

pub fn run(tree: &mut SourceTree, _ctx: &NativeCtx<'_>) -> Result<(i32, String)> {
    let results = tree.par_transform_cs(|_rel, s| {
        if !s.contains("__Rewind.Opaque<long>(\"__frame()\")")
            && !s.contains("(Exception)(object)(global::")
        {
            return (None, (0usize, 0usize, 0usize));
        }
        let (t1, a) = fancy_subn(&STAGE, s, |_| String::new());
        let (t2, b) = regex_subn(&CATCH, &t1, |m| {
            format!("{} = {}; // REPAIRED (port/REPAIRS.md #110)", &m[1], &m[3])
        });
        if a > 0 || b > 0 {
            (Some(t2), (a, b, 1usize))
        } else {
            (None, (0usize, 0usize, 0usize))
        }
    });

    let mut n1 = 0usize;
    let mut n2 = 0usize;
    let mut files = 0usize;
    for (_, (a, b, f)) in results {
        n1 += a;
        n2 += b;
        files += f;
    }

    Ok((
        0,
        format!("110: enumerator landing-pad staging dropped {n1}, handlers {n2} in {files} files\n"),
    ))
}
