use crate::lib_helpers::{read_text_lf, replace_once};
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Result};

const TAG: &str = "// PORT (port/REPAIRS.md #353)";
const P: &str = "Footlong/Footlong/Platforms/PCVRPlatform.cs";
const NEW: &str = "Footlong/Footlong/PortCompat/ControllerProfiles.cs";

pub fn run(tree: &mut SourceTree, ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    if !tree.exists(P) {
        return Ok((
            0,
            "353: no PCVRPlatform in the tree - nothing to do".to_string(),
        ));
    }
    let cs_path = ctx.patches_dir.join("353_ControllerProfiles.cs");
    if !cs_path.exists() {
        bail!("353: 353_ControllerProfiles.cs missing next to the patch");
    }
    let shim = read_text_lf(&cs_path)?;
    if tree.get(NEW) != Some(shim.as_str()) {
        tree.set(NEW.to_string(), shim);
    }

    let s = tree.get(P).unwrap();
    if s.contains(TAG) {
        return Ok((
            0,
            "353: already applied (ControllerProfiles.cs refreshed)".to_string(),
        ));
    }

    let old = "A1:199:3:0:251:05cbfa4ca370b104:e31281970c2ff97fa33e79f2:e31281970c2ff97fa33e79f2";
    let new_txt = format!(
        "\t\t\tdefault:\n\
\t\t\t\tif (global::Footlong.PortCompat.ControllerProfiles.TryGetPoseCorrection(device, hand, out Vector3 profilePosition, out Quaternion profileRotation))\n\
\t\t\t\t{{\n\
\t\t\t\t\t{TAG}: this controller's grip differs from Touch's (ControllerProfiles table); identity (Touch) skips this\n\
\t\t\t\t\tposition += rotation * profilePosition;\n\
\t\t\t\t\trotation *= profileRotation;\n\
\t\t\t\t}}\n\
\t\t\t\t// REPAIRED (port/REPAIRS.md #350): the OVR controller pose, as on Quest: grip * (OvrPoseFromGripPosition, OvrPoseFromGripRotation)\n\
\t\t\t\treturn new Pose(position + rotation * OvrPoseFromGripPosition, rotation * OvrPoseFromGripRotation);"
    );
    let out = replace_once(s, old, &new_txt, "353: #350 default case")?;
    tree.set(P.to_string(), out);
    Ok((
        0,
        "353: PCVRPlatform - per-profile grip correction (ControllerProfiles.cs added)".to_string(),
    ))
}
