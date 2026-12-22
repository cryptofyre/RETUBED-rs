use crate::lib_helpers::replace_once;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::Result;

const TAG: &str = "// REPAIRED (port/REPAIRS.md #294)";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let mut msgs = Vec::new();

    let p1 = "Footlong/Footlong/InteractionHand.cs";
    if let Some(orig) = tree.get(p1) {
        if orig.contains(TAG) {
            msgs.push("294: InteractionHand already applied".into());
        } else {
            let mut s = replace_once(
                orig,
                "A1:2486:2:0:70:6e627d97cb478c79:d0069ac08142a8f8202fa64b:53c31acfd3b9dbf6ff6939d6",
                &format!(
                    "\t\t\t\t\t\tstorage2.Store(holdingStorable, easeIn: true, ignoreTransform: false, isPlayerInput: true); {TAG}: IStorage slot 8 via 0x4103314, x3 = HoldingStorable, w4 = 1, w5 = 0, w6 = 1\n"
                ),
                "294: Drop store",
            )?;
            s = replace_once(
                &s,
                "A1:2441:2:0:157:2cd3fcc625d2436a:99f7f16ae1cfa36623f49344:3e1cb6f8a4b0ffd0778b59a2",
                "",
                "294: Drop note",
            )?;
            tree.set(p1, s);
            msgs.push("294: InteractionHand.Drop store".into());
        }
    } else {
        msgs.push(format!("294: {p1} not in this tree"));
    }

    let p2 = "Footlong/Footlong/MultiGrabInstance.cs";
    if let Some(orig) = tree.get(p2) {
        if orig.contains(TAG) {
            msgs.push("294: MultiGrabInstance already applied".into());
        } else {
            let mut s = replace_once(
                orig,
                "A1:449:4:0:247:4f792bd380d2552f:ac57fae4fcdbf04e5bfb1874:471618649ce3053b3630a49d",
                &format!(
                    "\t\t\t\t\t\tif (CanTransferHands(mainHoldingHand, mainHoldingHand.otherHand, throwable, profile)) {TAG}: x2 (item) is never read by CanTransferHands\n\
\t\t\t\t\t\t{{\n\
\t\t\t\t\t\t\tTransferHands(mainHoldingHand, mainHoldingHand.otherHand, throwable, profile); {TAG}: x0 (thisHand) is never read by TransferHands\n"
                ),
                "294: transfer",
            )?;
            s = replace_once(
                &s,
                "A1:398:2:0:110:1dbd4f4562223bfe:2c6a71946d45284abf8fcd5b:dfe827c450462b07c2532978",
                "",
                "294: MultiGrab note",
            )?;
            tree.set(p2, s);
            msgs.push("294: MultiGrabInstance.Update transfer arguments".into());
        }
    } else {
        msgs.push(format!("294: {p2} not in this tree"));
    }

    Ok((0, msgs.join("; ")))
}
