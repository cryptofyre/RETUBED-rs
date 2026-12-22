use crate::lib_helpers::{build_table_path, read_text_lf};
use crate::native::NativeCtx;
use crate::sirenix_tables;
use crate::vfs::SourceTree;
use anyhow::Result;

const TAG: &str = "// REPAIRED (port/REPAIRS.md #135): Odin Serializer source, checked against the game build";

pub fn run(tree: &mut SourceTree, ctx: &NativeCtx<'_>) -> Result<(i32, String)> {
    if !tree.has_assembly("Sirenix.Serialization") {
        return Ok((0, "135: no Sirenix in the tree".to_string()));
    }
    let table_path = build_table_path(ctx, "135_sirenix_bodies", "cs.txt")?;
    let text = read_text_lf(&table_path)?;
    let (n, nf, removed) = sirenix_tables::apply_table(tree, &text, TAG, "135")?;
    Ok((
        0,
        format!("135: {n} method bodies in {nf} files; {removed} orphaned compiler-generated types dropped"),
    ))
}
