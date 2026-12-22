use crate::lib_helpers::{replace_method, replace_once};
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::Result;

const P: &str = "Footlong/Footlong/Platforms/PCVRPlatform.cs";
const TAG: &str = "// REPAIRED (port/REPAIRS.md #350)";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let Some(orig) = tree.get(P) else {
        return Ok((
            0,
            "350: no PCVRPlatform in the tree - nothing to do".into(),
        ));
    };
    if orig.contains(TAG) {
        return Ok((0, "350: already applied".into()));
    }
    let mut s = replace_once(
        orig,
        "A1:164:9:0:710:431ad3f204f2cbae:279251ba034b1b224ec6e924:2e0ee0e8bbd682be3bb0264e",
        &format!(
            "\t\t{TAG}: -pcvr-controller-pose ovr (default: the Quest build's pose) | aim (#074) | grip45 (DeckardPlatform) | grip\n\
\t\tprivate static readonly string ControllerPoseMode = Arg(\"-pcvr-controller-pose\") ?? \"ovr\";\n\
\n\
\t\t{TAG}: the Quest build's controller pose is Meta's OVR pose: MetaPlatform.GetControllerTracking (0x4C24260) ->\n\
\t\t// OVRInput.GetLocalController* -> OVRPlugin node ControllerLeft / ControllerRight, which libOVRPlugin.so (83.0.0)\n\
\t\t// computes as the OpenXR grip pose composed with a constant pose (0x2840BC, applied by 0x288D50): rotation\n\
\t\t// (-0.5, 0, 0, 0.8660254), position (0, -0.019641016, -0.045980763) in OpenXR axes = in Unity axes rotation\n\
\t\t// Euler(60, 0, 0), position (0, -0.019641016, 0.045980763) in the grip's frame. Same for both hands.\n\
\t\tprivate static readonly Quaternion OvrPoseFromGripRotation = new Quaternion(0.5f, 0f, 0f, 0.8660254f);\n\
\n\
\t\tprivate static readonly Vector3 OvrPoseFromGripPosition = new Vector3(0f, -0.019641016f, 0.045980763f);\n\
\n"
        ),
        "350: pose mode fields",
    )?;
    let new_method = format!(
        "\t\tpublic override Pose GetControllerTracking(Input.XRHand hand)\n\
\t\t{{\n\
\t\t\tPose? overridden = ControllerPoseOverride?.Invoke(hand);\n\
\t\t\tif (overridden.HasValue)\n\
\t\t\t{{\n\
\t\t\t\treturn overridden.Value;\n\
\t\t\t}}\n\
\t\t\tInputDevice device = InputDevices.GetDeviceAtXRNode((hand != Input.XRHand.Left) ? XRNode.RightHand : XRNode.LeftHand);\n\
\t\t\tif (ControllerPoseMode == \"aim\" && device.TryGetFeatureValue(PointerPosition, out Vector3 aimPosition) && device.TryGetFeatureValue(PointerRotation, out Quaternion aimRotation))\n\
\t\t\t{{\n\
\t\t\t\treturn new Pose(aimPosition, aimRotation); {TAG}: #074's mapping, on request\n\
\t\t\t}}\n\
\t\t\tdevice.TryGetFeatureValue(CommonUsages.devicePosition, out Vector3 position);\n\
\t\t\tif (!device.TryGetFeatureValue(CommonUsages.deviceRotation, out Quaternion rotation))\n\
\t\t\t{{\n\
\t\t\t\trotation = Quaternion.identity;\n\
\t\t\t}}\n\
\t\t\tswitch (ControllerPoseMode)\n\
\t\t\t{{\n\
\t\t\tcase \"grip45\":\n\
\t\t\t\treturn new Pose(position, rotation * Quaternion.Euler(45f, 0f, 0f));\n\
\t\t\tcase \"grip\":\n\
\t\t\t\treturn new Pose(position, rotation);\n\
\t\t\tdefault:\n\
\t\t\t\t{TAG}: the OVR controller pose, as on Quest: grip * (OvrPoseFromGripPosition, OvrPoseFromGripRotation)\n\
\t\t\t\treturn new Pose(position + rotation * OvrPoseFromGripPosition, rotation * OvrPoseFromGripRotation);\n\
\t\t\t}}\n\
\t\t}}"
    );
    s = replace_method(
        &s,
        r"public override Pose GetControllerTracking\(Input\.XRHand hand\)",
        &new_method,
    )?;
    tree.set(P, s);
    Ok((0,
        "350: PCVRPlatform - controller pose = OpenXR grip x OVRPlugin's legacy offset (the Quest build's OVR pose)"
            .into(),
    ))
}
