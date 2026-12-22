use crate::lib_helpers::replace_once;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::Result;

const P: &str = "Assembly-CSharp/GraphicsSetter.cs";
const TAG: &str = "// REPAIRED (port/REPAIRS.md #315)";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let Some(orig) = tree.get(P) else {
        return Ok((
            0,
            "315: no Assembly-CSharp in the tree - nothing to do".into(),
        ));
    };
    if orig.contains(TAG) {
        return Ok((0, "315: already applied".into()));
    }
    let s = replace_once(
        orig,
        "A1:44:2:0:77:03a816dda9f1feac:dc6097ad9cf4ad2939e79524:dc6097ad9cf4ad2939e79524",
        &format!(
            "\t\tDebug.Log(\"[GraphicsSetter] Set Unity graphics settings\");\n\
\t\tif (!Application.isMobilePlatform) {TAG}: PORT - OVRManager (Meta's XR manager) is never initialized on PC; the wait below only logs\n\
\t\t{{\n\
\t\t\tyield break;\n\
\t\t}}\n\
\t\tint tries = 0;"
        ),
        "315: GraphicsSetter wait anchor",
    )?;
    tree.set(P, s);
    Ok((0,
        "315: GraphicsSetter - no OVRManager wait on PC".into(),
    ))
}
