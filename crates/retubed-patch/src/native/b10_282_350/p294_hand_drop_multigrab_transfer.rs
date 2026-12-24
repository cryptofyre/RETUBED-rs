use crate::lib_helpers::{replace_once, resolve_spec};
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Result};
use regex::{NoExpand, Regex};

const TAG: &str = "// REPAIRED (port/REPAIRS.md #294)";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let mut msgs = Vec::new();

    let p1 = "Footlong/Footlong/InteractionHand.cs";
    if let Some(orig) = tree.get(p1) {
        if orig.contains(TAG) {
            msgs.push("294: InteractionHand already applied".into());
        } else {
            let store_repl = format!(
                "\t\t\t\t\t\tstorage2.Store(holdingStorable, easeIn: true, ignoreTransform: false, isPlayerInput: true); {TAG}: IStorage slot 8 via 0x4103314, x3 = HoldingStorable, w4 = 1, w5 = 0, w6 = 1\n"
            );
            let mut s = if resolve_spec(
                orig,
                "A1:2486:2:0:70:6e627d97cb478c79:d0069ac08142a8f8202fa64b:53c31acfd3b9dbf6ff6939d6",
            )?
            .is_some()
            {
                replace_once(
                    orig,
                    "A1:2486:2:0:70:6e627d97cb478c79:d0069ac08142a8f8202fa64b:53c31acfd3b9dbf6ff6939d6",
                    &store_repl,
                    "294: Drop store",
                )?
            } else {
                let re_store = Regex::new(
                    r#"(?m)^\t\t\t\t\t\t__Rewind\.Effect\("__native_0x40F4444\(8L, __klass\(\), t\d+, t\d+\)"\);\n"#,
                )?;
                if re_store.find_iter(orig).count() != 1 {
                    bail!("294: InteractionHand.Drop store (__native_0x40F4444) not found once");
                }
                re_store.replace(orig, NoExpand(&store_repl)).into_owned()
            };
            if resolve_spec(
                &s,
                "A1:2441:2:0:157:2cd3fcc625d2436a:99f7f16ae1cfa36623f49344:3e1cb6f8a4b0ffd0778b59a2",
            )?
            .is_some()
            {
                s = replace_once(
                    &s,
                    "A1:2441:2:0:157:2cd3fcc625d2436a:99f7f16ae1cfa36623f49344:3e1cb6f8a4b0ffd0778b59a2",
                    "",
                    "294: Drop note",
                )?;
            } else {
                let re_note = Regex::new(
                    r#"(?m)^\t\t\t__Rewind\.Note\("2 part\(s\) of this method were not recovered: call to unidentified native function 0x40F4444; Klass value used as data \([^"]*\)"\);\n"#,
                )?;
                if re_note.find_iter(&s).count() != 1 {
                    bail!("294: InteractionHand.Drop note not found once");
                }
                s = re_note.replace(&s, NoExpand("")).into_owned();
            }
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
            let xfer_repl = format!(
                "\t\t\t\t\t\tif (CanTransferHands(mainHoldingHand, mainHoldingHand.otherHand, throwable, profile)) {TAG}: x2 (item) is never read by CanTransferHands\n\
\t\t\t\t\t\t{{\n\
\t\t\t\t\t\t\tTransferHands(mainHoldingHand, mainHoldingHand.otherHand, throwable, profile); {TAG}: x0 (thisHand) is never read by TransferHands\n"
            );
            let mut s = if resolve_spec(
                orig,
                "A1:449:4:0:247:4f792bd380d2552f:ac57fae4fcdbf04e5bfb1874:471618649ce3053b3630a49d",
            )?
            .is_some()
            {
                replace_once(
                    orig,
                    "A1:449:4:0:247:4f792bd380d2552f:ac57fae4fcdbf04e5bfb1874:471618649ce3053b3630a49d",
                    &xfer_repl,
                    "294: transfer",
                )?
            } else {
                let re_xfer = Regex::new(
                    r#"(?m)^\t\t\t\t\t\tif \(CanTransferHands\(mainHoldingHand, mainHoldingHand\.otherHand, __Rewind\.Reference<Throwable>\(\(uint\)num\), profile\)\)\n\t\t\t\t\t\t\{\n\t\t\t\t\t\t\tTransferHands\(__Rewind\.Opaque<InteractionHand>\("__klass\(\)"\), mainHoldingHand\.otherHand, throwable, profile\);\n"#,
                )?;
                if re_xfer.find_iter(orig).count() != 1 {
                    bail!("294: MultiGrabInstance.Update transfer block not found once");
                }
                re_xfer.replace(orig, NoExpand(&xfer_repl)).into_owned()
            };
            if resolve_spec(
                &s,
                "A1:398:2:0:110:1dbd4f4562223bfe:2c6a71946d45284abf8fcd5b:dfe827c450462b07c2532978",
            )?
            .is_some()
            {
                s = replace_once(
                    &s,
                    "A1:398:2:0:110:1dbd4f4562223bfe:2c6a71946d45284abf8fcd5b:dfe827c450462b07c2532978",
                    "",
                    "294: MultiGrab note",
                )?;
            } else {
                let re_note = Regex::new(
                    r#"(?m)^\t\t\t__Rewind\.Note\("1 part\(s\) of this method were not recovered: Klass value used as data \([^"]*\)"\);\n"#,
                )?;
                if re_note.find_iter(&s).count() != 1 {
                    bail!("294: MultiGrabInstance.Update note not found once");
                }
                s = re_note.replace(&s, NoExpand("")).into_owned();
            }
            tree.set(p2, s);
            msgs.push("294: MultiGrabInstance.Update transfer arguments".into());
        }
    } else {
        msgs.push(format!("294: {p2} not in this tree"));
    }

    Ok((0, msgs.join("; ")))
}
