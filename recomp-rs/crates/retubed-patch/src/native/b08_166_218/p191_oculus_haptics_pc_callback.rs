use crate::lib_helpers::{replace_method_anchored, replace_once};
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::Result;

const TAG: &str = "// REPAIRED (port/REPAIRS.md #191)";
const H: &str = "Oculus.Haptics/Oculus/Haptics/Haptics.cs";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let Some(h) = tree.get(H) else {
        return Ok((0, "191: no Oculus.Haptics in the tree - nothing to do".into()));
    };
    let mut h = h.to_string();
    if h.contains(TAG) {
        return Ok((0, "191: already applied".into()));
    }

    h = replace_once(
        &h,
        "A1:64:2:0:144:80c9596cbacd1c79:bfcbd7e040597bb915695002:bfcbd7e040597bb915695002",
        &format!(
            "\t\t\t\tFfi.HapticsSdkPlayCallback playCallback = PlayCallback;\n\
\t\t\t\tplayCallbackKeepAlive = playCallback; {TAG}: PORT - Mono: the native runtime keeps calling it\n\
\t\t\t\tFfi.Result result = Ffi.initialize_with_callback_backend((nint)0, playCallback);"
        ),
        "191: EnsureInitialized callback",
    )?;

    let new_callback = format!(
        "\t\t{TAG}: PORT - the delegate handed to the native runtime (Mono collects an unreferenced one)\n\
\t\tprivate static Ffi.HapticsSdkPlayCallback playCallbackKeepAlive;\n\
\n\
\t\t[MonoPInvokeCallback(typeof(Ffi.HapticsSdkPlayCallback))]\n\
\t\tprivate static void PlayCallback(IntPtr context, Ffi.Controller controller, float duration, float amplitude)\n\
\t\t{{\n\
\t\t\t{TAG}: PORT - empty in the Quest build (0x8A67110: ret); on PC the callback backend's pulses, on the main thread\n\
\t\t\tSynchronizationContext context2 = syncContext;\n\
\t\t\tif (context2 == null)\n\
\t\t\t{{\n\
\t\t\t\treturn;\n\
\t\t\t}}\n\
\t\t\tcontext2.Post(delegate\n\
\t\t\t{{\n\
\t\t\t\tSendCallbackPulse(controller, duration, amplitude);\n\
\t\t\t}}, null);\n\
\t\t}}\n\
\n\
\t\t{TAG}: PORT - one OpenXR haptic impulse per pulse\n\
\t\tprivate static void SendCallbackPulse(Ffi.Controller controller, float duration, float amplitude)\n\
\t\t{{\n\
\t\t\tif (controller != Ffi.Controller.Right)\n\
\t\t\t{{\n\
\t\t\t\tUnityEngine.XR.InputDevice left = UnityEngine.XR.InputDevices.GetDeviceAtXRNode(UnityEngine.XR.XRNode.LeftHand);\n\
\t\t\t\tif (left.isValid)\n\
\t\t\t\t{{\n\
\t\t\t\t\tleft.SendHapticImpulse(0u, amplitude, duration);\n\
\t\t\t\t}}\n\
\t\t\t}}\n\
\t\t\tif (controller != Ffi.Controller.Left)\n\
\t\t\t{{\n\
\t\t\t\tUnityEngine.XR.InputDevice right = UnityEngine.XR.InputDevices.GetDeviceAtXRNode(UnityEngine.XR.XRNode.RightHand);\n\
\t\t\t\tif (right.isValid)\n\
\t\t\t\t{{\n\
\t\t\t\t\tright.SendHapticImpulse(0u, amplitude, duration);\n\
\t\t\t\t}}\n\
\t\t\t}}\n\
\t\t}}"
    );
    h = replace_method_anchored(
        &h,
        "A1:46:1:2:108:cb7c3c6149451d59:cb7c3c6149451d59ec42196a:79e1daf64202064c00448ac0",
        &new_callback,
        "191: PlayCallback",
    )?;

    tree.set(H, h);
    Ok((0,
        "191: Oculus.Haptics - callback delegate kept alive, PC PlayCallback (OpenXR impulse on the main thread)".into(),
    ))
}
