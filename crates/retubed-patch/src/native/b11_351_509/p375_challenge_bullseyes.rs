use crate::lib_helpers::resolve_or_literal;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Result};

const TAG: &str = "// REPAIRED (port/REPAIRS.md #375)";
const P: &str = "Footlong/Challenge_Manager.cs";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let Some(mut s) = tree.get(P).map(str::to_string) else {
        return Ok((0, "375: Footlong not in this tree".to_string()));
    };
    if s.contains(TAG) {
        return Ok((0, "375: already applied".to_string()));
    }
    let method_needle = resolve_or_literal(
        &s,
        "A1:2463:1:1:47:e71ca09963d04b6c:e71ca09963d04b6cbd1d1556:eb17aeacbff6881d091b2c4a",
    )?;
    let Some(i) = s.find(&method_needle) else {
        bail!("375: ApplyProgrammaticBullseyes not found");
    };

    let edits = [
        (
            "A1:2519:1:9:81:f8a7cfd2e767a0e8:f8a7cfd2e767a0e869e0a0ba:40deb44b82b36537dc97a3b3",
            format!("((TargetMovement.MoveBehavior)current).IndexOffsetFraction = num6; {TAG}: +0x18 (0x4C0F994)"),
        ),
        (
            "A1:2522:1:9:81:5ba05acb7a0ffbcb:5ba05acb7a0ffbcb4ade928e:8baa0ec2d7a3c8ba4ced0fbe",
            format!("((TargetMovement.MoveBehavior)current).IndexOffsetFraction = num8; {TAG}: +0x18 (0x4C0F9C4)"),
        ),
        (
            "A1:2523:1:9:104:0b195548eb156e97:0b195548eb156e9738aeb51a:99343dab640a62f97192747b",
            format!("((TargetMovement.MoveBehavior)current).Tick = (num8 + num8) * 3.1415927f; {TAG}: +0x44 (0x4C0F9CC)"),
        ),
    ];

    for (old, new) in edits {
        let needle = resolve_or_literal(&s, old)?;
        if s.matches(&needle).count() != 1 || s.find(&needle).is_none_or(|p| p < i) {
            bail!("375: expected text not found once: {}", &old[..old.len().min(60)]);
        }
        s = s.replace(&needle, &new);
    }
    tree.set(P.to_string(), s);
    Ok((
        0,
        "375: Challenge_Manager.ApplyProgrammaticBullseyes writes IndexOffsetFraction / Tick"
            .to_string(),
    ))
}
