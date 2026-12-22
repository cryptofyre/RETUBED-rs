use crate::lib_helpers::{replace_method, replace_once, resolve_or_literal};
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{Context, Result};

const TAG: &str = "// REPAIRED (port/REPAIRS.md #109)";
const ANCHOR_USING_SYSTEM: &str =
    "A1:1:1:0:13:f622329f717c750f:f622329f717c750ffc8fe0c4:f622329f717c750ffc8fe0c4";

const GET_PROP_POINTS: &str = "\
\t\t\tpublic IEnumerable<PropPoint> GetPropPoints()\n\
\t\t\t{\n\
\t\t\t\t// REPAIRED (port/REPAIRS.md #109): every hall chunk's prop points, each told its chunk\n\
\t\t\t\tfor (int c = 0; c < hallChunks.Count; c++)\n\
\t\t\t\t{\n\
\t\t\t\t\tPropPoint[] pps = hallChunks[c].gameObject.GetComponentsInChildren<PropPoint>();\n\
\t\t\t\t\tfor (int d = 0; d < pps.Length; d++)\n\
\t\t\t\t\t{\n\
\t\t\t\t\t\tpps[d].chunk = hallChunks[c];\n\
\t\t\t\t\t\tyield return pps[d];\n\
\t\t\t\t\t}\n\
\t\t\t\t}\n\
\t\t\t}\n";

const AMBIENT_GUARD: &str = "\
ParticleState particleState;\n\
\t\t\t\t\ttry\n\
\t\t\t\t\t{\n\
\t\t\t\t\t\tparticleState = new ParticleState(asset);\n\
\t\t\t\t\t}\n\
\t\t\t\t\tcatch (NotSupportedException ex)\n\
\t\t\t\t\t{\n\
\t\t\t\t\t\t// PORT (port/REPAIRS.md #109), TEMPORARY: ParticleState's System[,,] grid is not recovered yet (Rewind\n\
\t\t\t\t\t\t// translates neither the 3D array's allocation nor its indexing); without this the exception aborted\n\
\t\t\t\t\t\t// level generation (GridLevelGenerator sets the level's ambient particle volume last). No ambient\n\
\t\t\t\t\t\t// particles until it is re-lifted.\n\
\t\t\t\t\t\tDebug.LogWarning(\"[Port] ambient particles '\" + asset.name + \"' skipped (not recovered yet): \" + ex.Message);\n\
\t\t\t\t\t\treturn;\n\
\t\t\t\t\t}";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let mut done = Vec::new();

    let p_gl = "Footlong/Footlong/PCG/GeneratedLevel.cs";
    let s = tree
        .get(p_gl)
        .with_context(|| format!("109: missing {p_gl}"))?
        .to_string();
    let s = replace_method(
        &s,
        r"public IEnumerable<PropPoint> GetPropPoints\(\)(?=\n\t\t\t\{\n\t\t\t\tint num2 = default;)",
        GET_PROP_POINTS,
    )?;
    tree.set(p_gl, s);
    done.push("Layer.GetPropPoints");

    let p_ai = "Footlong/Footlong/AIManager.cs";
    let s = tree
        .get(p_ai)
        .with_context(|| format!("109: missing {p_ai}"))?
        .to_string();
    let s = replace_once(
        &s,
        "body.WearWearable((SosigWearable)((GameObject)result2).GetComponent<object>());",
        &format!("body.WearWearable(((GameObject)result2).GetComponent<SosigWearable>()); {TAG}"),
        "109: AIManager wearable call",
    )?;
    tree.set(p_ai, s);
    done.push("AIManager wearable");

    let p_amb = "Footlong/Footlong/AmbientParticleManager.cs";
    let s = tree
        .get(p_amb)
        .with_context(|| format!("109: missing {p_amb}"))?
        .to_string();
    let mut s = replace_once(
        &s,
        "ParticleState particleState = new ParticleState(asset);",
        AMBIENT_GUARD,
        "109: AmbientParticleManager.RegisterVolume",
    )?;
    let us = resolve_or_literal(&s, ANCHOR_USING_SYSTEM)?;
    if !s.contains(&us) {
        s = format!("using System;\n{s}");
    }
    tree.set(p_amb, s);
    done.push("AmbientParticleManager guard (temporary)");

    Ok((0, format!("109: {}", done.join(", "))))
}
