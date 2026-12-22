use crate::lib_helpers::replace_once;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::Result;

const P: &str = "Footlong/Footlong/HubMenu/FacilityMenuPage.cs";
const TAG: &str = "// REPAIRED (port/REPAIRS.md #262)";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    if !tree.exists(P) {
        return Ok((0, "262: no Footlong in the tree - nothing to do".into()));
    }
    let s = tree.get(P).unwrap().to_string();
    if s.contains(TAG) {
        return Ok((0, "262: already applied".into()));
    }

    let out = replace_once(
        &s,
        "A1:210:1:0:78:385462704efd48c3:385462704efd48c3879822ad:385462704efd48c3879822ad",
        &format!("\t\t\t\tLoadDailyHighScores(0); {TAG}: the kick-off (0x4FF81E0) ignores its receiver; `this`"),
        "262: LoadDailyHighScores call",
    )?;
    tree.set(P, out);
    Ok((0,
        "262: FacilityMenuPage.SetModeToDaily - LoadDailyHighScores(0) on this".into(),
    ))
}
