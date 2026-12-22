use crate::lib_helpers::replace_once;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::Result;

const TAG: &str = "// REPAIRED (port/REPAIRS.md #507): ldr q0, [x0] @0x4BCF090 copies center.y";
const REL: &str = "Footlong.Ballistics/Footlong/Ballistics/VfxTrailRenderSystem.cs";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let Some(s) = tree.get(REL) else {
        return Ok((0, "507: Footlong.Ballistics not in this tree".to_string()));
    };
    if s.contains(TAG) {
        return Ok((0, "507: already applied".to_string()));
    }
    let old = "A1:357:2:7:149:73f8b2a181304c6d:437d18f27572e38b07b18506:3d6171342d95728d625293b0";
    let new = format!(
        "item.center = new Vector3(BitConverter.Int32BitsToSingle(entityStartIndex), valueRO.Value.center.y, z); {TAG}\n"
    );
    let out = replace_once(s, old, &new, "507: VfxTrailRenderSystem.OnUpdate anchor")?;
    tree.set(REL.to_string(), out);
    Ok((
        0,
        "507: VfxTrailRenderSystem.OnUpdate keeps each trail bounds center.y".to_string(),
    ))
}
