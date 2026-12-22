use crate::lib_helpers::replace_once;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::Result;

const P: &str = "Footlong/Footlong/Magazine.cs";
const TAG: &str = "// REPAIRED (port/REPAIRS.md #240)";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    if !tree.exists(P) {
        return Ok((0, "240: Footlong not in this tree".into()));
    }
    let mut s = tree.get(P).unwrap().to_string();
    if s.contains(TAG) {
        return Ok((0, "240: already applied".into()));
    }

    s = replace_once(
        &s,
        "A1:5381:2:1:94:cb4d7ced22893753:18901af3afcc53b7aa26fe36:44385b46884f9029c15bfc30",
        &format!(
            "\t\t\t\t\t\t\t\thoveringStorage.Store(component2, easeIn: true, ignoreTransform: false, isPlayerInput: false); {TAG}: 0x4103314 = interface dispatch, IStorage slot 8 (Store), w4 = 1, w5 = w6 = 0\n"
        ),
        "240: store",
    )?;
    s = replace_once(
        &s,
        "A1:5144:2:0:158:ee960e31aa57310a:d5e8d8c9b8a4c862142be608:fea6cd4ecfdb02aaf63f2cde",
        "",
        "240: note",
    )?;

    tree.set(P, s);
    Ok((0,
        "240: Magazine.UpdateButtonRemove store into hovered storage".into(),
    ))
}
