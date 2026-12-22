use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Result};

const P: &str = "Footlong/Footlong/LevelLayoutUtils.cs";
const TAG: &str = "// REPAIRED (port/REPAIRS.md #227)";
const OLD: &str = "= \"?\"; // REPAIRED (port/REPAIRS.md #108): a boxed debug number Rewind lost";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    if !tree.exists(P) {
        return Ok((0, "227: LevelLayoutUtils not in the tree".into()));
    }
    let mut s = tree.get(P).unwrap().to_string();
    if s.contains(TAG) {
        return Ok((0, "227: already applied".into()));
    }

    let items: [(&str, &str, &str); 7] = [
        ("bits2", "list.Count", "the valid junk items (0x4D87E6C)"),
        (
            "bits3",
            "num73",
            "the junk spawn count, IntMinMax.Random (0x4D86C84)",
        ),
        (
            "bits4",
            "num82",
            "materials spent, roomBudget - remainingRoomBudget (0x4D882B4)",
        ),
        (
            "bits5",
            "CG_remainingRoomBudget_5__12",
            "unspent materials (0x4D882E0)",
        ),
        ("bits6", "materialBudgetTarget", "target budget (0x4D86A8C)"),
        (
            "bits7",
            "CG_remainingRoomBudget_5__12",
            "remaining room budget (0x4D86EB4)",
        ),
        (
            "bits8",
            "fillRoundCount",
            "LootItem.FillRoundCount (0x4D87720)",
        ),
    ];

    for (var, expr, what) in items {
        let old = format!("object {var} {OLD}");
        let count = s.matches(&old).count();
        if count != 1 {
            bail!("227: anchor for {var} found {count} times, expected 1");
        }
        let new = format!("object {var} = {expr}; {TAG}: {what}");
        s = s.replace(&old, &new);
    }

    tree.set(P, s);
    Ok((0,
        "227: GenericLootSpawner.Spawn room report numbers (7)".into(),
    ))
}
