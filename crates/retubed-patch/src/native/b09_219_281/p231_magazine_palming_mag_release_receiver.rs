use crate::lib_helpers::replace_once;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::Result;

const P: &str = "Footlong/Footlong/MagazinePalming.cs";
const TAG: &str = "// REPAIRED (port/REPAIRS.md #231)";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    if !tree.exists(P) {
        return Ok((0, "231: Footlong not in this tree".into()));
    }
    let s = tree.get(P).unwrap().to_string();
    if s.contains(TAG) {
        return Ok((0, "231: already applied".into()));
    }

    let out = replace_once(
        &s,
        "A1:174:2:0:103:991139d5c78c770d:3f65929ecb201dd54ef7d5ab:11d4070b10ddb8c2de8dfc0a",
        &format!(
            "\t\t\t\t\tmagReleaseInteraction2 = null; {TAG}: x9 = 0 here, unused (w10 = 0 selects x0 = this at 0x4E654A4)\n"
        ),
        "231: receiver",
    )?;
    tree.set(P, out);
    Ok((0,
        "231: MagazinePalming.MagReleaseInteraction.Update press receiver".into(),
    ))
}
