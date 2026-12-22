use crate::lib_helpers::replace_once;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{Context, Result};

const P: &str = "Footlong/Footlong/HandCollider.cs";
const TAG: &str = "// REPAIRED (port/REPAIRS.md #127)";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let s = tree
        .get(P)
        .with_context(|| format!("127: missing {P}"))?
        .to_string();
    if s.contains(TAG) {
        return Ok((0, "127: already applied".to_string()));
    }
    let s = replace_once(
        &s,
        "A1:329:4:0:69:293606ef12bbe2f3:8d419ef738c0fb588e8ea3f2:8d419ef738c0fb588e8ea3f2",
        &format!(
            "\t\t\t\t\tnum = ((!flag3) ? 10000f : 100f); {TAG}: the linear velocity limit on this path too (was 0)\n\
\t\t\t\t\tx2 = num14;\n\
\t\t\t\t\ty2 = num15;\n\
\t\t\t\t\tz2 = num16;\n\
\t\t\t\t\tgoto IL_092a;"
        ),
        "127: HandCollider unclamped angular path",
    )?;
    tree.set(P, s);
    Ok((
        0,
        "127: HandCollider linear velocity limit restored on the unclamped-rotation path"
            .to_string(),
    ))
}
