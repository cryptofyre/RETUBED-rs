use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Result};
use regex::Regex;

const N: &str = "580";
const P: &str = "Footlong/Footlong/TimeManager.cs";
const TAG: &str = "// PORT (port/REPAIRS.md #580)";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let Some(orig) = tree.get(P) else {
        return Ok((0, format!("{N}: TimeManager not in this tree - skipped")));
    };
    if orig.contains(TAG) {
        return Ok((0, format!("{N}: already applied")));
    }

    let mut s = orig.to_string();
    let nl = if s.contains("\r\n") { "\r\n" } else { "\n" };

    let re_assign = Regex::new(r"(?m)^([ \t]*)FixedUnscaledDeltaTime\s*=\s*1f\s*/\s*(\w+);")?;
    let assign_matches: Vec<_> = re_assign.captures_iter(&s).collect();
    if assign_matches.len() != 1 {
        bail!(
            "{N}: expected one FixedUnscaledDeltaTime assignment, found {}",
            assign_matches.len()
        );
    }

    let re_pause = Regex::new(r"(?m)^([ \t]*)public void Pause\(\)")?;
    let pause_matches: Vec<_> = re_pause.captures_iter(&s).collect();
    if pause_matches.len() != 1 {
        bail!(
            "{N}: expected one public void Pause() declaration, found {}",
            pause_matches.len()
        );
    }

    let am_start = assign_matches[0].get(0).unwrap().start();
    let am_ind = assign_matches[0].get(1).unwrap().as_str();
    let am_var = assign_matches[0].get(2).unwrap().as_str();

    let pm_start = pause_matches[0].get(0).unwrap().start();
    let pm_ind = pause_matches[0].get(1).unwrap().as_str();

    let clamp_line = format!(
        "{am_ind}if (PortPhysicsRateCap >= 71f && {am_var} > PortPhysicsRateCap) {am_var} = PortPhysicsRateCap; {TAG}: optional physics rate cap (0 = Display Hz){nl}"
    );
    let field_lines = format!(
        "{pm_ind}{TAG}: optional upper bound on the physics step rate in Hz (0 = Display Hz, uncapped; values >= 71 cap FixedUnscaledDeltaTime without changing display refresh rate){nl}{pm_ind}public static float PortPhysicsRateCap;{nl}{nl}"
    );

    if pm_start > am_start {
        s.insert_str(pm_start, &field_lines);
        s.insert_str(am_start, &clamp_line);
    } else {
        s.insert_str(am_start, &clamp_line);
        s.insert_str(pm_start, &field_lines);
    }

    tree.set(P.to_string(), s);
    Ok((
        0,
        format!("{N}: TimeManager optional physics rate cap (PortPhysicsRateCap)"),
    ))
}
