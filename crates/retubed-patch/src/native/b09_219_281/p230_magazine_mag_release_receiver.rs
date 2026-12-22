use crate::lib_helpers::replace_once;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::Result;

const P: &str = "Footlong/Footlong/Magazine.cs";
const TAG: &str = "// REPAIRED (port/REPAIRS.md #230)";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    if !tree.exists(P) {
        return Ok((0, "230: Footlong not in this tree".into()));
    }
    let s = tree.get(P).unwrap().to_string();
    if s.contains(TAG) {
        return Ok((0, "230: already applied".into()));
    }

    let out = replace_once(
        &s,
        "A1:297:2:0:131:a47f9584d4db7c01:f9ca9d8856fd5d477b569b36:e72d9e257263f222f7088432",
        &format!(
            "\t\t\t\tMagazineReleaseInteraction magazineReleaseInteraction = null; {TAG}: x8 = 0 here, unused (w9 = 0 selects x0 = this at 0x4E594E0)\n"
        ),
        "230: receiver",
    )?;
    tree.set(P, out);
    Ok((0,
        "230: Magazine.MagazineReleaseInteraction.Update press receiver".into(),
    ))
}
