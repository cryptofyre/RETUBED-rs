use super::regex_subn;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::Result;
use regex::Regex;
use std::sync::LazyLock;

static PAT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"(?m)^([ \t]*)__Rewind\.Effect\("__load[1248]\(\d+L\)"\);[ \t]*$"#).unwrap());

pub fn run(tree: &mut SourceTree, _ctx: &NativeCtx<'_>) -> Result<(i32, String)> {
    let results = tree.par_transform_cs(|_rel, s| {
        if !s.contains("__Rewind.Effect(\"__load") {
            return (None, (0usize, 0usize));
        }
        let (t, k) = regex_subn(&PAT, s, |m| {
            format!(
                "{}// (unused class-initialization read dropped: port/REPAIRS.md #107)",
                &m[1]
            )
        });
        if k > 0 {
            (Some(t), (k, 1usize))
        } else {
            (None, (0usize, 0usize))
        }
    });

    let mut n = 0usize;
    let mut files = 0usize;
    for (_, (k, f)) in results {
        n += k;
        files += f;
    }

    Ok((
        0,
        format!("107: unused absolute loads dropped: {n} in {files} files\n"),
    ))
}
