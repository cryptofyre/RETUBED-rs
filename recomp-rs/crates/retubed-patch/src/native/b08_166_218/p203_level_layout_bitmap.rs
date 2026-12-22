use crate::lib_helpers::{replace_once, resolve_or_literal};
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Result};

const P: &str = "Footlong/Footlong/PCG/LevelLayoutCreatorBitmap.cs";
const TAG: &str = "// REPAIRED (port/REPAIRS.md #203)";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let Some(s) = tree.get(P) else {
        return Ok((0, "203: LevelLayoutCreatorBitmap not in the tree".into()));
    };
    let mut s = s.to_string();
    if s.contains(TAG) {
        return Ok((0, "203: already applied".into()));
    }

    // 1. the pixel scan's false path: a dead register move
    s = replace_once(
        &s,
        "A1:181:5:0:106:32f5664cefd0dfa2:ecc0e3e4e6d3407cd804da70:9c6db21d8afd65e96e35a965",
        &format!(
            "\t\t\t\t\t\t\t\t\t{TAG}: the false path does nothing (Rewind's dead `list2 = Reference(flag)` move dropped)\n"
        ),
        "203: pixel scan false path",
    )?;

    // 2. the random walk's receivers
    s = replace_once(
        &s,
        "A1:226:1:0:191:60a9bab4b7e28e9b:60a9bab4b7e28e9bf031ffab:60a9bab4b7e28e9bf031ffab",
        &format!(
            "\t\t\t\t\t\t\t\t\tCG__8__1.cellsToFill.Remove(item2); {TAG}: Remove(current), then RandomWalk on the creator\n\
\t\t\t\t\t\t\t\t\tbool flag2 = levelLayoutCreatorBitmap.CG_CreateLevelLayout_g__RandomWalk_11_2(out next, false, ref CG__8__1, ref obj); {TAG}"
        ),
        "203: first RandomWalk",
    )?;
    s = replace_once(
        &s,
        "A1:241:1:0:152:0c7cf14ce139090f:0c7cf14ce139090f911a5d28:0c7cf14ce139090f911a5d28",
        &format!(
            "\t\t\t\t\t\t\t\t\tif (levelLayoutCreatorBitmap.CG_CreateLevelLayout_g__RandomWalk_11_2(out next, true, ref CG__8__1, ref obj)) {TAG}: the receiver is the creator"
        ),
        "203: second RandomWalk",
    )?;

    // 3. CanMove's CreateHall receiver
    s = replace_once(
        &s,
        "A1:608:1:0:166:db6461f25740d76a:db6461f25740d76abe71e2ff:db6461f25740d76abe71e2ff",
        &format!(
            "\t\t\tif (canConnectToExisting && CG_CreateLevelLayout_g__CreateHall_11_0(cell.x, cell.y, ref P_2)) {TAG}: the receiver is this"
        ),
        "203: CanMove CreateHall",
    )?;

    // 4. PreBakeHallLighting: the light's color is the pixel's
    let a_start = resolve_or_literal(
        &s,
        "A1:439:1:0:71:9f0bb16eeb48b6d3:9f0bb16eeb48b6d338f2fa2a:9f0bb16eeb48b6d338f2fa2a",
    )?;
    let a_end = resolve_or_literal(
        &s,
        "A1:444:1:0:40:99d75f5313e22806:99d75f5313e228060e2d5a85:85c556b5b9845824c38412f6",
    )?;
    let Some(i) = s.find(&a_start) else {
        bail!("203: hall light color not found");
    };
    let Some(j_pos) = s[i..].find(&a_end).map(|x| i + x) else {
        bail!("203: hall light color not found");
    };
    if s.matches("__struct_bits(t109)").count() != 3 {
        bail!("203: hall light color not found");
    }
    let j = s[j_pos..]
        .find('\n')
        .map(|x| j_pos + x + 1)
        .ok_or_else(|| anyhow::anyhow!("203: hall light color missing newline"))?;
    let block = &s[i..j];
    let nlines = block.matches('\n').count();
    if nlines != 6 {
        bail!("203: hall light color block has {nlines} lines");
    }
    let repl4 = format!(
        "\t\t\t\t\t\t\t\t\t\t\t\thallLight.color = color; {TAG}: Color32 -> Color (bytes / 255f, NEON at 0x4F96E88)\n"
    );
    s = format!("{}{}{}", &s[..i], repl4, &s[j..]);

    tree.set(P, s);
    Ok((0,
        "203: LevelLayoutCreatorBitmap (pixel scan, random-walk receivers, CanMove, hall light color)".into(),
    ))
}
