use crate::lib_helpers::replace_once;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{Context, Result};

const P: &str = "Footlong/Footlong/PROcclusion/PROcclusion.cs";
const TAG: &str = "// REPAIRED (port/REPAIRS.md #131)";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let s = tree
        .get(P)
        .with_context(|| format!("131: missing {P}"))?
        .to_string();
    if s.contains(TAG) {
        return Ok((0, "131: already applied".to_string()));
    }
    let s = replace_once(
        &s,
        "A1:21:6:0:199:8a11fcd91516c96e:0ca02250d67d829d8e29e180:0ca02250d67d829d8e29e180",
        &format!(
            "\t\t\t\tVector3 vector = cam.transform.position;\n\
\t\t\t\tposition = vector;\n\
\t\t\t\tVector3 vector2 = cam.transform.forward;\n\
\t\t\t\tforward = vector2;\n\
\t\t\t\tMatrix4x4 matrix4x = cam.projectionMatrix; {TAG}: the multiply's left operand (was default: all zero)"
        ),
        "131: View(Camera) projection read",
    )?;
    tree.set(P, s);
    Ok((
        0,
        "131: PROcclusion.View(Camera) worldToClip = projection * worldToCamera".to_string(),
    ))
}
