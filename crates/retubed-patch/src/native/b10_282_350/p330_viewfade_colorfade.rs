use crate::lib_helpers::replace_once;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::Result;

const P: &str = "Footlong/ViewFade.cs";
const TAG: &str = "// REPAIRED (port/REPAIRS.md #330)";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let Some(orig) = tree.get(P) else {
        return Ok((0, "330: ViewFade not in this tree".into()));
    };
    if orig.contains(TAG) {
        return Ok((0, "330: already applied".into()));
    }
    let mut s = replace_once(
        orig,
        "A1:52:5:0:413:1bc1db6c7a7db751:e9ae71bf31227484e411fd0a:2d7ae8c805e634b33a6c9251",
        &format!(
            "\t\teffectVolume.profile.TryGet<ColorAdjustments>(out colorAdjustComp);\n\
\t\tcolorAdjustComp.colorFade.value = currentColor; {TAG}: the game's URP colorFade (0x4D30988)\n"
        ),
        "330: ViewFade.OnEnable",
    )?;
    s = replace_once(
        &s,
        "A1:110:3:0:278:d03ff78b99c0b503:30efaf9b1c81d13efe7ca4d7:edd9bdb746e0c85ed0a8df4c",
        &format!("\t\t\tcolorAdjustComp.colorFade.value = currentColor; {TAG}: 0x4D308C0\n"),
        "330: ViewFade.UpdateColor",
    )?;
    tree.set(P, s);
    Ok((0,
        "330: ViewFade fades through ColorAdjustments.colorFade (needs the URP patch)".into(),
    ))
}
