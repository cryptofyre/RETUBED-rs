use crate::lib_helpers::replace_method_anchored;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::Result;

const TAG: &str = "// REPAIRED (port/REPAIRS.md #194)";
const P: &str = "Oculus.Haptics/Oculus/Haptics/Haptics.cs";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let Some(s) = tree.get(P) else {
        return Ok((0, "194: no Oculus.Haptics in the tree".into()));
    };
    let s = s.to_string();
    if s.contains(TAG) {
        return Ok((0, "194: already applied".into()));
    }
    let new_method = format!(
        "\t\tprivate static void SendCallbackPulse(Ffi.Controller controller, float duration, float amplitude) {TAG}: as Meta's Windows source\n\
\t\t{{\n\
\t\t\tswitch (controller)\n\
\t\t\t{{\n\
\t\t\tcase Ffi.Controller.Left:\n\
\t\t\t\tUnityEngine.XR.InputDevices.GetDeviceAtXRNode(UnityEngine.XR.XRNode.LeftHand).SendHapticImpulse(0u, amplitude, duration);\n\
\t\t\t\tbreak;\n\
\t\t\tcase Ffi.Controller.Right:\n\
\t\t\t\tUnityEngine.XR.InputDevices.GetDeviceAtXRNode(UnityEngine.XR.XRNode.RightHand).SendHapticImpulse(0u, amplitude, duration);\n\
\t\t\t\tbreak;\n\
\t\t\t}}\n\
\t\t}}"
    );
    let out = replace_method_anchored(
        &s,
        "A1:64:1:2:97:c04fd39f70efceaf:c04fd39f70efceaf377b6f28:27e82b1aa177b15417dc44cd",
        &new_method,
        "194: SendCallbackPulse",
    )?;
    tree.set(P, out);
    Ok((0,
        "194: Oculus.Haptics.PlayCallback pulses as in Meta's Windows source (Left / Right only)".into(),
    ))
}
