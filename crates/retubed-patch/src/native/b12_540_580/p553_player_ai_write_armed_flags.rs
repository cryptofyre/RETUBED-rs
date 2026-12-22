use crate::lib_helpers::replace_once;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::Result;

const N: &str = "553";
const TAG: &str = "// REPAIRED (port/REPAIRS.md #553)";
const REL: &str = "Footlong/Footlong/Player.cs";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let Some(orig) = tree.get(REL) else {
        return Ok((0, format!("{N}: Footlong not in this tree")));
    };
    if orig.contains(TAG) {
        return Ok((0, format!("{N}: already applied")));
    }
    let old = "\t\t\tcomponentData2.armedFirearm = (byte)((meleeArmed ? 1u : 0u) >> 8) != 0;\n\t\t\tcomponentData2.firearmAimA.present = (byte)((meleeArmed ? 1u : 0u) >> 32) != 0;\n";
    let new = format!(
        "\t\t\tcomponentData2.armedFirearm = firearmArmed; {TAG}\n\t\t\tcomponentData2.firearmAimA.present = aim.present; {TAG}\n"
    );
    let s = replace_once(orig, old, &new, &format!("{N}: anchor"))?;
    tree.set(REL.to_string(), s);
    Ok((
        0,
        format!("{N}: Player IAIWrite reports armedFirearm and the left-hand aim"),
    ))
}
