use crate::lib_helpers::replace_once;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::Result;

const N: &str = "551";
const TAG: &str = "// REPAIRED (port/REPAIRS.md #551)";
const REL: &str = "Footlong/Footlong/ColliderBoundsCache.cs";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let Some(orig) = tree.get(REL) else {
        return Ok((0, format!("{N}: Footlong not in this tree")));
    };
    if orig.contains(TAG) {
        return Ok((0, format!("{N}: already applied")));
    }
    let old = "\t\t\tMatrix4x4 matrix4 = matrix4x * localToWorldMatrix;\n";
    let new = format!(
        "\t\t\tMatrix4x4 matrix4 = bodyWorldToLocal * localToWorldMatrix; {TAG}: the by-value argument, all 16 fields (Rewind sent the first 24 bytes into a dead Bounds local)\n"
    );
    let s = replace_once(orig, old, &new, &format!("{N}: anchor"))?;
    tree.set(REL.to_string(), s);
    Ok((
        0,
        format!("{N}: ColliderBoundsCache.CalculateLocalBounds multiplies the whole body matrix"),
    ))
}
