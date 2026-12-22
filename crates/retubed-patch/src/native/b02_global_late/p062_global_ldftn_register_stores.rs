use super::regex_subn;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::Result;
use regex::Regex;
use std::sync::LazyLock;

static PAT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?m)^(?P<i>[ \t]*)(?P<v>[\w@]+) = \(nint\)__ldftn\((?P<f>[^()\n;]*)\);").unwrap()
});

pub fn run(tree: &mut SourceTree, _ctx: &NativeCtx<'_>) -> Result<(i32, String)> {
    let results = tree.par_transform_cs(|_rel, s| {
        if !s.contains("__ldftn(") {
            return (None, (0usize, 0usize));
        }
        let (t, k) = regex_subn(&PAT, s, |m| {
            format!(
                "{}{} = 0; // REPAIRED (port/REPAIRS.md #062): register held the address of {}",
                &m["i"], &m["v"], &m["f"]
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
        format!("062: __ldftn register stores -> 0: {n} in {files} files\n"),
    ))
}
