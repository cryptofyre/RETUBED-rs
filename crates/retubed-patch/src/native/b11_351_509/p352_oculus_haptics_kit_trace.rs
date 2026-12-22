use crate::lib_helpers::{replace_method_anchored, replace_once, resolve_or_literal};
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Result};

const TAG: &str = "// REPAIRED (port/REPAIRS.md #352)";
const P: &str = "Oculus.Haptics/Oculus/Haptics/Haptics.cs";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let Some(s) = tree.get(P).map(str::to_string) else {
        return Ok((
            0,
            "352: no Oculus.Haptics in the tree - nothing to do".to_string(),
        ));
    };
    if s.contains(TAG) {
        return Ok((0, "352: already applied".to_string()));
    }
    let req = resolve_or_literal(
        &s,
        "A1:64:1:112:22:99cf1bdb4298f398:99cf1bdb4298f398cf926123:bf2ade11548db0e84d328316",
    )?;
    if !s.contains(&req) {
        bail!("352: needs #194 (SendCallbackPulse as Meta's Windows source)");
    }

    let play_old =
        "A1:52:5:0:96:05676449ca281ab1:23167a8882464d8ca548e23e:23167a8882464d8ca548e23e";
    let play_new = format!(
        "\t\t\tSynchronizationContext context2 = syncContext;\n\
\t\t\tPortTrace?.Invoke($\"callback {{controller}} duration {{duration:F4}} amplitude {{amplitude:F3}} context {{(context2 != null)}}\"); {TAG}: kit trace (native thread)\n\
\t\t\tif (context2 == null)\n\
\t\t\t{{\n\
\t\t\t\treturn;\n\
\t\t\t}}"
    );
    let s = replace_once(&s, play_old, &play_new, "352: PlayCallback trace")?;

    let send_sig =
        "A1:64:1:2:97:99cf1bdb4298f398:99cf1bdb4298f398cf926123:27e82b1aa177b15417dc44cd";
    let send_new = format!(
        "\t\tprivate static void SendCallbackPulse(Ffi.Controller controller, float duration, float amplitude) // REPAIRED (port/REPAIRS.md #194): as Meta's Windows source\n\
\t\t{{\n\
\t\t\tbool sent = false; {TAG}: the result, for the kit trace\n\
\t\t\tswitch (controller)\n\
\t\t\t{{\n\
\t\t\tcase Ffi.Controller.Left:\n\
\t\t\t\tsent = UnityEngine.XR.InputDevices.GetDeviceAtXRNode(UnityEngine.XR.XRNode.LeftHand).SendHapticImpulse(0u, amplitude, duration);\n\
\t\t\t\tbreak;\n\
\t\t\tcase Ffi.Controller.Right:\n\
\t\t\t\tsent = UnityEngine.XR.InputDevices.GetDeviceAtXRNode(UnityEngine.XR.XRNode.RightHand).SendHapticImpulse(0u, amplitude, duration);\n\
\t\t\t\tbreak;\n\
\t\t\t}}\n\
\t\t\tPortTrace?.Invoke($\"impulse {{controller}} duration {{duration:F4}} amplitude {{amplitude:F3}} sent {{sent}} frame {{Time.frameCount}}\"); {TAG}: kit trace\n\
\t\t}}\n\
\n\
\t\t{TAG}: PORT (kit) - trace sink, null unless a kit test sets it (called on the runtime's thread and on the main thread)\n\
\t\tpublic static Action<string> PortTrace;\n\
\n\
\t\t{TAG}: PORT (kit) - the native runtime's log to a sink (kept alive: Mono collects an unreferenced delegate)\n\
\t\tprivate static Ffi.LogCallback portLogKeepAlive;\n\
\n\
\t\tpublic static bool PortEnableNativeLog(Action<string> sink)\n\
\t\t{{\n\
\t\t\tif (sink == null || portLogKeepAlive != null)\n\
\t\t\t{{\n\
\t\t\t\treturn false;\n\
\t\t\t}}\n\
\t\t\tportLogKeepAlive = delegate(Ffi.LogLevel level, string message)\n\
\t\t\t{{\n\
\t\t\t\tsink(level.ToString() + \" \" + message);\n\
\t\t\t}};\n\
\t\t\treturn Ffi.initialize_logging(portLogKeepAlive) >= Ffi.Result.Success;\n\
\t\t}}"
    );
    let s = replace_method_anchored(&s, send_sig, &send_new, "352: SendCallbackPulse")?;
    tree.set(P.to_string(), s);
    Ok((
        0,
        "352: Oculus.Haptics - kit trace hooks (PlayCallback / SendCallbackPulse / native log)"
            .to_string(),
    ))
}
