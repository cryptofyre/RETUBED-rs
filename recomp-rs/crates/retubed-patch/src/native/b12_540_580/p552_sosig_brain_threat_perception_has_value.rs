use crate::lib_helpers::replace_once;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::Result;

const N: &str = "552";
const TAG: &str = "// REPAIRED (port/REPAIRS.md #552)";
const REL: &str = "Footlong/Footlong/AI/SosigBrain.cs";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let Some(orig) = tree.get(REL) else {
        return Ok((0, format!("{N}: Footlong not in this tree")));
    };
    if orig.contains(TAG) {
        return Ok((0, format!("{N}: already applied")));
    }
    let old = "\t\t\t\tObsResults? obsResults2 = value;\n\t\t\t\tbool hasValue = obsResults.HasValue;\n\t\t\t\tobsResults = obsResults2;\n";
    let new = format!(
        "\t\t\t\tObsResults? obsResults2 = value;\n\t\t\t\tbool hasValue = obsResults2.HasValue; {TAG}: the observation just picked (Rewind tested the nullable before assigning it)\n\t\t\t\tobsResults = obsResults2;\n"
    );
    let s = replace_once(orig, old, &new, &format!("{N}: anchor"))?;
    tree.set(REL.to_string(), s);
    Ok((
        0,
        format!("{N}: SosigBrain.ThreatPerception updates the main threat"),
    ))
}
