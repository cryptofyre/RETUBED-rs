use crate::lib_helpers::replace_once;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::Result;

const TAG: &str = "// REPAIRED (port/REPAIRS.md #383)";
const P: &str = "Footlong/Footlong/WearableSlot.cs";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let Some(s) = tree.get(P) else {
        return Ok((0, "383: Footlong not in this tree".to_string()));
    };
    if s.contains(TAG) {
        return Ok((0, "383: already applied".to_string()));
    }
    let old = "A1:810:1:5:91:3c61ff450e000aae:3c61ff450e000aaecc1348a3:4e4d0cbb5b184a983bdac981";
    let new = format!(
        "StartCoroutine(DelayAndOpenBag(component)); {TAG}: x0 at the call is junk (the iterator ignores this)"
    );
    let out = replace_once(s, old, &new, "383: the call")?;
    tree.set(P.to_string(), out);
    Ok((
        0,
        "383: WearableSlot.Grabbed starts DelayAndOpenBag".to_string(),
    ))
}
