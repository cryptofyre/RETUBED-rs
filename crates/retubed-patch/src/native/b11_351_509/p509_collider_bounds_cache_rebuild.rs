use crate::lib_helpers::replace_once;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::Result;

const TAG: &str = "// REPAIRED (port/REPAIRS.md #509)";
const REL: &str = "Footlong/Footlong/ColliderBoundsCache.cs";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let Some(s) = tree.get(REL) else {
        return Ok((0, "509: Footlong not in this tree".to_string()));
    };
    if s.contains(TAG) {
        return Ok((0, "509: already applied".to_string()));
    }
    let old = "A1:375:5:0:175:4a938e1fc2c06b68:105d1406e059fdc689965310:d80e1d96882c144b3a449a06";
    let new = format!(
        "\t\t\tBounds localBounds = LocalBounds;\n\
\t\t\tlocalBounds.center = new Vector3(x7, y7, z5);\n\
\t\t\tLocalBounds = localBounds; {TAG}: str d11 / str s12 -> [x19, #0x20] @0x4D45D30\n\
\t\t\tBounds localBounds2 = LocalBounds;\n\
\t\t\tlocalBounds2.extents = new Vector3(x8, y8, z6);\n\
\t\t\tLocalBounds = localBounds2; {TAG}: stur d10 / str s13 -> [x19, #0x2c] @0x4D45D40\n"
    );
    let out = replace_once(s, old, &new, "509: ColliderBoundsCache.Rebuild anchor")?;
    tree.set(REL.to_string(), out);
    Ok((
        0,
        "509: ColliderBoundsCache.Rebuild stores LocalBounds".to_string(),
    ))
}
