use crate::lib_helpers::resolve_or_literal;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Result};

const TAG: &str = "// REPAIRED (port/REPAIRS.md #381)";
const P: &str = "Footlong/Footlong/GrabPoint.cs";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let Some(s) = tree.get(P) else {
        return Ok((0, "381: Footlong not in this tree".to_string()));
    };
    if s.contains(TAG) {
        return Ok((0, "381: already applied".to_string()));
    }
    let sig = resolve_or_literal(
        s,
        "A1:1023:1:2:47:105a8267e46ae7c4:105a8267e46ae7c481e8340a:7cc5f3b2149e12f1ab599975",
    )?;
    let Some(i) = s.find(&sig) else {
        bail!("381: AlignShapeOffset not found");
    };
    let old = "\t\t\tIL_10ed:\n\
\t\t\tPose reference__unset = default;\n\
\t\t\tref Pose reference = ref reference__unset; // REPAIRED (port/REPAIRS.md #040)\n";
    let Some(j_rel) = s[i..].find(old) else {
        bail!("381: the IL_10ed declaration is not there exactly once");
    };
    if s.matches(old).count() != 1 {
        bail!("381: the IL_10ed declaration is not there exactly once");
    }
    let j = i + j_rel;
    let s = format!("{}\t\t\tIL_10ed:\n{}", &s[..j], &s[j + old.len()..]);

    let head = "\t\t\tVector3 euler = default;\n";
    let Some(k_rel) = s[i..].find(head) else {
        bail!("381: method head not as expected");
    };
    let k = i + k_rel;
    if k > i + 400 {
        bail!("381: method head not as expected");
    }
    let out = format!(
        "{}\t\t\tPose reference__unset = default;\n\
\t\t\tref Pose reference = ref reference__unset; {TAG}: declared once, before the jumps to IL_10ed\n{}",
        &s[..k],
        &s[k..]
    );
    tree.set(P.to_string(), out);
    Ok((
        0,
        "381: GrabPoint.AlignShapeOffset stores the shape-offset rotation".to_string(),
    ))
}
