use crate::lib_helpers::replace_once;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::Result;

const P: &str = "Footlong/Footlong/HandGrenade.cs";
const TAG: &str = "// REPAIRED (port/REPAIRS.md #210)";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let Some(s) = tree.get(P) else {
        return Ok((0, "210: Footlong not in this tree".into()));
    };
    let s = s.to_string();
    if s.contains(TAG) {
        return Ok((0, "210: already applied".into()));
    }
    let old = "A1:1396:2:0:71:7522cf49f7e16111:b4575b9b5428e81e92056aa4:1bdb6a0dc62c47ba36a67488";
    let new_text = format!(
        "\t\t\t\tcap.Update(num4 + -4 < num5, grenadeHeldGrabPoint); {TAG}: x2 is dead in ThreadedCap.Update (0x4E3CA4C)\n"
    );
    let out = replace_once(&s, old, &new_text, "210: cap call")?;
    tree.set(P, out);
    Ok((0, "210: HandGrenade.Update cap argument".into()))
}
