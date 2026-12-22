use crate::lib_helpers::{replace_once, resolve_required};
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{anyhow, bail, Context, Result};
use regex::{NoExpand, Regex};

const TAG: &str = "// REPAIRED (port/REPAIRS.md #120)";
const P: &str = "Footlong/Footlong/AmbientParticleManager.cs";

const ANCHOR_ALLOC: &str =
    "A1:58:2:4:125:3cbd9dc877ea0c93:aca1aa0a40aaa0833ab320c8:b2ec83606f31809748550afa";
const ANCHOR_CTOR_START: &str =
    "A1:111:1:7:23:0eff7010a3659d6e:0eff7010a3659d6ed5d6f3a1:50a2a5163978f23ef50af75d";
const ANCHOR_CTOR_END: &str =
    "A1:133:1:7:60:f585cf93e8c8fe87:f585cf93e8c8fe8781c3e086:cee932aa38dd0bab14189194";
const ANCHOR_UPDATE_START: &str =
    "A1:265:1:3:27:d5c008b025bb0e62:d5c008b025bb0e629f8fc31e:02ff9b0cdd8acf5e4717503c";
const ANCHOR_UPDATE_END: &str =
    "A1:466:1:3:24:9a5dbc1ee3c0ac48:9a5dbc1ee3c0ac485373da5e:ee8af2fcb6ea44c91c4723fe";

const CTOR_BODY: &str = "\
// REPAIRED (port/REPAIRS.md #120): one cell of the 3x3x3 grid\n\
\t\t\t\t\t\t\tref System cell = ref systems[(int)num5, (int)num6, (int)num7];\n\
\t\t\t\t\t\t\tcell.system = UnityEngine.Object.Instantiate(def.Prefab).GetComponent<ParticleSystem>();\n\
\t\t\t\t\t\t\tcell.system.GetComponent<ParticleSystemRenderer>().sharedMaterial = material;\n\
\t\t\t\t\t\t\tcell.baseEmissionRate = num4;\n\
\t\t\t\t\t\t\tParticleSystem.ShapeModule shape = cell.system.shape;\n\
\t\t\t\t\t\t\tshape.shapeType = ParticleSystemShapeType.Box;\n\
\t\t\t\t\t\t\tfloat num15 = gridCellSize;\n\
\t\t\t\t\t\t\tVector3 scale = new Vector3(num15, num15, num15);\n\
\t\t\t\t\t\t\tshape.scale = scale;\n\
\t\t\t\t\t\t\tParticleSystem.MainModule main2 = cell.system.main;\n\
\t\t\t\t\t\t\tmain2.simulationSpace = ParticleSystemSimulationSpace.Local;";

fn rs(
    u: &mut String,
    pat: &str,
    new_text: &str,
    need: Option<usize>,
    n_total: &mut usize,
) -> Result<()> {
    let re = Regex::new(pat)?;
    let n = re.find_iter(u).count();
    if let Some(expected) = need {
        if n != expected {
            let preview: String = pat.chars().take(60).collect();
            bail!("120: UpdateSystems {preview}: {n}");
        }
    }
    *u = re.replace_all(u, NoExpand(new_text)).into_owned();
    *n_total += n;
    Ok(())
}

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let s = tree
        .get(P)
        .with_context(|| format!("120: missing {P}"))?
        .to_string();
    let mut done = Vec::new();

    // --- allocation ---------------------------------------------------------
    let mut s = replace_once(
        &s,
        ANCHOR_ALLOC,
        &format!("systems = new System[3, 3, 3]; {TAG}"),
        "120: allocation",
    )?;
    done.push("alloc".to_string());

    // --- constructor cell body ----------------------------------------------
    let start_tok = resolve_required(&s, ANCHOR_CTOR_START, "120: ctor start")?;
    let i = s
        .find(&start_tok)
        .ok_or_else(|| anyhow!("120: ctor start not found"))?;
    let end_tok = resolve_required(&s, ANCHOR_CTOR_END, "120: ctor end")?;
    let j = s[i..]
        .find(&end_tok)
        .map(|d| i + d + "main2.simulationSpace = ParticleSystemSimulationSpace.Local;".len())
        .ok_or_else(|| anyhow!("120: ctor end not found"))?;
    s.replace_range(i..j, CTOR_BODY);
    done.push("constructor cells".to_string());

    // --- UpdateSystems ------------------------------------------------------
    let e = "systems[(int)num17, (int)num19, (int)num20]";
    let elem = r"__load8\(\(t\d+ \+ 32L\)\) \* \(t36 \+ \(__load8\(\(t\d+ \+ 16L\)\) \* t33\)\)\) << 4\)\)\)\) \+ \(t37 << 4\)\)\)";
    let pfx = r"__address\(\(__address\(\(__address\(__reference_arithmetic\(\(t\d+ \+ \(\(";

    let u_start_tok = resolve_required(&s, ANCHOR_UPDATE_START, "120: UpdateSystems start")?;
    let a = s
        .find(&u_start_tok)
        .ok_or_else(|| anyhow!("120: UpdateSystems start not found"))?;
    let u_end_tok = resolve_required(&s, ANCHOR_UPDATE_END, "120: UpdateSystems end")?;
    let b = s[a..]
        .find(&u_end_tok)
        .map(|d| a + d)
        .ok_or_else(|| anyhow!("120: UpdateSystems end not found"))?;
    let mut u = s[a..b].to_string();
    let mut n_total = 0usize;

    // dead array bounds loads
    rs(
        &mut u,
        r#"\n[ \t]*long num\d+ = __Rewind\.Opaque<long>\("__load8\(__address\(__reference_arithmetic\(\(t\d+ \+ 16L\)\)\)\)"\);"#,
        "",
        None,
        &mut n_total,
    )?;
    // element field reads
    rs(
        &mut u,
        &format!(
            r#"__Rewind\.Opaque<(?:UnityEngine\.Object|Component|ParticleSystem)>\("__load8\({pfx}{elem} \+ 32L\)\)\)"\)"#
        ),
        &format!("{e}.system"),
        Some(4),
        &mut n_total,
    )?;
    rs(
        &mut u,
        &format!(r#"__Rewind\.Opaque<int>\("__load4\({pfx}{elem} \+ 40L\)\)\)"\)"#),
        &format!("BitConverter.SingleToInt32Bits({e}.currentDensity)"),
        Some(1),
        &mut n_total,
    )?;
    rs(
        &mut u,
        &format!(r#"__Rewind\.Opaque<int>\("__load4\({pfx}{elem} \+ 44L\)\)\)"\)"#),
        &format!("BitConverter.SingleToInt32Bits({e}.baseEmissionRate)"),
        Some(1),
        &mut n_total,
    )?;
    // emission update
    rs(
        &mut u,
        &format!(
            r#"\n[ \t]*long num\d+ = __Rewind\.Opaque<long>\("__address\(\(__address\(__reference_arithmetic\(\(t\d+ \+ \(\({elem}"\);"#
        ),
        "",
        Some(1),
        &mut n_total,
    )?;
    rs(
        &mut u,
        r#"long bits = __Rewind\.Opaque<long>\("__load8\(__address\(\(t\d+ \+ 32L\)\)\)"\);"#,
        &format!("{e}.currentDensity = num36; {TAG}"),
        Some(1),
        &mut n_total,
    )?;
    rs(
        &mut u,
        r#"__Rewind\.Effect\("__store4\(__address\(\(t\d+ \+ 40L\)\), t\d+\)"\);\n"#,
        "",
        Some(1),
        &mut n_total,
    )?;
    rs(
        &mut u,
        r"__Rewind\.Reference<ParticleSystem>\(bits\)\.emission",
        &format!("{e}.system.emission"),
        Some(1),
        &mut n_total,
    )?;
    s.replace_range(a..b, &u);
    done.push(format!("UpdateSystems ({n_total} sites)"));

    // --- remove #109 temporary skip if present ------------------------------
    let re_skip = Regex::new(
        r"ParticleState particleState;\n\t+try\n\t+\{\n\t+particleState = new ParticleState\(asset\);\n\t+\}\n\t+catch \(NotSupportedException ex\)\n\t+\{\n(?:[^\n]*\n)*?\t+return;\n\t+\}",
    )?;
    if let Some(m) = re_skip.find(&s) {
        s.replace_range(
            m.start()..m.end(),
            "ParticleState particleState = new ParticleState(asset);",
        );
        done.push("#109 skip removed".to_string());
    }

    let left = Regex::new(r"__Rewind\.(?:Opaque|Effect|Reference)")?
        .find_iter(&s)
        .count();
    tree.set(P, s);
    Ok((0,
        format!(
            "120: ambient particle grid: {}; placeholders left: {left}",
            done.join(", ")
        ),
    ))
}
