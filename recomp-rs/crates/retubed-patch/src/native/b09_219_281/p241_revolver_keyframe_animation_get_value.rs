use crate::lib_helpers::replace_once;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::Result;

const P: &str = "Footlong/Footlong/Revolver.cs";
const TAG: &str = "// REPAIRED (port/REPAIRS.md #241)";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    if !tree.exists(P) {
        return Ok((0, "241: Footlong not in this tree".into()));
    }
    let mut s = tree.get(P).unwrap().to_string();
    if s.contains(TAG) {
        return Ok((0, "241: already applied".into()));
    }

    s = replace_once(
        &s,
        "A1:2643:5:0:276:b67ef60e9f86d81d:676899b0d52013ed03bd0ab8:c6fd31d32c6ddc963b7673ff",
        &format!(
            "\t\t\t\t\t\t\t\t\treturn keyframes[num - 1].value; {TAG}: [keyframes + 0x20 + 8 * (Length - 1) + 4]\n"
        ),
        "241: last keyframe",
    )?;
    s = replace_once(
        &s,
        "A1:2589:3:0:243:b6a9c4abdc85a743:e16e46b485049cb4cb8e7624:094200d93061b05ca272ff38",
        "\t\t\t\tKeyframeAnimation keyframeAnimation = default;\n",
        "241: note",
    )?;

    tree.set(P, s);
    Ok((0,
        "241: Revolver.KeyframeAnimation.GetValue last keyframe".into(),
    ))
}
