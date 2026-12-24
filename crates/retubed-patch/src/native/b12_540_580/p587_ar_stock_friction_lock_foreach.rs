use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Result};
use regex::{NoExpand, Regex};

const N: &str = "587";
const TAG: &str = "// REPAIRED (port/REPAIRS.md #587)";
const REL: &str = "Footlong/Footlong/ARStockFrictionLock.cs";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let Some(orig) = tree.get(REL) else {
        return Ok((0, format!("{N}: {REL} not in this tree - skipped")));
    };
    if orig.contains(TAG) {
        return Ok((0, format!("{N}: already applied")));
    }

    let re_loop = Regex::new(
        r#"(?m)^\t\t\t\tIEnumerator<GrabPoint> enumerator = _stock\.GrabPoints\.GetEnumerator\(\);\n\t\t\t\twhile \(true\)\n\t\t\t\t\{\n\t\t\t\t\ttry\n\t\t\t\t\t\{\n\t\t\t\t\t\tif \(enumerator\.MoveNext\(\)\)\n\t\t\t\t\t\t\{\n\t\t\t\t\t\t\tGrabPoint current = enumerator\.Current;\n\t\t\t\t\t\t\tif \(!\(current != null\)\)\n\t\t\t\t\t\t\t\{\n\t\t\t\t\t\t\t\tcontinue;\n\t\t\t\t\t\t\t\}\n\t\t\t\t\t\t\tInteractionHand mainHoldingHand2 = _grabPoint\.MainHoldingHand;\n\t\t\t\t\t\t\tmainHoldingHand2\.ForceGrab\(_grabPoint\.MainHoldingHand\.HoldingInteractable, current\);\n\t\t\t\t\t\t\}\n\t\t\t\t\t\}\n\t\t\t\t\tcatch \(Exception\)\n\t\t\t\t\t\{\n\t\t\t\t\t\t__Rewind\.Effect\("__native_0x40DB350\([^\n]*\n\t\t\t\t\t\tbreak;\n\t\t\t\t\t\}\n\t\t\t\t\t__Rewind\.Effect\("__native_0x40DB350\([^\n]*\n\t\t\t\t\treturn;\n\t\t\t\t\}\n"#,
    )?;
    if re_loop.find_iter(orig).count() != 1 {
        bail!("{N}: ARStockFrictionLock.Update foreach enumerator block not found once");
    }

    let new_loop = format!(
        "\t\t\t\tusing (IEnumerator<GrabPoint> enumerator = _stock.GrabPoints.GetEnumerator()) {TAG}: foreach finally (enumerator.Dispose)\n\
\t\t\t\t{{\n\
\t\t\t\t\twhile (enumerator.MoveNext())\n\
\t\t\t\t\t{{\n\
\t\t\t\t\t\tGrabPoint current = enumerator.Current;\n\
\t\t\t\t\t\tif (current != null)\n\
\t\t\t\t\t\t{{\n\
\t\t\t\t\t\t\tInteractionHand mainHoldingHand2 = _grabPoint.MainHoldingHand;\n\
\t\t\t\t\t\t\tmainHoldingHand2.ForceGrab(_grabPoint.MainHoldingHand.HoldingInteractable, current);\n\
\t\t\t\t\t\t\tbreak;\n\
\t\t\t\t\t\t}}\n\
\t\t\t\t\t}}\n\
\t\t\t\t}}\n\
\t\t\t\treturn;\n"
    );

    let mut s = re_loop.replace(orig, NoExpand(&new_loop)).into_owned();
    let re_note = Regex::new(
        r#"(?m)^\t\t\t__Rewind\.Note\("4 part\(s\) of this method were not recovered: call to unidentified native function 0x40DB350;[^"]*"\);\n"#,
    )?;
    s = re_note.replace(&s, NoExpand("")).into_owned();

    if s.contains("__Rewind.") {
        bail!("{N}: {REL} still contains __Rewind.");
    }

    tree.set(REL.to_string(), s);
    Ok((
        0,
        format!("{N}: ARStockFrictionLock.Update foreach finally restored"),
    ))
}
