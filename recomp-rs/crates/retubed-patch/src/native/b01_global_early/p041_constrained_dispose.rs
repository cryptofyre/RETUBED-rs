use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::Result;
use regex::Regex;
use std::sync::LazyLock;

static PAT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\(\((?:System\.)?IDisposable\)([\w.@]+)/\*cast due to constrained\. prefix\*/\)\.Dispose\(\)")
        .unwrap()
});

pub fn run(tree: &mut SourceTree, _ctx: &NativeCtx<'_>) -> Result<(i32, String)> {
    let results = tree.par_transform_cs(|_, orig| {
        if !orig.contains("cast due to constrained. prefix") {
            return (None, 0usize);
        }
        let mut k = 0usize;
        let out = PAT
            .replace_all(orig, |c: &regex::Captures| {
                k += 1;
                format!("{}.Dispose()", &c[1])
            })
            .into_owned();
        let changed = (k > 0).then_some(out);
        (changed, k)
    });

    let n: usize = results.into_iter().map(|(_, k)| k).sum();
    Ok((0, format!("041: constrained Dispose calls un-boxed {n}\n")))
}
