use crate::lib_helpers::block_end;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Result};
use regex::Regex;

const N: &str = "558";
const TAG: &str = "// REPAIRED (port/REPAIRS.md #558)";
const REL: &str = "Footlong.Platforms.Meta/ScoreSync.cs";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let Some(orig) = tree.get(REL) else {
        return Ok((0, format!("{N}: no ScoreSync in this build - nothing to do")));
    };
    if orig.contains(TAG) {
        return Ok((0, format!("{N}: already applied")));
    }

    let re_struct = Regex::new(r"\bstruct CG_Await_d__\d+<\w+>\s*:\s*IAsyncStateMachine\s*\{")?;
    let Some(m) = re_struct.find(orig) else {
        bail!("{N}: ScoreSync.Await<T> state machine not found");
    };
    let struct_end = block_end(orig, m.end() - 1)?;
    let slice = &orig[m.end()..struct_end];

    let re_move = Regex::new(r"(?m)^([ \t]*)private void MoveNext\(\)\s*\{")?;
    let ms: Vec<_> = re_move.captures_iter(slice).collect();
    if ms.len() != 1 {
        bail!(
            "{N}: ScoreSync.Await<T> state machine: {} MoveNext bodies",
            ms.len()
        );
    }
    let m0 = ms[0].get(0).unwrap();
    let indent = ms[0].get(1).unwrap().as_str();
    let start = m.end() + m0.start();
    let end = block_end(orig, m.end() + m0.end() - 1)?;
    if !orig[start..end].contains("__Rewind.") {
        return Ok((
            0,
            format!("{N}: ScoreSync.Await<T> state machine recovered cleanly in this build - left as is"),
        ));
    }

    let lines = [
        "private void MoveNext()".to_string(),
        "{".to_string(),
        format!("\t{TAG}: COMPILE ONLY - inert. ScoreSync is the Quest-only platform check (a leaderboard write"),
        "\t// through Oculus.Platform, called by MetaPlatform alone); it never runs on PC (PCVRPlatform). The recovered body".to_string(),
        "\t// (generic class lookups, a delegate built from a code address) cannot compile. As the helper's timeout: the".to_string(),
        "\t// task completes at once with no message.".to_string(),
        "\tCG__1__state = -2;".to_string(),
        "\tCG__t__builder.SetResult(null);".to_string(),
        "}".to_string(),
    ];
    let replacement = lines
        .iter()
        .map(|l| format!("{indent}{l}"))
        .collect::<Vec<_>>()
        .join("\n");

    let s = format!("{}{}{}", &orig[..start], replacement, &orig[end..]);
    tree.set(REL.to_string(), s);
    Ok((
        0,
        format!("{N}: ScoreSync.Await<T> state machine inert (Quest-only, compile only)"),
    ))
}
