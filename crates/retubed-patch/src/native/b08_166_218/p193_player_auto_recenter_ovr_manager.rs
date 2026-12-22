use crate::lib_helpers::replace_once;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::Result;

const TAG: &str = "// REPAIRED (port/REPAIRS.md #193)";
const P: &str = "Footlong/Footlong/Player.cs";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let Some(s) = tree.get(P) else {
        return Ok((0, "193: no Footlong in the tree - nothing to do".into()));
    };
    let s = s.to_string();
    if s.contains(TAG) {
        return Ok((0, "193: already applied".into()));
    }
    let old = "A1:955:6:0:200:422886fa2ab46a30:9e2079c097b7b43dacd79696:9e2079c097b7b43dacd79696";
    let new_text = format!(
        "\t\t\t\t\t\t\tif (Application.isMobilePlatform) {TAG}: PORT - OVRManager is Rewind's stub on PC (its cctor throws)\n\
\t\t\t\t\t\t\t{{\n\
\t\t\t\t\t\t\t\t_ = OVRManager.instance != null;\n\
\t\t\t\t\t\t\t\tif (OVRManager.display != null)\n\
\t\t\t\t\t\t\t\t{{\n\
\t\t\t\t\t\t\t\t\tOVRManager.display.RecenterPose();\n\
\t\t\t\t\t\t\t\t}}\n\
\t\t\t\t\t\t\t\tOVRManager.GetCurrentInputSubsystem()?.TryRecenter();\n\
\t\t\t\t\t\t\t}}\n\
\t\t\t\t\t\t\telse\n\
\t\t\t\t\t\t\t{{\n\
\t\t\t\t\t\t\t\t{TAG}: the same members on PC - instance / display null, GetCurrentInputSubsystem() (0x8B27554) the first XRInputSubsystem\n\
\t\t\t\t\t\t\t\tList<XRInputSubsystem> pcInputSubsystems = new List<XRInputSubsystem>();\n\
\t\t\t\t\t\t\t\tSubsystemManager.GetSubsystems(pcInputSubsystems);\n\
\t\t\t\t\t\t\t\tif (pcInputSubsystems.Count >= 1)\n\
\t\t\t\t\t\t\t\t{{\n\
\t\t\t\t\t\t\t\t\tpcInputSubsystems[0].TryRecenter();\n\
\t\t\t\t\t\t\t\t}}\n\
\t\t\t\t\t\t\t}}"
    );
    let out = replace_once(&s, old, &new_text, "193: AutoRecenter OVRManager block")?;
    tree.set(P, out);
    Ok((0,
        "193: Player.AutoRecenter - the OVRManager block on PC (first XRInputSubsystem TryRecenter)".into(),
    ))
}
