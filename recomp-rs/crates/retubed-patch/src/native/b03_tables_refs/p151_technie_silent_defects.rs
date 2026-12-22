use crate::lib_helpers::{build_table_path, read_text_lf};
use crate::native::NativeCtx;
use crate::technie_tables;
use crate::vfs::SourceTree;
use anyhow::Result;

const TAG: &str = "// REPAIRED (port/REPAIRS.md #151)";

pub fn run(tree: &mut SourceTree, ctx: &NativeCtx<'_>) -> Result<(i32, String)> {
    if !technie_tables::have_assembly(tree) {
        return Ok((0, "151: no TechniePhysicsCreator in the tree".to_string()));
    }
    let table_path = build_table_path(ctx, "151_technie_silent_bodies", "cs.txt")?;
    let text = read_text_lf(&table_path)?;
    let (_n, _skipped, msg) = technie_tables::apply_table(tree, &text, TAG, "151")?;
    Ok((0, msg))
}
