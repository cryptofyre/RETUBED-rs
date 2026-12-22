use crate::lib_helpers::resolve_or_literal;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Result};

const TAG: &str = "// REPAIRED (port/REPAIRS.md #372)";
const P: &str = "Footlong/Footlong/AI/SosigLink.cs";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let Some(s) = tree.get(P) else {
        return Ok((0, "372: Footlong not in this tree".to_string()));
    };
    if s.contains(TAG) {
        return Ok((0, "372: already applied".to_string()));
    }
    let start_needle = resolve_or_literal(
        s,
        "A1:1622:1:2:41:9973bb14de45d41d:9973bb14de45d41dd3a8f2d0:794d250c0a3aa0805506de11",
    )?;
    let Some(i) = s.find(&start_needle) else {
        bail!("372: UpdateCut not found");
    };
    let end_needle = resolve_or_literal(
        s,
        "A1:2006:2:0:34:e3b0c44298fc1c14:08160309952411d3dbec9699:7403c052174d02f513922899",
    )?;
    let Some(end_rel) = s[i..].find(&end_needle) else {
        bail!("372: UpdateCut not found");
    };
    let end = i + end_rel;

    let mut body = s[i..end].to_string();
    let edits = [
        (
            "float getSlicePos = cut.GetSlicePos;\n",
            format!(
                "float getSlicePos = cut.GetSlicePos;\n\t\t\t\t\t\t\tnum = getSlicePos; {TAG}: the one call (0x5055A98), kept at sp+0x80\n"
            ),
        ),
        (
            "A1:1738:1:11:32:81a0f88b3b325566:81a0f88b3b325566bf264f79:904e4ee3ab2c990427d54bb1",
            format!("maxSliceLeft2 = getSlicePos; {TAG}: reloaded from sp+0x80 (0x5055BB4)"),
        ),
        (
            "A1:1875:2:10:23:05fb6947afa81849:e4285af990d2d06d426098ec:45e3d76434a4838415d91161",
            format!("{TAG}: (the slice position is already in num)\n"),
        ),
    ];
    for (old, new) in edits {
        let needle = resolve_or_literal(&body, old)?;
        if body.matches(&needle).count() != 1 {
            bail!("372: expected once in UpdateCut: {}", old.trim());
        }
        body = body.replace(&needle, &new);
    }
    let out = format!("{}{}{}", &s[..i], body, &s[end..]);
    tree.set(P.to_string(), out);
    Ok((
        0,
        "372: SosigLink.UpdateCut uses its one slice position".to_string(),
    ))
}
