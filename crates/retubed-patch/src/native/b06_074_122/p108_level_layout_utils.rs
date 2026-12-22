use crate::lib_helpers::{block_end, replace_method, resolve_required};
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{anyhow, bail, Context, Result};
use regex::{Captures, Regex};

const TAG: &str = "// REPAIRED (port/REPAIRS.md #108)";
const BITS: &str = "global::Footlong.PortCompat.PortBits_Footlong.Of";
const P: &str = "Footlong/Footlong/LevelLayoutUtils.cs";

const ANCHOR_WRITE_HALLWAY: &str =
    "A1:5050:1:2:118:0987242b69f10961:0987242b69f10961e240ae7a:d9960d8089b0400bc4f5b010";
const ANCHOR_COMPLETION: &str =
    "A1:2330:1:6:51:d318bc9367f3765e:d318bc9367f3765e4c5648df:d07882b22c961bd29cb24cb3";

fn replace_line(
    s: &mut String,
    needle: &str,
    new: &str,
    tag: &str,
    count: usize,
    done: &mut Vec<String>,
) -> Result<()> {
    let pat = format!(r"(?m)^([ \t]*)[^\n]*{}[^\n]*$", regex::escape(needle));
    let re = Regex::new(&pat)?;
    let hits: Vec<(usize, usize, String)> = re
        .captures_iter(s)
        .map(|c| {
            let m = c.get(0).unwrap();
            (m.start(), m.end(), c[1].to_string())
        })
        .collect();
    if hits.len() != count {
        bail!("108: {tag}: {} lines contain {needle:?}", hits.len());
    }
    for (start, end, ind) in hits.into_iter().rev() {
        let rep = new.replace('\n', &format!("\n{ind}"));
        let replacement = format!("{ind}{rep} {TAG}");
        s.replace_range(start..end, &replacement);
    }
    done.push(tag.to_string());
    Ok(())
}

fn replace_temps(
    s: &mut String,
    sig: &str,
    mapping: &[(&str, &str)],
    tag: &str,
    done: &mut Vec<String>,
) -> Result<()> {
    let re = Regex::new(sig)?;
    let matches: Vec<_> = re.find_iter(s).collect();
    if matches.len() != 1 {
        bail!("108: {tag}: {} methods match", matches.len());
    }
    let a = matches[0].start();
    let brace = s[matches[0].end()..]
        .find('{')
        .map(|d| matches[0].end() + d)
        .ok_or_else(|| anyhow!("108: {tag}: missing opening brace"))?;
    let b = block_end(s, brace)?;
    let mut body = s[a..b].to_string();
    for &(t, expr) in mapping {
        let mut n = 0usize;
        for typ in ["long", "ulong"] {
            let pat = format!("__Rewind.Opaque<{typ}>(\"__struct_bits({t})\")");
            let cnt = body.matches(&pat).count();
            if cnt > 0 {
                n += cnt;
                body = body.replace(&pat, &format!("(({typ}){BITS}({expr}))"));
            }
        }
        if n == 0 {
            bail!("108: {tag}: no {t}");
        }
    }
    s.replace_range(a..b, &body);
    done.push(tag.to_string());
    Ok(())
}

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let mut s = tree
        .get(P)
        .with_context(|| format!("108: missing {P}"))?
        .to_string();
    let mut done = Vec::new();

    let r3 = "((RoomPlan)current3)";
    let r2 = "((RoomPlan)current2)";

    // --- CompressRooms ------------------------------------------------------
    replace_line(
        &mut s,
        "__load4(__address(__reference_arithmetic((t247 + 40L))))",
        &format!("int value2 = BitConverter.SingleToInt32Bits({r3}.depenetratePosition.x);"),
        "compress read x",
        1,
        &mut done,
    )?;
    replace_line(
        &mut s,
        "__load4(__address(__reference_arithmetic((t247 + 44L))))",
        &format!("int value3 = BitConverter.SingleToInt32Bits({r3}.depenetratePosition.y);"),
        "compress read y",
        1,
        &mut done,
    )?;
    replace_line(
        &mut s,
        "__load8(__address(__reference_arithmetic((t247 + 48L))))",
        &format!("long num93 = {BITS}({r3}.position);"),
        "compress read position",
        1,
        &mut done,
    )?;
    replace_line(
        &mut s,
        "__store4(__address(__reference_arithmetic((t247 + 40L))), t259)",
        &format!("{r3}.depenetratePosition.x = x;"),
        "compress write x",
        1,
        &mut done,
    )?;
    replace_line(
        &mut s,
        "__store4(__address(__reference_arithmetic((t247 + 44L))), t260)",
        &format!("{r3}.depenetratePosition.y = y;"),
        "compress write y",
        1,
        &mut done,
    )?;
    replace_line(
        &mut s,
        "__store8(__address(__reference_arithmetic((t247 + 48L))), VectorExtensions.RoundToVector2Int(s261))",
        &format!("{r3}.position = VectorExtensions.RoundToVector2Int(vector2);"),
        "compress write position",
        1,
        &mut done,
    )?;
    replace_line(
        &mut s,
        "__store8(__address(__reference_arithmetic((t247 + 48L))), t250)",
        &format!("{r3}.position = new Vector2Int((int)num93, (int)((ulong)num93 >> 32));"),
        "compress restore position",
        1,
        &mut done,
    )?;
    replace_line(
        &mut s,
        "__store4(__address(__reference_arithmetic((t247 + 40L))), t271)",
        &format!("{r3}.depenetratePosition.x = num95;"),
        "compress restore x",
        1,
        &mut done,
    )?;
    replace_line(
        &mut s,
        "__store4(__address(__reference_arithmetic((t247 + 44L))), t272)",
        &format!("{r3}.depenetratePosition.y = num96;"),
        "compress restore y",
        1,
        &mut done,
    )?;

    // --- DepenetrateRooms ---------------------------------------------------
    replace_line(
        &mut s,
        "__load8(__address(__reference_arithmetic((t154 + 40L))))",
        &format!("long num62 = {BITS}({r2}.depenetratePosition);"),
        "depenetrate read a",
        1,
        &mut done,
    )?;
    replace_line(
        &mut s,
        "__store8(__address(__reference_arithmetic((t154 + 40L))), (conv.u8(conv.u4(BitConverter.SingleToInt32Bits(t199)))",
        &format!("{r2}.depenetratePosition = new Vector2(value, value2);"),
        "depenetrate write a",
        1,
        &mut done,
    )?;
    replace_line(
        &mut s,
        "__store8(__address(__reference_arithmetic((t154 + 48L))), t202)",
        &format!("{r2}.position = vector2Int;"),
        "depenetrate position a",
        1,
        &mut done,
    )?;
    replace_line(
        &mut s,
        "__load8(__address(__reference_arithmetic((t162 + 40L))))",
        &format!("long num64 = {BITS}({r3}.depenetratePosition);"),
        "depenetrate read b",
        1,
        &mut done,
    )?;
    replace_line(
        &mut s,
        "__store8(__address(__reference_arithmetic((t162 + 40L))), (conv.u8(conv.u4(BitConverter.SingleToInt32Bits(t205)))",
        &format!("{r3}.depenetratePosition = new Vector2(x, y);"),
        "depenetrate write b",
        1,
        &mut done,
    )?;
    replace_line(
        &mut s,
        "__store8(__address(__reference_arithmetic((t162 + 48L))), t208)",
        "// (the position store moved before the jump to IL_04c5)",
        "depenetrate position b moved",
        1,
        &mut done,
    )?;
    replace_line(
        &mut s,
        "Vector2Int vector2Int2 = v2.RoundToVector2Int();",
        &format!("Vector2Int vector2Int2 = v2.RoundToVector2Int();\n{r3}.position = vector2Int2;"),
        "depenetrate position b",
        1,
        &mut done,
    )?;

    // --- temporaries --------------------------------------------------------
    replace_temps(
        &mut s,
        r"public static void WriteHallway\(List<Vector2Int> path, Grid<Cell> grid, HallwayTileset tileset, bool overwriteTileset\)",
        &[
            ("t9", "vector2Int"),
            ("t10", "vector2Int2"),
            ("t16", "vector2Int3"),
            ("t17", "vector2Int4"),
        ],
        "WriteHallway",
        &mut done,
    )?;
    replace_line(
        &mut s,
        r#"ulong num7 = (ulong)((((__Rewind.Opaque<long>("__struct_bits(t37)") & -4294967296L) + (long)num4)"#,
        &format!("ulong num7 = (ulong)((((({BITS}(vector2Int)) & -4294967296L) + (long)num4) & -4294967296L) | (uint)(vector2Int.x + i));"),
        "prop spawner adjacent",
        1,
        &mut done,
    )?;
    replace_temps(
        &mut s,
        r"public static bool DoesRoomPlanOverlap\(RoomPlan room, int margin, LevelLayout layout",
        &[("t11", "max"), ("t29", "entranceCoord")],
        "DoesRoomPlanOverlap",
        &mut done,
    )?;
    replace_temps(
        &mut s,
        r"private static bool TryPlaceSideRoomInternal\(",
        &[
            ("t6", "position"),
            ("t16", "vector2Int"),
            ("t17", "entranceCoord"),
        ],
        "TryPlaceSideRoomInternal",
        &mut done,
    )?;
    replace_temps(
        &mut s,
        r"public static bool Pathfind\(Grid<Cell> grid, Vector2Int startCoord, Vector2Int endCoord",
        &[
            ("t38", "vector2Int"),
            ("t39", "vector2Int2"),
            ("t49", "coord2"),
            ("t50", "coord3"),
        ],
        "Pathfind",
        &mut done,
    )?;

    // WriteHallway loop walk fix
    let wh_sig = resolve_required(&s, ANCHOR_WRITE_HALLWAY, "108: WriteHallway anchor")?;
    let a = s
        .find(&wh_sig)
        .ok_or_else(|| anyhow!("108: WriteHallway anchor not found"))?;
    let brace = s[a..]
        .find('{')
        .map(|d| a + d)
        .ok_or_else(|| anyhow!("108: WriteHallway missing brace"))?;
    let b = block_end(&s, brace)?;
    let mut body = s[a..b].to_string();
    let old_walk = "\t\t\t\tif (num >= path.Count)\n\t\t\t\t{\n\t\t\t\t\tbreak;\n\t\t\t\t}\n\t\t\t\tnum2 = num;\n";
    if body.matches(old_walk).count() != 1 {
        bail!("108: WriteHallway loop end not found");
    }
    body = body.replacen(
        old_walk,
        &format!("\t\t\t\tnum = num2 + 1; {TAG}: the next path cell\n{old_walk}"),
        1,
    );
    s.replace_range(a..b, &body);
    done.push("WriteHallway walk".to_string());

    // --- DirectionToOffset --------------------------------------------------
    s = replace_method(
        &s,
        r"public static Vector2Int DirectionToOffset\(int direction\)",
        "\
\t\tpublic static Vector2Int DirectionToOffset(int direction)\n\
\t\t{\n\
\t\t\t// REPAIRED (port/REPAIRS.md #108): the table at libil2cpp rodata 27336288 (up, right, down, left)\n\
\t\t\tswitch (direction)\n\
\t\t\t{\n\
\t\t\tcase 0:\n\
\t\t\t\treturn new Vector2Int(0, 1);\n\
\t\t\tcase 1:\n\
\t\t\t\treturn new Vector2Int(1, 0);\n\
\t\t\tcase 2:\n\
\t\t\t\treturn new Vector2Int(0, -1);\n\
\t\t\tcase 3:\n\
\t\t\t\treturn new Vector2Int(-1, 0);\n\
\t\t\tdefault:\n\
\t\t\t\treturn Vector2Int.zero;\n\
\t\t\t}\n\
\t\t}\n",
    )?;
    done.push("DirectionToOffset".to_string());

    // --- OpenRoomEntrance ---------------------------------------------------
    let re_dead = Regex::new(
        r#"(?m)^([ \t]*)num = \(num & -[0-9]+L\) \| \(long\)\([^\n]*__Rewind\.Opaque<int>\("__undefined\(\)"\)[^\n]*$"#,
    )?;
    let mut n_dead = 0usize;
    s = re_dead
        .replace_all(&s, |caps: &Captures<'_>| {
            n_dead += 1;
            format!("{}// (dead store of an unrecovered value dropped) {TAG}", &caps[1])
        })
        .into_owned();
    if n_dead != 2 {
        bail!("108: OpenRoomEntrance: {n_dead} dead stores");
    }
    done.push("OpenRoomEntrance".to_string());

    // --- loot-room spawner --------------------------------------------------
    replace_line(
        &mut s,
        r#"if (__Rewind.Opaque<byte>("__load1(__address(__reference_arithmetic((t328 + 64L))))") != 0)"#,
        "if (((LootPoint)current).autoSpawnLoot)",
        "loot autoSpawnLoot",
        1,
        &mut done,
    )?;
    let re_box = Regex::new(
        r#"long (bits\d+) = __Rewind\.Opaque<long>\("__Box\(__load8\(177435280L\), [^"]*\)"\);"#,
    )?;
    let mut n_box = 0usize;
    s = re_box
        .replace_all(&s, |caps: &Captures<'_>| {
            n_box += 1;
            format!(
                "object {} = \"?\"; {TAG}: a boxed debug number Rewind lost",
                &caps[1]
            )
        })
        .into_owned();
    if n_box != 7 {
        bail!("108: loot debug boxes: {n_box}");
    }
    let re_use = Regex::new(r"__Rewind\.Reference<object>\((bits[2-8])\)")?;
    let mut k_use = 0usize;
    s = re_use
        .replace_all(&s, |caps: &Captures<'_>| {
            k_use += 1;
            caps[1].to_string()
        })
        .into_owned();
    done.push(format!("loot debug ({n_box} boxes, {k_use} uses)"));

    // --- state machine completion through its address -----------------------
    let comp_tok = resolve_required(&s, ANCHOR_COMPLETION, "108: completion anchor")?;
    let i = s
        .find(&comp_tok)
        .ok_or_else(|| anyhow!("108: completion anchor not found"))?;
    let c = s[..i]
        .rfind("catch (Exception)")
        .ok_or_else(|| anyhow!("108: catch (Exception) not found before completion"))?;
    s.replace_range(c..c + "catch (Exception)".len(), "catch (Exception CG_ex)");

    replace_line(
        &mut s,
        r#"__Rewind.Effect("__native_0x4BDFA50((local151 + 8L)"#,
        "CG__t__builder.SetException(CG_ex);",
        "completion SetException",
        1,
        &mut done,
    )?;
    replace_line(
        &mut s,
        r#"__Rewind.Effect("__native_0x4BDFB20((local151 + 8L)"#,
        "CG__t__builder.SetResult();",
        "completion SetResult",
        1,
        &mut done,
    )?;
    replace_line(
        &mut s,
        r#"__Rewind.Effect("__store4(local151, -2)");"#,
        "CG__1__state = -2;",
        "completion state",
        2,
        &mut done,
    )?;

    let re_left = Regex::new(r"__Rewind\.(?:Opaque|Effect|Reference)")?;
    let left = re_left.find_iter(&s).count();
    tree.set(P, s);
    Ok((0,
        format!(
            "108: LevelLayoutUtils repaired: {} groups; __Rewind placeholders left: {left}",
            done.len()
        ),
    ))
}
