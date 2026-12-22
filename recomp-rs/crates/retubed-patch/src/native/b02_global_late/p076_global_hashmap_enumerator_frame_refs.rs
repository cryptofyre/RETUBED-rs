use super::regex_subn;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::Result;
use regex::Regex;
use std::sync::LazyLock;

static PAT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r#"MoveNextSearch\(ref \*\(int\*\)\(__Rewind\.Opaque<long>\("__frame\(\)"\) \| 0xCL\), ref (?P<e>[A-Za-z0-9_]+)\.m_Enumerator\.m_NextIndex, out \*\(int\*\)\(__Rewind\.Opaque<long>\("__frame\(\)"\) \| 8L\)\)"#,
    )
    .unwrap()
});

pub fn run(tree: &mut SourceTree, _ctx: &NativeCtx<'_>) -> Result<(i32, String)> {
    let results = tree.par_transform_cs(|_rel, s| {
        if !s.contains("MoveNextSearch(ref *(int*)") {
            return (None, (0usize, 0usize));
        }
        let (t, k) = regex_subn(&PAT, s, |m| {
            let e = &m["e"];
            format!(
                "MoveNextSearch(ref {e}.m_Enumerator.m_BucketIndex, ref {e}.m_Enumerator.m_NextIndex, out {e}.m_Enumerator.m_Index) /* REPAIRED (port/REPAIRS.md #076) */"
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
        format!("076: inlined hash-map enumerator MoveNextSearch frame refs {n} in {files} files\n"),
    ))
}
