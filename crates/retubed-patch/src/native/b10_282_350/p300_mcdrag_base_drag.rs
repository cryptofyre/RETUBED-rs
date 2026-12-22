use crate::lib_helpers::{replace_once, resolve_or_literal};
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Result};

const P: &str = "Footlong.Ballistics/Footlong/Ballistics/McDrag.cs";
const TAG: &str = "// REPAIRED (port/REPAIRS.md #300)";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let Some(orig) = tree.get(P) else {
        return Ok((
            0,
            "300: no Footlong.Ballistics in the tree - nothing to do".into(),
        ));
    };
    if orig.contains(TAG) {
        return Ok((0, "300: already applied".into()));
    }
    let chk1 = resolve_or_literal(
        orig,
        "A1:116:1:4:50:e9c2f88dd14b293c:e9c2f88dd14b293cc111e155:0acdd8fb2cec74cabafb537a",
    )?;
    let chk2 = resolve_or_literal(
        orig,
        "A1:115:1:4:25:77e4656f9b0e418d:77e4656f9b0e418d5fb50042:91977521821458d7d0f6224a",
    )?;
    if orig.matches(&chk1).count() != 1 || orig.matches(&chk2).count() != 1 {
        bail!("300: num4 is no longer the bits of num2 * num2");
    }
    let s = replace_once(
        orig,
        "A1:319:1:0:63:e7ad57a09b22fae6:e7ad57a09b22fae666498508:e7ad57a09b22fae666498508",
        &format!(
            "\t\t\tfloat num79 = num44 / BitConverter.Int32BitsToSingle((int)num4); {TAG}: M^2 on every path ([sp+0x30], 0x4BABCF4); `value` was set on the subsonic branch only"
        ),
        "300: base-drag division",
    )?;
    tree.set(P, s);
    Ok((0,
        "300: McDrag.EvaluateDragCoefficient - base drag / M^2 on the supersonic path too".into(),
    ))
}
