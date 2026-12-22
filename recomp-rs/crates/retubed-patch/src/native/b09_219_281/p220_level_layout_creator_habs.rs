use crate::lib_helpers::{block_end, resolve_or_literal};
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Result};
use regex::{Captures, Regex};

const P: &str = "Footlong/Footlong/PCG/LevelLayoutCreatorHabs.cs";
const TAG: &str = "// REPAIRED (port/REPAIRS.md #220)";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    if !tree.exists(P) {
        return Ok((0, "220: LevelLayoutCreatorHabs not in the tree".into()));
    }
    let mut s = tree.get(P).unwrap().to_string();
    if s.contains(TAG) {
        return Ok((0, "220: already applied".into()));
    }

    // 1. the boxed tileset casts
    let pat = Regex::new(
        r"(?m)^([^\n]*)\(HallwayTileset\)\(object\)levelLayoutCreatorHabs\.(hallTilesetUpper|hallTilesetLower)([^\n]*)$",
    )?;
    let n = pat.find_iter(&s).count();
    if n != 11 {
        bail!("220: boxed tileset casts: {n}, expected 11");
    }
    s = pat
        .replace_all(&s, |caps: &Captures<'_>| {
            format!(
                "{}(HallwayTileset)levelLayoutCreatorHabs.{}{} {TAG}: op_Implicit, not a boxed cast",
                &caps[1], &caps[2], &caps[3]
            )
        })
        .into_owned();

    // 2. the outer catch of the async lowering
    let sm_needle = resolve_or_literal(
        &s,
        "A1:74:1:2:62:925851d1ac76a42e:925851d1ac76a42e833a300f:c9d902d324e77d9f5b9dd2ae",
    )?;
    let d = s
        .find(&sm_needle)
        .ok_or_else(|| anyhow::anyhow!("220: state machine not found"))?;
    let d_brace = d + s[d..]
        .find('{')
        .ok_or_else(|| anyhow::anyhow!("220: state machine opening brace not found"))?;
    let end_sm = block_end(&s, d_brace)?;

    let sw_needle = resolve_or_literal(
        &s,
        "A1:220:2:0:19:bd17a784fc0e3dce:da0063e76374cc4fd7c05e54:f67553ecdc2c098540bd0f6a",
    )?;
    let sw = s[d..]
        .find(&sw_needle)
        .map(|off| d + off)
        .filter(|&pos| pos <= end_sm)
        .ok_or_else(|| anyhow::anyhow!("220: switch not found"))?;
    let sw_brace = sw + s[sw..]
        .find('{')
        .ok_or_else(|| anyhow::anyhow!("220: switch opening brace not found"))?;
    let sw_end = block_end(&s, sw_brace)?;
    if !s[sw_end..].starts_with("\n\t\t\t\tthrow new NullReferenceException();") {
        bail!("220: switch end not where expected");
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
        "\t\t\t\ttry {TAG}: Roslyn's outer catch (landing pads -> 0x4FA0000)\n\t\t\t\t{{\n{body}\n\t\t\t\t}}\n\t\t\t\tcatch (Exception CG_ex)\n\t\t\t\t{{\n\t\t\t\t\tCG__1__state = -2;\n\t\t\t\t\tCG__8__1 = null;\n\t\t\t\t\tCG_layer0_5__2 = null;\n\t\t\t\t\tCG_layer2_5__3 = null;\n\t\t\t\t\tCG_verticalRoom0_5__4 = null;\n\t\t\t\t\tCG_startBranchRooms_5__5 = null;\n\t\t\t\t\tCG_sideHabRoomA_5__6 = null;\n\t\t\t\t\tCG_sideHabRoomB_5__7 = null;\n\t\t\t\t\tCG_verticalRoom1Center_5__8 = null;\n\t\t\t\t\tCG_verticalRoom1Side_5__9 = null;\n\t\t\t\t\tCG_endHabRooms_5__10 = null;\n\t\t\t\t\tCG_hallCoords_5__12 = null;\n\t\t\t\t\tCG__t__builder.SetException(CG_ex);\n\t\t\t\t\treturn;\n\t\t\t\t}}"
    );

    let out = format!("{}{}{}", &s[..sw], replacement, &s[sw_end..]);
    tree.set(P, out);
    Ok((0,
        "220: LevelLayoutCreatorHabs.CreateLevelLayout (11 tileset conversions, outer catch)".into(),
    ))
}
