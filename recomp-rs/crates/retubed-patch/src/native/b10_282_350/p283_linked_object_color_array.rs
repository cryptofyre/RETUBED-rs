use crate::lib_helpers::replace_once;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::Result;

const P: &str = "Footlong/Footlong/LinkedObjectMenuField_ColorArray.cs";
const TAG: &str = "// REPAIRED (port/REPAIRS.md #283)";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let Some(orig) = tree.get(P) else {
        return Ok((0, "283: Footlong not in this tree".into()));
    };
    if orig.contains(TAG) {
        return Ok((0, "283: already applied".into()));
    }
    let mut s = orig.to_string();
    s = replace_once(
        &s,
        "A1:221:3:0:414:ea8b50e448ae28b7:d8cb4fc4619ce694df78e8b8:3eecc744301ebe582f5c9040",
        &format!(
            "\t\t\t\tColor colorElement = _colorData.Colors[(int)(num9 >> 32)]; {TAG}: 16-byte element at Colors + 0x20 + 16 * index\n\
\t\t\t\tColor color2 = new Color(colorElement.r, colorElement.g, colorElement.b); {TAG}: alpha 1 (fmov s3, #1.0)\n"
        ),
        "283: element color",
    )?;
    s = replace_once(
        &s,
        "A1:103:2:0:226:1eb519c0ec8c5adb:264cfbb59ec2c32ae051afa5:64d602e3fc3654a42efd108a",
        "",
        "283: note",
    )?;
    tree.set(P, s);
    Ok((0,
        "283: LinkedObjectMenuField_ColorArray.UpdateUI element color".into(),
    ))
}
