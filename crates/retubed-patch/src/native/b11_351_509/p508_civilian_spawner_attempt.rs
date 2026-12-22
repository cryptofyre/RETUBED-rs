use crate::lib_helpers::replace_once;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::Result;

const TAG: &str = "// REPAIRED (port/REPAIRS.md #508): add w25, w25, #1 @0x4D8CAA8 (empty-group path)";
const REL: &str = "Footlong/Footlong/LevelLayoutUtils.cs";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let Some(s) = tree.get(REL) else {
        return Ok((0, "508: Footlong not in this tree".to_string()));
    };
    if s.contains(TAG) {
        return Ok((0, "508: already applied".to_string()));
    }
    let old = "A1:2748:8:0:99:3c69c35d041e5017:ca219172bfae3691c7fb2d19:b058195d65c059233c52abfa";
    let new = format!(
        "\t\t\t\t\telse\n\
\t\t\t\t\t{{\n\
\t\t\t\t\t\tnum = num12 + 1; {TAG}\n\
\t\t\t\t\t\tif (num == 16)\n\
\t\t\t\t\t\t{{\n\
\t\t\t\t\t\t\tbreak;\n\
\t\t\t\t\t\t}}\n\
\t\t\t\t\t\tnum36 = x2 / num8;\n"
    );
    let out = replace_once(s, old, &new, "508: SpawnGroup anchor")?;
    tree.set(REL.to_string(), out);
    Ok((
        0,
        "508: CivilianSpawner.SpawnGroup advances its attempt counter on the empty-group path"
            .to_string(),
    ))
}
