use crate::lib_helpers::replace_once;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::Result;

const P: &str = "Footlong/Footlong/VendOS/ItemSpawner/VaultLoadoutLoadPanel.cs";
const TAG: &str = "// REPAIRED (port/REPAIRS.md #310)";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let Some(orig) = tree.get(P) else {
        return Ok((0, "310: no Footlong in the tree - nothing to do".into()));
    };
    if orig.contains(TAG) {
        return Ok((0, "310: already applied".into()));
    }
    let mut s = replace_once(
        orig,
        "A1:111:2:0:223:34cac70c7e22fcc3:82396530989da1378c043590:82396530989da1378c043590",
        &format!(
            "\t\t\t\t\t\tstringBuilder2.AppendLine(savedWearableSlot.Slot.ToString() + \" Slot:\"); {TAG}: the slot enum boxed on the stack (0x4F4D924); the enumerator line was its klass load"
        ),
        "310: slot heading",
    )?;
    s = replace_once(
        &s,
        "A1:121:1:0:132:5566798bf5a7438c:5566798bf5a7438c9ed74751:5566798bf5a7438c9ed74751",
        &format!(
            "\t\t\t\t\t\t\treferencableAsset = asset as ItemDef; {TAG}: exact klass compare with ItemDef (sealed), 0x4F4D9A4"
        ),
        "310: root item type test",
    )?;
    s = replace_once(
        &s,
        "A1:136:1:0:124:609188e588757b66:609188e588757b660971f508:609188e588757b660971f508",
        &format!(
            "\t\t\t\t\t\t\t\tif ((object)asset2 != null && asset2 is ItemDef) {TAG}: 0x4F4DAB4"
        ),
        "310: attached item type test",
    )?;
    tree.set(P, s);
    Ok((0,
        "310: VaultLoadoutLoadPanel.GetLoadoutData - slot heading and ItemDef tests".into(),
    ))
}
