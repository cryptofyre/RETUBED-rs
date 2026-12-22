use crate::lib_helpers::replace_once;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::Result;

const P: &str = "Footlong/Footlong/Bag.cs";
const TAG: &str = "// REPAIRED (port/REPAIRS.md #174)";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let Some(s) = tree.get(P) else {
        return Ok((0, "174: Footlong not in this tree".into()));
    };
    let s = s.to_string();
    if s.contains(TAG) {
        return Ok((0, "174: already applied".into()));
    }
    let old = "A1:288:7:0:406:2339b77f04fe4542:93e8a18a55b75b63ffc357f3:4393913f02583e0886f0e8bb";
    let new_text = format!(
        "\t\t\t\tevt = ((num != 0) ? worldLockSound : worldUnlockSound); {TAG}: csel 0x70 / 0x80 on the new lock state, 16 bytes\n"
    );
    let out = replace_once(&s, old, &new_text, "174: sound select")?;
    tree.set(P, out);
    Ok((0, "174: Bag.SetWorldLocked lock / unlock sound".into()))
}
