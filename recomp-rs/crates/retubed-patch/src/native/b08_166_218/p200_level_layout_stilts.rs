use crate::lib_helpers::{block_end, replace_once, resolve_or_literal};
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Result};

const P: &str = "Footlong/Footlong/PCG/LevelLayoutCreatorStilts.cs";
const TAG: &str = "// REPAIRED (port/REPAIRS.md #200)";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let Some(s) = tree.get(P) else {
        return Ok((0, "200: LevelLayoutCreatorStilts not in the tree".into()));
    };
    let mut s = s.to_string();
    if s.contains(TAG) {
        return Ok((0, "200: already applied".into()));
    }

    // 1. the end room's vertical position: the last layer's
    s = replace_once(
        &s,
        r#"levelLayoutCreatorStilts.endRoom = LevelLayoutUtils.CreateRoomPlan(roomProfile, worldPosition3, level3, __Rewind.Opaque<int>("__load4((__load8(__address((__address(__reference_arithmetic((t505 + (((conv.u8(t505.Length) << 32) + -4294967296L) >> 29)))) + 32L))) + 24L))"), 0);"#,
        &format!(
            "levelLayoutCreatorStilts.endRoom = LevelLayoutUtils.CreateRoomPlan(roomProfile, worldPosition3, level3, layers3[layers3.Length - 1].verticalPosition, 0); {TAG}: the last layer's verticalPosition"
        ),
        "200: end room vertical position",
    )?;

    // 2. the stilt room moved so its first entrance sits on the planned door position
    let a2 = resolve_or_literal(
        &s,
        "A1:823:1:6:90:8409954cd47a9c20:8409954cd47a9c202c1af638:7a920e17848e2c035741f735",
    )?;
    let Some(i) = s.find(&a2) else {
        bail!("200: stilt room position: not found");
    };
    let ls = s[..i].rfind('\n').map_or(0, |p| p + 1);
    let le = s[i..]
        .find('\n')
        .map(|d| i + d + 1)
        .ok_or_else(|| anyhow::anyhow!("200: stilt room position: missing newline"))?;
    let nxt = s[le..]
        .find('\n')
        .map(|d| le + d + 1)
        .ok_or_else(|| anyhow::anyhow!("200: stilt room position: missing store newline"))?;
    if s[le..nxt].trim() != "roomPlan9.position = position2;" {
        bail!("200: stilt room position: store not found");
    }
    let ind = &s[ls..i];
    let repl2 = format!(
        "{ind}roomPlan9.position = position + (vector2Int - entranceCoord); {TAG}: position += WorldPosToGridCoord(...) - entranceCoord\n"
    );
    s = format!("{}{}{}", &s[..ls], repl2, &s[nxt..]);

    // 3. the outer catch of the async lowering
    let ad = resolve_or_literal(
        &s,
        "A1:44:1:2:62:925851d1ac76a42e:925851d1ac76a42e833a300f:c9d902d324e77d9f5b9dd2ae",
    )?;
    let Some(d) = s.find(&ad) else {
        bail!("200: state machine not found");
    };
    let asw = resolve_or_literal(
        &s,
        "A1:212:2:0:26:b45326c6c0970179:039526f65d719b1183331d76:7865ce5f6f81c55b1a531538",
    )?;
    let sw = s[d..].find(&asw).map(|x| d + x);
    let d_brace = s[d..]
        .find('{')
        .map(|x| d + x)
        .ok_or_else(|| anyhow::anyhow!("200: state machine missing brace"))?;
    let end_sm = block_end(&s, d_brace)?;
    let Some(sw) = sw else {
        bail!("200: switch not found");
    };
    if sw > end_sm {
        bail!("200: switch not found");
    }
    let sw_brace = s[sw..]
        .find('{')
        .map(|x| sw + x)
        .ok_or_else(|| anyhow::anyhow!("200: switch missing brace"))?;
    let sw_end = block_end(&s, sw_brace)?;
    if !s[sw_end..].starts_with("\n\t\t\t\tthrow new NullReferenceException();") {
        bail!("200: switch end not where expected");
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
    let repl3 = format!(
        "\t\t\t\ttry {TAG}: Roslyn's outer catch (landing pads -> 0x4FB4740)\n\
\t\t\t\t{{\n\
{body}\n\
\t\t\t\t}}\n\
\t\t\t\tcatch (Exception CG_ex)\n\
\t\t\t\t{{\n\
\t\t\t\t\tCG__1__state = -2;\n\
\t\t\t\t\tCG__8__1 = null;\n\
\t\t\t\t\tCG_random_5__2 = null;\n\
\t\t\t\t\tCG_hallCoords_5__6 = null;\n\
\t\t\t\t\tCG__t__builder.SetException(CG_ex);\n\
\t\t\t\t\treturn;\n\
\t\t\t\t}}"
    );
    s = format!("{}{}{}", &s[..sw], repl3, &s[sw_end..]);

    tree.set(P, s);
    Ok((0,
        "200: LevelLayoutCreatorStilts.CreateLevelLayout (end room layer, stilt room position, outer catch)".into(),
    ))
}
