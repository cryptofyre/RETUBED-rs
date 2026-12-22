use crate::lib_helpers::replace_once;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::Result;

const TAG: &str = "// REPAIRED (port/REPAIRS.md #351)";
const P: &str = "Footlong/Footlong/Haptic.cs";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let Some(s) = tree.get(P) else {
        return Ok((0, "351: no Footlong in the tree - nothing to do".to_string()));
    };
    if s.contains(TAG) {
        return Ok((0, "351: already applied".to_string()));
    }
    let old = "A1:215:2:0:184:bd5dcb9b52d4b216:a7daf5025cb16902e43770d5:a7daf5025cb16902e43770d5";
    let new = format!(
        "\t\t\t\t\t{TAG}: the game's duration as on Quest - 0 reaches the runtime as XR_MIN_HAPTIC_DURATION (Unity OpenXR provider 0xB4F48)\n\
\t\t\t\t\tbool sent = xrDevice.SendHapticImpulse(0u, num, duration);\n\
\t\t\t\t\tPortTrace?.Invoke($\"impulse sent {{sent}} amplitude {{num}} duration {{duration}} hand {{handedness}}\"); {TAG}: kit trace"
    );
    let out = replace_once(s, old, &new, "351: PC impulse line")?;
    tree.set(P.to_string(), out);
    Ok((
        0,
        "351: Haptic.PlayHaptic(amplitude, duration) on PC - duration unchanged (0 = the runtime's shortest pulse, as on Quest)".to_string(),
    ))
}
