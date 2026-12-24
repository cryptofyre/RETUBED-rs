use crate::lib_helpers::replace_once;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::Result;

const N: &str = "554";
const TAG: &str = "// REPAIRED (port/REPAIRS.md #554)";
const REL: &str = "Footlong/Footlong/GridStorage.cs";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let Some(orig) = tree.get(REL) else {
        return Ok((0, format!("{N}: Footlong not in this tree")));
    };
    if orig.contains(TAG) {
        return Ok((0, format!("{N}: already applied")));
    }
    if orig.contains("onPlayerStoreOrRemove?.Invoke();") {
        return Ok((
            0,
            format!("{N}: GridStorage.AddToStack already uses null-conditional invoke (upstream v200609+)"),
        ));
    }
    let old = "\t\t\t\tAction action = onPlayerStoreOrRemove;\n\t\t\t\taction();\n";
    let new = format!("\t\t\t\tonPlayerStoreOrRemove?.Invoke(); {TAG}\n");
    let s = replace_once(orig, old, &new, &format!("{N}: anchor"))?;
    tree.set(REL.to_string(), s);
    Ok((
        0,
        format!("{N}: GridStorage.AddToStack null-conditional callback"),
    ))
}
