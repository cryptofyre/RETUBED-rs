use crate::lib_helpers::replace_once;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::Result;

const TAG: &str = "// REPAIRED (port/REPAIRS.md #502): end - start on every path (join 0x5002F70)";
const REL: &str = "Footlong/Footlong/AI/NavMeshLinkExtension.cs";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let Some(s) = tree.get(REL) else {
        return Ok((0, "502: Footlong not in this tree".to_string()));
    };
    if s.contains(TAG) {
        return Ok((0, "502: already applied".to_string()));
    }
    let old = "A1:591:2:0:70:e9ffb962dee5c53b:8c651a4429b88497f3d242bd:f15569b72b3d01c6f5a3cf8e";
    let new = format!("\t\t\tdirection = new Vector3(end.x - start.x, end.y - start.y, end.z - start.z); {TAG}\n");
    let out = replace_once(s, old, &new, "502: Traverse_Drop anchor")?;
    tree.set(REL.to_string(), out);
    Ok((
        0,
        "502: NavMeshLinkExtension.Traverse_Drop direction = end - start on every path".to_string(),
    ))
}
