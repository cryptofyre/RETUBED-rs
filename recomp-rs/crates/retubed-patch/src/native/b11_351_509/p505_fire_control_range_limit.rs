use crate::lib_helpers::replace_once;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::Result;

const TAG: &str = "// REPAIRED (port/REPAIRS.md #505)";
const REL: &str = "Footlong/Footlong/FirearmModules/FireControlGroup.cs";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let Some(s) = tree.get(REL) else {
        return Ok((0, "505: Footlong not in this tree".to_string()));
    };
    if s.contains(TAG) {
        return Ok((0, "505: already applied".to_string()));
    }
    let old = "A1:2339:7:0:159:fbec03256bd0c763:b6e31bddf985ceef2b1bf08c:236689d00985530099f8b8ea";
    let new = format!(
        "\t\t\t\t\t\tif (state == PropertyState.Blocked)\n\
\t\t\t\t\t\t{{\n\
\t\t\t\t\t\t\tfloat position = Position;\n\
\t\t\t\t\t\t\tnum2 = position + -1f;\n\
\t\t\t\t\t\t\tnum3 = position;\n\
\t\t\t\t\t\t\tnum = ((!(1f < strength)) ? strength : 1f); {TAG}: fcsel s0, s1, s8, gt @0x4F118B0\n\
\t\t\t\t\t\t\tflag = strength < 0f; {TAG}: fcsel s0, s2, s0, mi @0x4F118BC\n\
\t\t\t\t\t\t\tgoto IL_00f9;\n"
    );
    let out = replace_once(s, old, &new, "505: RangeLimit anchor")?;
    tree.set(REL.to_string(), out);
    Ok((
        0,
        "505: FireControlGroup.SelectorProperty.RangeLimit limits a Blocked property".to_string(),
    ))
}
