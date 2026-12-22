use super::regex_subn;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::Result;
use regex::Regex;
use std::sync::LazyLock;

static LINE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"(?m)^\t+__Rewind\.Effect\("__store8\(__frame\(\), 0L\)"\);\n"#).unwrap());

pub fn run(tree: &mut SourceTree, _ctx: &NativeCtx<'_>) -> Result<(i32, String)> {
    let results = tree.par_transform_cs(|_rel, s| {
        if !s.contains("__store8(__frame(), 0L)") {
            return (None, (0usize, 0usize));
        }
        let (t, k) = regex_subn(&LINE, s, |_| String::new());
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
        format!("084: stack-slot zero stores removed {n} in {files} files\n"),
    ))
}
