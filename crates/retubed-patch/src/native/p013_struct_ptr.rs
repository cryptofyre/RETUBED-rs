use super::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::Result;
use regex::Regex;
use std::sync::LazyLock;

static PAT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\(\((?P<T>[\w.]+)\*\)\(nint\)(?P<e>(?:this\.)?[A-Za-z_]\w*(?:\.\w+|\[\w+\])*)\)->")
        .unwrap()
});

const NUM: &str = r"(?:long|ulong|nint|nuint|int|uint|IntPtr|UIntPtr|void\*|byte\*|\w+\*)";

pub fn run(tree: &mut SourceTree, _ctx: &NativeCtx<'_>) -> Result<(i32, String)> {
    let results = tree.par_transform_cs(|_rel, s| {
        if !s.contains("*)(nint)") {
            return (None, (0usize, 0usize));
        }
        let mut rewritten = 0usize;
        let mut kept = 0usize;
        let next = PAT
            .replace_all(s, |c: &regex::Captures<'_>| {
                let expr = &c["e"];
                let without_this = expr.strip_prefix("this.").unwrap_or(expr);
                let root = without_this
                    .split('.')
                    .next()
                    .unwrap_or(without_this)
                    .split('[')
                    .next()
                    .unwrap_or(without_this);
                let decl_re =
                    Regex::new(&format!(r"\b{NUM}\s+{}\b", regex::escape(root))).unwrap();
                if decl_re.is_match(s) {
                    kept += 1;
                    c[0].to_string()
                } else {
                    rewritten += 1;
                    format!("{expr}.")
                }
            })
            .into_owned();
        if next != s {
            (Some(next), (rewritten, kept))
        } else {
            (None, (rewritten, kept))
        }
    });

    let mut tot_rw = 0usize;
    let mut tot_kept = 0usize;
    for (_, (a, b)) in results {
        tot_rw += a;
        tot_kept += b;
    }

    Ok((
        0,
        format!("013: {{'rewritten': {tot_rw}, 'kept': {tot_kept}}}\n"),
    ))
}
