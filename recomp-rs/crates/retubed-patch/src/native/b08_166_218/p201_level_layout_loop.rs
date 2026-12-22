use crate::lib_helpers::{block_end, replace_once, resolve_or_literal};
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Result};

const P: &str = "Footlong/Footlong/PCG/LevelLayoutCreatorLoop.cs";
const TAG: &str = "// REPAIRED (port/REPAIRS.md #201)";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let Some(s) = tree.get(P) else {
        return Ok((0, "201: LevelLayoutCreatorLoop not in the tree".into()));
    };
    let mut s = s.to_string();
    if s.contains(TAG) {
        return Ok((0, "201: already applied".into()));
    }

    // 1. the side path's preferred direction: Vector2.zero
    let a1 = resolve_or_literal(
        &s,
        "A1:425:1:5:76:8a9d73bc2c9448da:8a9d73bc2c9448da741c517b:c9de56d44deb915de35ced21",
    )?;
    let a1_uniq = resolve_or_literal(
        &s,
        "A1:425:1:18:62:8a9d73bc2c9448da:8a9d73bc2c9448da741c517b:5ea8f40439c1c5a6a9401914",
    )?;
    let Some(i) = s.find(&a1) else {
        bail!("201: static load not found");
    };
    if s.matches(&a1_uniq).count() != 1 {
        bail!("201: static load not found");
    }
    let ls = s[..i].rfind('\n').map_or(0, |p| p + 1);
    let ind = &s[ls..i];
    let old1 = format!(
        "{ind}long num37 = __Rewind.Opaque<long>(\"__load8((__load8(173627240L) + 184L))\");\n\
{ind}Vector2 preferredDir = new Vector2(BitConverter.Int32BitsToSingle(__Rewind.Opaque<int>(\"__load4(t392)\")), BitConverter.Int32BitsToSingle(__Rewind.Opaque<int>(\"__load4((t392 + 4L))\")));\n"
    );
    if !s[ls..].starts_with(&old1) {
        bail!("201: preferredDir lines not as expected");
    }
    let repl1 = format!("{ind}Vector2 preferredDir = Vector2.zero; {TAG}: Vector2 static +0x0 (zeroVector)\n");
    s = format!("{}{}{}", &s[..ls], repl1, &s[ls + old1.len()..]);

    // 2. the side room's profile: ExternalReference<RoomProfile> -> RoomProfile through op_Implicit
    s = replace_once(
        &s,
        "object endRoomProfile = externalReference2;",
        &format!(
            "RoomProfile endRoomProfile = externalReference2; {TAG}: ExternalReference<RoomProfile>.op_Implicit (was boxed into object)"
        ),
        "201: side room profile",
    )?;
    s = replace_once(
        &s,
        "CreateSidePath((RoomProfile)endRoomProfile, sideCheckpointProbability, preferredDir, out endRoomPlan);",
        "CreateSidePath(endRoomProfile, sideCheckpointProbability, preferredDir, out endRoomPlan);",
        "201: side path call",
    )?;

    // 3. the outer catch of the async lowering, around everything but the local function
    let ad = resolve_or_literal(
        &s,
        "A1:58:1:2:62:9edba78022f36e1b:9edba78022f36e1b3e4b1a9c:17ce34ac62087b867ef11699",
    )?;
    let Some(d) = s.find(&ad) else {
        bail!("201: state machine not found");
    };
    let d_brace = s[d..]
        .find('{')
        .map(|x| d + x)
        .ok_or_else(|| anyhow::anyhow!("201: state machine missing brace"))?;
    let end_sm = block_end(&s, d_brace)?;
    let a = s[d..].find("\t\t\t\tAwaitable.Awaiter awaiter2;\n").map(|x| d + x);
    let bm = resolve_or_literal(
        &s,
        "A1:690:2:0:42:6818ef90f8457ac3:980b77c54b8540e7c6cfc82c:ad1f33c32d7520ae3ff5885b",
    )?;
    let b = s[d..].find(&bm).map(|x| d + x);
    let (Some(a), Some(mut b)) = (a, b) else {
        bail!("201: try bounds not found");
    };
    if b > end_sm || s.matches(&bm).count() != 1 {
        bail!("201: try bounds not found");
    }
    b += "\t\t\t\tgoto IL_07e4;\n".len();
    let body = s[a..b]
        .trim_end_matches('\n')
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
        "\t\t\t\ttry {TAG}: Roslyn's outer catch (landing pads -> 0x4FA8D28)\n\
\t\t\t\t{{\n\
{body}\n\
\t\t\t\t}}\n\
\t\t\t\tcatch (Exception CG_ex)\n\
\t\t\t\t{{\n\
\t\t\t\t\tCG__1__state = -2;\n\
\t\t\t\t\tCG__8__1 = null;\n\
\t\t\t\t\tCG__t__builder.SetException(CG_ex);\n\
\t\t\t\t\treturn;\n\
\t\t\t\t}}\n"
    );
    s = format!("{}{}{}", &s[..a], repl3, &s[b..]);

    tree.set(P, s);
    Ok((0,
        "201: LevelLayoutCreatorLoop.CreateLevelLayout (side-path direction, outer catch)".into(),
    ))
}
