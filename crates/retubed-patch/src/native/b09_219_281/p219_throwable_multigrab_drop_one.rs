use crate::lib_helpers::replace_once;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::Result;

const P: &str = "Footlong/Footlong/Throwable.cs";
const TAG: &str = "// REPAIRED (port/REPAIRS.md #219)";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    if !tree.exists(P) {
        return Ok((0, "219: Footlong not in this tree".into()));
    }
    let mut s = tree.get(P).unwrap().to_string();
    if s.contains(TAG) {
        return Ok((0, "219: already applied".into()));
    }

    s = replace_once(
        &s,
        "A1:2005:2:0:104:7f3da9d8d05b2b2d:aa804c4a659e3e3dcb9b0ddc:223a50ed309613421fb178ca",
        &format!(
            "\t\t\t\t\thoveringStorage.Store(Storable, easeIn: true); {TAG}: IStorage slot 8 via helper 0x4103314\n"
        ),
        "219: Store",
    )?;
    s = replace_once(
        &s,
        "A1:2009:4:0:287:40d2977cafac34dc:b42e22935589d66e9cd89f38:7247b0425b63653cfa5559a8",
        &format!(
            "\t\t\tif (MultiGrabInstance.CanTransferHands(mainHoldingHand, mainHoldingHand.otherHand, this, multiGrabProfile)) {TAG}: argument 3 unused by the callee\n\t\t\t{{\n\t\t\t\tMultiGrabInstance.TransferHands(mainHoldingHand, mainHoldingHand.otherHand, this, multiGrabProfile); {TAG}: argument 1 unused by the callee\n"
        ),
        "219: transfer hands",
    )?;

    tree.set(P, s);
    Ok((0, "219: Throwable.OnUpdate drop-one".into()))
}
