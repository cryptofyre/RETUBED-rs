use crate::lib_helpers::replace_once;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::Result;

const TAG: &str = "// REPAIRED (port/REPAIRS.md #506): stp s1, s0 / str s8 @0x4EA7960 on every path";
const REL: &str = "Footlong/Footlong/StripperClipSocket.cs";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let Some(s) = tree.get(REL) else {
        return Ok((0, "506: Footlong not in this tree".to_string()));
    };
    if s.contains(TAG) {
        return Ok((0, "506: already applied".to_string()));
    }
    let old = "A1:405:2:0:45:986587c878bea15c:509fc4665e647c1201fdcfc2:d7beb243c4cd44fa2563b7ff";
    let new = format!("\t\t\t_posPrev = new Vector3(position.x, position.y, position.z); {TAG}\n");
    let out = replace_once(s, old, &new, "506: StripperClipSocket.Update anchor")?;
    tree.set(REL.to_string(), out);
    Ok((
        0,
        "506: StripperClipSocket.Update stores the socket position as _posPrev on every path"
            .to_string(),
    ))
}
