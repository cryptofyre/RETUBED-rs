use crate::lib_helpers::replace_once;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::Result;

const TAG: &str = "// REPAIRED (port/REPAIRS.md #491)";
const REL: &str = "Footlong/Footlong/ResourcePooper.cs";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let Some(s) = tree.get(REL) else {
        return Ok((0, "491: Footlong not in this tree".to_string()));
    };
    if s.contains(TAG) {
        return Ok((0, "491: already applied".to_string()));
    }
    let old = "A1:1360:8:0:97:ddf2825ae4319932:0afee653481d0d5aa3532aa7:861f739fe26792b661176e4f";
    let new = format!(
        "\t\t\telse\n\
\t\t\t{{\n\
\t\t\t\tnum = num5 - num6; {TAG}: 0x4e0944c fsub s5, s17, s18 (minX on this path too; was 0)\n\
\t\t\t\tnum12 = _cursorZ;\n\
\t\t\t\tnum11 = num8;\n\
\t\t\t\tnum13 = num7;\n\
\t\t\t}}\n\
\t\t\t_cursorX = num13;\n"
    );
    let out = replace_once(s, old, &new, "491: TryAdvanceCursorForItem anchor")?;
    tree.set(REL.to_string(), out);
    Ok((
        0,
        "491: ResourcePooper.TryAdvanceCursorForItem tests the cursor against the table minX on both paths".to_string(),
    ))
}
