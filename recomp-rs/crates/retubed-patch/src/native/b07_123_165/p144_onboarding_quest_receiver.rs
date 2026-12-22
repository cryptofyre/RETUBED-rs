use crate::lib_helpers::replace_once;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{Context, Result};

const P: &str = "Footlong/Footlong/OnboardingQuest.cs";
const TAG: &str = "// REPAIRED (port/REPAIRS.md #144)";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let s = tree
        .get(P)
        .with_context(|| format!("144: missing {P}"))?
        .to_string();
    if s.contains(TAG) {
        return Ok((0, "144: already applied".to_string()));
    }
    let s = replace_once(
        &s,
        "A1:91:1:0:81:18c8a32e13dade7f:18c8a32e13dade7fe7043b75:18c8a32e13dade7fe7043b75",
        &format!(
            "\t\t\t\t\tif (onboardingQuest.isPlayerLookingAtHands()) {TAG}: the quest itself (<>4__this)"
        ),
        "144: receiver",
    )?;
    tree.set(P, s);
    Ok((
        0,
        "144: OnboardingQuest.woScript isPlayerLookingAtHands receiver".to_string(),
    ))
}
