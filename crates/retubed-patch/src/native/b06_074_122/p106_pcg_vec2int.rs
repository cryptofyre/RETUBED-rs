use crate::lib_helpers::{block_end, replace_method, resolve_required};
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{anyhow, bail, Context, Result};
use regex::{Captures, Regex};

const TAG: &str = "// REPAIRED (port/REPAIRS.md #106)";
const BITS: &str = "global::Footlong.PortCompat.PortBits_Footlong.Of";

const CHECK_OVERLAP_ANCHOR: &str =
    "A1:180:1:6:25:a554a7ceef1dbed6:a554a7ceef1dbed66d7e8df6:b6ef930ee3d96b9671d8630d";

fn replace_line(s: &str, needle: &str, new: &str, tag: &str, done: &mut Vec<String>) -> Result<String> {
    let pat = format!(r"(?m)^([ \t]*)[^\n]*{}[^\n]*$", regex::escape(needle));
    let re = Regex::new(&pat)?;
    let hits: Vec<_> = re.captures_iter(s).collect();
    if hits.len() != 1 {
        bail!("106: {tag}: {} lines contain {needle:?}", hits.len());
    }
    let m = hits[0].get(0).unwrap();
    let ind = hits[0].get(1).unwrap().as_str();
    done.push(tag.to_string());
    Ok(format!("{}{ind}{new} {TAG}{}", &s[..m.start()], &s[m.end()..]))
}

fn replace_temps(
    s: &str,
    sig: &str,
    mapping: &[(&str, &str)],
    tag: &str,
    done: &mut Vec<String>,
) -> Result<String> {
    let re = Regex::new(sig)?;
    let matches: Vec<_> = re.find_iter(s).collect();
    if matches.len() != 1 {
        bail!("106: {tag}: {} methods match", matches.len());
    }
    let a = matches[0].start();
    let brace = s[matches[0].end()..]
        .find('{')
        .map(|d| matches[0].end() + d)
        .ok_or_else(|| anyhow!("106: {tag}: missing opening brace"))?;
    let b = block_end(s, brace)?;
    let mut body = s[a..b].to_string();
    for &(t, expr) in mapping {
        let pat = format!("__Rewind.Opaque<long>(\"__struct_bits({t})\")");
        if !body.contains(&pat) {
            bail!("106: {tag}: no {t}");
        }
        body = body.replace(&pat, &format!("({BITS}({expr}))"));
    }
    done.push(tag.to_string());
    Ok(format!("{}{body}{}", &s[..a], &s[b..]))
}

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let p_glg = "Footlong/Footlong/PCG/GridLevelGenerator.cs";
    let p_hall = "Footlong/Footlong/PCG/HallChunk.cs";

    if let (Some(glg), Some(hall)) = (tree.get(p_glg), tree.get(p_hall)) {
        if glg.contains(TAG) && hall.contains(&format!("({BITS}(max3))")) {
            return Ok((0, "106: already applied".to_string()));
        }
    }

    let mut done = Vec::new();

    // --- VectorExtensions ---------------------------------------------------
    let p_vec = "Footlong/Footlong/VectorExtensions.cs";
    let mut s = tree
        .get(p_vec)
        .with_context(|| format!("106: missing {p_vec}"))?
        .to_string();
    let rotate_needle = format!("2 => (int)((ulong)(-(({BITS}(coord)) & -4294967296L)) >> 32),");
    s = replace_line(&s, &rotate_needle, "2 => -coord.y,", "Rotate case 2", &mut done)?;
    s = replace_method(
        &s,
        r"public static Vector2Int Rotate\(this Vector2Int coord, int amount, Vector2Int around\)",
        "\
\t\tpublic static Vector2Int Rotate(this Vector2Int coord, int amount, Vector2Int around)\n\
\t\t{\n\
\t\t\t// REPAIRED (port/REPAIRS.md #106)\n\
\t\t\tVector2Int coord2 = new Vector2Int(coord.x - around.x, coord.y - around.y);\n\
\t\t\tVector2Int vector2Int = coord2.Rotate(amount);\n\
\t\t\treturn new Vector2Int(vector2Int.x + around.x, vector2Int.y + around.y);\n\
\t\t}\n",
    )?;
    done.push("Rotate around".to_string());
    tree.set(p_vec, s);

    // --- GridBounds ---------------------------------------------------------
    let p_gb = "Footlong/Footlong/PCG/GridBounds.cs";
    let mut s = tree
        .get(p_gb)
        .with_context(|| format!("106: missing {p_gb}"))?
        .to_string();
    s = replace_method(
        &s,
        r"public Vector2 center\s*\n",
        "\
\t\tpublic Vector2 center\n\
\t\t{\n\
\t\t\tget\n\
\t\t\t{\n\
\t\t\t\t// REPAIRED (port/REPAIRS.md #106)\n\
\t\t\t\treturn new Vector2((float)(max.x + min.x) * 0.5f, (float)(max.y + min.y) * 0.5f);\n\
\t\t\t}\n\
\t\t}\n",
    )?;
    done.push("GridBounds.center".to_string());
    s = replace_method(
        &s,
        r"public Vector2Int size\s*\n",
        "\
\t\tpublic Vector2Int size\n\
\t\t{\n\
\t\t\tget\n\
\t\t\t{\n\
\t\t\t\t// REPAIRED (port/REPAIRS.md #106)\n\
\t\t\t\tVector2Int one = Vector2Int.one;\n\
\t\t\t\treturn new Vector2Int(one.x + (max.x - min.x), one.y + (max.y - min.y));\n\
\t\t\t}\n\
\t\t}\n",
    )?;
    done.push("GridBounds.size".to_string());
    s = replace_method(
        &s,
        r"public void Move\(Vector2Int amount\)",
        "\
\t\tpublic void Move(Vector2Int amount)\n\
\t\t{\n\
\t\t\t// REPAIRED (port/REPAIRS.md #106)\n\
\t\t\tmin = new Vector2Int(min.x + amount.x, min.y + amount.y);\n\
\t\t\tmax = new Vector2Int(max.x + amount.x, max.y + amount.y);\n\
\t\t}\n",
    )?;
    done.push("GridBounds.Move".to_string());
    // CheckOverlap: y depenetration
    let start_pat = format!("vector2Int.x = (int)(({BITS}(depenetrate))");
    let i = s
        .find(&start_pat)
        .ok_or_else(|| anyhow!("106: GridBounds.CheckOverlap start not found"))?;
    let end_tok = resolve_required(&s, CHECK_OVERLAP_ANCHOR, "106: GridBounds.CheckOverlap")?;
    let j = s[i..]
        .find(&end_tok)
        .map(|d| i + d)
        .ok_or_else(|| anyhow!("106: GridBounds.CheckOverlap end not found"))?;
    let repl = format!(
        "{TAG}\n\
\t\t\t\t\t\tvector2Int.x = depenetrate.x;\n\
\t\t\t\t\t\tvector2Int.y = (((float)(other.max.y + other.min.y) * 0.5f < (float)(max.y + min.y) * 0.5f) ? (-num4) : num4) + depenetrate.y;\n\
\t\t\t\t\t\t"
    );
    s = format!("{}{repl}{}", &s[..i], &s[j..]);
    done.push("GridBounds.CheckOverlap".to_string());
    s = replace_method(
        &s,
        r"public GridBounds Rotate\(int amount, Vector2Int around\)",
        "\
\t\tpublic GridBounds Rotate(int amount, Vector2Int around)\n\
\t\t{\n\
\t\t\t// REPAIRED (port/REPAIRS.md #106): the bounds of both corners rotated about `around`\n\
\t\t\tVector2Int a = min.Rotate(amount, around);\n\
\t\t\tVector2Int b = max.Rotate(amount, around);\n\
\t\t\tGridBounds result = default;\n\
\t\t\tresult.min = new Vector2Int(Mathf.Min(a.x, b.x), Mathf.Min(a.y, b.y));\n\
\t\t\tresult.max = new Vector2Int(Mathf.Max(a.x, b.x), Mathf.Max(a.y, b.y));\n\
\t\t\treturn result;\n\
\t\t}\n",
    )?;
    done.push("GridBounds.Rotate".to_string());
    tree.set(p_gb, s);

    // --- RoomPlan -----------------------------------------------------------
    let p_rp = "Footlong/Footlong/PCG/RoomPlan.cs";
    let mut s = tree
        .get(p_rp)
        .with_context(|| format!("106: missing {p_rp}"))?
        .to_string();
    s = replace_line(
        &s,
        r#"Vector2Int min = new Vector2Int((int)(((__Rewind.Opaque<long>("__struct_bits(t4)") + (long)((ulong)(uint)z << 32))"#,
        "Vector2Int min = new Vector2Int(num, vector2Int.y + z);",
        "Bounds2D min",
        &mut done,
    )?;
    s = replace_line(
        &s,
        r#"Vector2Int max = new Vector2Int((int)(((__Rewind.Opaque<long>("__struct_bits(t4)") + (long)((ulong)(uint)(z + roomProfile2.gridSize.z) << 32)"#,
        "Vector2Int max = new Vector2Int(roomProfile2.gridSize.x + num - one.x, vector2Int.y + (z + roomProfile2.gridSize.z) - one.y);",
        "Bounds2D max",
        &mut done,
    )?;
    s = replace_line(
        &s,
        "Vector2Int min = new Vector2Int((int)(((((uint)bounds2D.Min.x | ((ulong)(uint)bounds2D.Min.y << 32))",
        "Vector2Int min = new Vector2Int(bounds2D.Min.x - Vector2Int.one.x * expansion, bounds2D.Min.y - Vector2Int.one.y * expansion);",
        "ExpandedBounds min",
        &mut done,
    )?;
    s = replace_line(
        &s,
        r#"Vector2Int max2 = new Vector2Int((int)(((__Rewind.Opaque<long>("__struct_bits(t5)")"#,
        "Vector2Int max2 = new Vector2Int(max.x + Vector2Int.one.x * expansion, max.y + Vector2Int.one.y * expansion);",
        "ExpandedBounds max",
        &mut done,
    )?;
    s = replace_line(
        &s,
        r#"Vector2Int coord = new Vector2Int((int)((((__Rewind.Opaque<long>("__struct_bits(t2)") & -4294967296L) + __Rewind.Opaque<long>("__struct_bits(t1)"))"#,
        "Vector2Int coord = new Vector2Int(directionVec.x + vector2Int2.x, directionVec.y + vector2Int2.y);",
        "GetEntranceCoord coord",
        &mut done,
    )?;
    s = replace_line(
        &s,
        r#"return new Vector2Int((int)((((__Rewind.Opaque<long>("__struct_bits(t4)") & -4294967296L) + __Rewind.Opaque<long>("__struct_bits(t0)"))"#,
        "return new Vector2Int(vector2Int3.x + vector2Int.x, vector2Int3.y + vector2Int.y);",
        "GetEntranceCoord return",
        &mut done,
    )?;
    s = replace_line(
        &s,
        "if ((object)((uint)(x - num * vector2Int.x) | ((ulong)(uint)(y - num * vector2Int.y) << 32)) == (object)GetEntranceCoord(current))",
        "if (new Vector2Int(x - num * vector2Int.x, y - num * vector2Int.y) == GetEntranceCoord(current))",
        "IsInFrontOfEntranceDoor",
        &mut done,
    )?;
    tree.set(p_rp, s);

    // --- GridLevelGenerator -------------------------------------------------
    let mut s = tree
        .get(p_glg)
        .with_context(|| format!("106: missing {p_glg}"))?
        .to_string();
    s = replace_temps(
        &s,
        r"private void CreateHallChunks\(GeneratedLevel\.Layer layer, Vector3 offset\)",
        &[("t7", "size"), ("t9", "one"), ("t10", "offset2")],
        "CreateHallChunks",
        &mut done,
    )?;
    s = replace_temps(
        &s,
        r"private static uint GetAdjacentWall\(Grid<Cell> grid, Vector2Int coord, DeterministicRandom random\)",
        &[("t4", "vector2Int")],
        "GetAdjacentWall",
        &mut done,
    )?;
    s = replace_line(
        &s,
        r#"__Rewind.Opaque<int>("__struct_bits(t7.grid.get_max())")"#,
        "num2 = UnityEngine.Random.Range(layer.grid.min.x, layer.grid.max.x);",
        "GetRandomPointInHallway",
        &mut done,
    )?;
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
        bail!("106: FixHallTransitions: {n_dead} dead stores");
    }
    done.push("FixHallTransitions".to_string());
    s = replace_line(
        &s,
        r#"__Rewind.Effect("__load8(173788848L)");"#,
        "// (class-initialization read dropped)",
        "RoomLoader klass read",
        &mut done,
    )?;

    // CreateLightProbes state machine
    let re_sm = Regex::new(r"private struct CG_CreateLightProbes_d__\d+ : IAsyncStateMachine")?;
    let sm_hits: Vec<_> = re_sm.find_iter(&s).collect();
    if sm_hits.len() != 1 {
        bail!("106: CreateLightProbes state machine x{}", sm_hits.len());
    }
    let a = sm_hits[0].start();
    let brace = s[sm_hits[0].end()..]
        .find('{')
        .map(|d| sm_hits[0].end() + d)
        .ok_or_else(|| anyhow!("106: CreateLightProbes missing brace"))?;
    let b = block_end(&s, brace)?;
    let mut body = s[a..b].to_string();

    let re_fao = Regex::new(
        r#"(?m)^([ \t]*)long (\w+) = __Rewind\.Opaque<long>\("__native_0x4BFC330\(\w+, 0d, 0L, 0d, 0L, 0d, 0L, 0d\)"\);[ \t]*$"#,
    )?;
    let fao_hits: Vec<_> = re_fao.captures_iter(&body).collect();
    if fao_hits.len() != 1 {
        bail!(
            "106: CreateLightProbes await scene: FromAsyncOperation x{}",
            fao_hits.len()
        );
    }
    let m0 = fao_hits[0].get(0).unwrap();
    let fao_start = m0.start();
    let fao_end = m0.end();
    let fao_ind = fao_hits[0].get(1).unwrap().as_str().to_string();
    let bits = fao_hits[0].get(2).unwrap().as_str().to_string();

    let re_op = Regex::new(r"AsyncOperation (\w+) = [^\n]*GetResult\(\);")?;
    let last_op = re_op.captures_iter(&body[..fao_start]).last();
    let op = match last_op {
        Some(c)
            if body[c.get(0).unwrap().end()..fao_start]
                .bytes()
                .filter(|&x| x == b'\n')
                .count()
                <= 2 =>
        {
            c[1].to_string()
        }
        _ => bail!("106: CreateLightProbes await scene: no AsyncOperation just before FromAsyncOperation"),
    };
    body = format!(
        "{}{fao_ind}Awaitable {bits} = Awaitable.FromAsyncOperation({op}); {TAG}{}",
        &body[..fao_start],
        &body[fao_end..]
    );

    let ga_pat = format!(
        r#"(?m)^([ \t]*)Awaitable\.Awaiter (\w+) = __Rewind\.Reference<Awaitable>\({}\)\.GetAwaiter\(\);[ \t]*$"#,
        regex::escape(&bits)
    );
    let re_ga = Regex::new(&ga_pat)?;
    let ga_hits: Vec<_> = re_ga.captures_iter(&body).collect();
    if ga_hits.len() != 1 {
        bail!(
            "106: CreateLightProbes await scene: GetAwaiter x{}",
            ga_hits.len()
        );
    }
    let gm = ga_hits[0].get(0).unwrap();
    let g_ind = ga_hits[0].get(1).unwrap().as_str();
    let g_var = ga_hits[0].get(2).unwrap().as_str();
    body = format!(
        "{}{g_ind}Awaitable.Awaiter {g_var} = {bits}.GetAwaiter(); {TAG}{}",
        &body[..gm.start()],
        &body[gm.end()..]
    );
    done.push("CreateLightProbes await scene".to_string());

    let re_se = Regex::new(
        r#"(?m)^([ \t]*)__Rewind\.Effect\("__native_0x4BDFA50\(&this\.<>t__builder, 0d, e\d+, [^"\n]*\)"\);[ \t]*$"#,
    )?;
    let se_hits: Vec<_> = re_se.captures_iter(&body).collect();
    if se_hits.len() != 1 {
        bail!(
            "106: CreateLightProbes SetException x{}",
            se_hits.len()
        );
    }
    let sem = se_hits[0].get(0).unwrap();
    let se_start = sem.start();
    let se_end = sem.end();
    let se_ind = se_hits[0].get(1).unwrap().as_str();
    let c = body[..se_start]
        .rfind("catch (Exception)")
        .ok_or_else(|| anyhow!("106: CreateLightProbes SetException: missing catch (Exception)"))?;
    let brace_after_c = body[c..].find('{').map(|d| c + d);
    if matches!(brace_after_c, Some(pos) if pos > se_start)
        || body[c + 1..se_start].contains("catch")
    {
        bail!("106: CreateLightProbes SetException: not in the outer catch");
    }
    let catch_len = "catch (Exception)".len();
    body = format!(
        "{}catch (Exception CG_ex){}{se_ind}CG__t__builder.SetException(CG_ex); {TAG}{}",
        &body[..c],
        &body[c + catch_len..se_start],
        &body[se_end..]
    );
    done.push("CreateLightProbes SetException".to_string());

    s = format!("{}{body}{}", &s[..a], &s[b..]);
    tree.set(p_glg, s);

    // --- HallChunk ----------------------------------------------------------
    let mut s = tree
        .get(p_hall)
        .with_context(|| format!("106: missing {p_hall}"))?
        .to_string();
    s = replace_temps(
        &s,
        r"public void GenerateOcclusionPortals\(Grid<Cell> grid, Grid<HallChunk> chunks\)",
        &[("t5", "max"), ("t9", "min"), ("t19", "max3")],
        "GenerateOcclusionPortals",
        &mut done,
    )?;
    s = replace_temps(
        &s,
        r"private void GeneratePortalsOnEdge\(Grid<Cell> grid, Grid<HallChunk> chunks, Vector2Int start, Vector2Int end, Vector2Int direction, Vector2Int normal\)",
        &[("m0", "coord")],
        "GeneratePortalsOnEdge",
        &mut done,
    )?;
    tree.set(p_hall, s);

    Ok((0,
        format!(
            "106: Vector2Int math re-lifted: {} sites ({})",
            done.len(),
            done.join(", ")
        ),
    ))
}
