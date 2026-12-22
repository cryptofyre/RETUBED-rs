use crate::lib_helpers::replace_once;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::Result;

const P: &str = "Footlong.Content.Definitions/Footlong/Content/LootTable.cs";
const TAG: &str = "// REPAIRED (port/REPAIRS.md #314)";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let Some(orig) = tree.get(P) else {
        return Ok((
            0,
            "314: no Footlong.Content.Definitions in the tree - nothing to do".into(),
        ));
    };
    if orig.contains(TAG) {
        return Ok((0, "314: already applied".into()));
    }
    let s = replace_once(
        orig,
        "A1:118:1:0:173:18104ad7787062d9:18104ad7787062d97b62dfa1:18104ad7787062d97b62dfa1",
        &format!(
            "\t\t\tlootTableEntry2 = loot[loot.Length - 1]; {TAG}: the last entry (0x4BEC0CC..0x4BEC0D8)"
        ),
        "314: fall-through placeholder",
    )?;
    tree.set(P, s);
    Ok((0,
        "314: LootTable.GetWeightedRandomEntry - fall-through returns the last entry".into(),
    ))
}
