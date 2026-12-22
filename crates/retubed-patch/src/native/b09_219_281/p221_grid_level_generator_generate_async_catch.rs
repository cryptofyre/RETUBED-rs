use crate::lib_helpers::{block_end, resolve_or_literal};
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Result};

const P: &str = "Footlong/Footlong/PCG/GridLevelGenerator.cs";
const TAG: &str = "// REPAIRED (port/REPAIRS.md #221)";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    if !tree.exists(P) {
        return Ok((0, "221: GridLevelGenerator not in the tree".into()));
    }
    let s = tree.get(P).unwrap().to_string();
    if s.contains(TAG) {
        return Ok((0, "221: already applied".into()));
    }

    let sm_needle = resolve_or_literal(
        &s,
        "A1:1182:1:2:58:d51cc8645c113d6f:d51cc8645c113d6fa6d7befa:33b09a7fbe14bcf25f8f0c64",
    )?;
    let d = s
        .find(&sm_needle)
        .ok_or_else(|| anyhow::anyhow!("221: state machine not found"))?;
    let d_brace = d + s[d..]
        .find('{')
        .ok_or_else(|| anyhow::anyhow!("221: state machine opening brace not found"))?;
    let end_sm = block_end(&s, d_brace)?;

    let mn = s[d..]
        .find("private void MoveNext()")
        .map(|off| d + off)
        .ok_or_else(|| anyhow::anyhow!("221: switch not found"))?;
    let sw = s[mn..]
        .find("\t\t\t\tswitch (num)\n")
        .map(|off| mn + off)
        .filter(|&pos| pos <= end_sm)
        .ok_or_else(|| anyhow::anyhow!("221: switch not found"))?;
    let sw_brace = sw + s[sw..]
        .find('{')
        .ok_or_else(|| anyhow::anyhow!("221: switch opening brace not found"))?;
    let sw_end = block_end(&s, sw_brace)?;
    if !s[sw_end..].starts_with("\n\t\t\t\tstatic ref readonly T ILSpyHelper_AsRefReadOnly<T>") {
        bail!("221: switch end not where expected");
    }

    let body = s[sw..sw_end]
        .split('\n')
        .map(|l| {
            if !l.trim().is_empty() {
                format!("\t{l}")
            } else {
                l.to_string()
            }
        })
        .collect::<Vec<_>>()
        .join("\n");

    let replacement = format!(
        "\t\t\t\ttry {TAG}: Roslyn's outer catch (landing pad -> 0x4F88A3C)\n\t\t\t\t{{\n{body}\n\t\t\t\t}}\n\t\t\t\tcatch (Exception CG_ex)\n\t\t\t\t{{\n\t\t\t\t\tCG__1__state = -2;\n\t\t\t\t\tCG_random_5__2 = null;\n\t\t\t\t\tCG_clock_all_5__3 = null;\n\t\t\t\t\tCG_clock_step_5__4 = null;\n\t\t\t\t\tCG_holeCutters_5__5 = null;\n\t\t\t\t\tCG_probes_5__6 = null;\n\t\t\t\t\tCG__t__builder.SetException(CG_ex);\n\t\t\t\t\treturn;\n\t\t\t\t}}"
    );

    let out = format!("{}{}{}", &s[..sw], replacement, &s[sw_end..]);
    tree.set(P, out);
    Ok((0,
        "221: GridLevelGenerator.GenerateAsync (outer catch)".into(),
    ))
}
