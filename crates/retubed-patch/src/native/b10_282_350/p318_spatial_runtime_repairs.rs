use crate::lib_helpers::{replace_method_anchored, resolve_or_literal};
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Context, Result};
use fancy_regex::Regex as FancyRegex;

const TAG: &str = "// REPAIRED (port/REPAIRS.md #318)";
const ASM: &str = "atmoky.truespatialfmod.runtime";

fn count_fancy(s: &str, re: &FancyRegex) -> usize {
    let mut count = 0usize;
    let mut pos = 0usize;
    while let Ok(Some(m)) = re.find_from_pos(s, pos) {
        count += 1;
        pos = m.end().max(pos + 1);
    }
    count
}

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    if !tree.has_assembly(ASM) {
        return Ok((0, format!("318: no {ASM} in the tree - nothing to do")));
    }

    let mut msgs: Vec<String> = Vec::new();

    // 1. the probe group's default probes
    let p1 = format!("{ASM}/AtmokyOcclusionProbeGroup.cs");
    let orig1 = tree
        .get(&p1)
        .with_context(|| format!("318: missing {p1}"))?;
    if !orig1.contains(TAG) {
        let pat = crate::lib_helpers::compile_fancy(
            r"(\t+)AtmokyOcclusionProbe (\w+) = new AtmokyOcclusionProbe\(\);\n\t+\2\.position = (new Vector3\([^;]*\));\n",
        )?;
        let n = count_fancy(orig1, &pat);
        if n != 8 {
            bail!("318: expected 8 default probes in AtmokyOcclusionProbeGroup, found {n}");
        }
        let s = pat
            .replace_all(orig1, |caps: &fancy_regex::Captures| {
                format!(
                    "{}AtmokyOcclusionProbe {} = new AtmokyOcclusionProbe({}); {TAG}: the inlined constructor\n",
                    &caps[1], &caps[2], &caps[3]
                )
            })
            .into_owned();
        tree.set(p1, s);
        msgs.push(
            "318: AtmokyOcclusionProbeGroup - default probes through AtmokyOcclusionProbe(Vector3)"
                .into(),
        );
    } else {
        msgs.push("318: AtmokyOcclusionProbeGroup already applied".into());
    }

    // 2. the version check's catch handlers
    let p2 = format!("{ASM}/AtmokyVersionCheck.cs");
    let orig2 = tree
        .get(&p2)
        .with_context(|| format!("318: missing {p2}"))?;
    if !orig2.contains(TAG) {
        let sig_anchor =
            "A1:25:1:1:42:fc47e26ed1ca227c:fc47e26ed1ca227c3ffa63b9:a7069509b55de9f26aee7d54";
        let sig = resolve_or_literal(orig2, sig_anchor)?;
        if orig2.matches("__Rewind.Effect(").count() != 3 || !orig2.contains(&sig) {
            bail!("318: AtmokyVersionCheck.OnRuntimeInitialized is not the recovered text");
        }
        for spec in [
            "A1:39:1:15:52:f3239707a1e2e093:f3239707a1e2e093073c9954:a51c61a6ee4e8af982d28d48",
            "A1:66:1:13:46:054a65586fca11e4:054a65586fca11e421bf6256:941a69431f26cdba9b202f17",
            "A1:68:1:13:67:50b754ed83099dbb:50b754ed83099dbb4fafc622:ef4f98dee330cbb50951eb92",
            "A1:86:1:13:69:d39df4967fa8a63d:d39df4967fa8a63d1fd4435f:74c4979b842fb53082eb08c8",
            "A1:88:1:13:107:ca29c4ca378d9475:ca29c4ca378d9475f81630cb:5151e36ffd2b790a01a36cbe",
            "A1:78:1:22:30:f2d5cabbaa1c4643:f2d5cabbaa1c4643ffc64d3a:85d5bfa5f7b49492b24331a3",
            "A1:40:1:3:40:46a7f38d2690c8c3:46a7f38d2690c8c34d5dfaf6:98d7544ec727d4253d2ca58b",
        ] {
            let lit = resolve_or_literal(orig2, spec)?;
            let c = orig2.matches(&lit).count();
            if c != 1 {
                bail!("318: AtmokyVersionCheck: {spec:?} x{c}");
            }
        }
        let body = format!(
            "\t[RuntimeInitializeOnLoadMethod]\n\
\tprivate static void OnRuntimeInitialized()\n\
\t{{\n\
\t\ttry\n\
\t\t{{\n\
\t\t\tint num2 = atmokyTrueSpatialFMOD_GetMajorVersion();\n\
\t\t\tint num3 = atmokyTrueSpatialFMOD_GetMinorVersion();\n\
\t\t\tint num4 = atmokyTrueSpatialFMOD_GetPatchVersion();\n\
\t\t\tDebug.Log($\"Atmoky TrueSpatial FMOD Version: {{num2}}.{{num3}}.{{num4}}\");\n\
\t\t\tif (num2 != 2 || num3 != 1 || num4 != 6)\n\
\t\t\t{{\n\
\t\t\t\tDebug.LogWarning(\"Atmoky TrueSpatial FMOD version mismatch. Expected version: \" + $\"{{2}}.{{1}}.{{6}}, but found runtime version: \" + $\"{{num2}}.{{num3}}.{{num4}}. Please make sure you have the correct version of the \" + \"Atmoky TrueSpatial FMOD runtimes imported. You can reimport the runtimes via atmoky -> Import Runtimes.\");\n\
\t\t\t}}\n\
\t\t}}\n\
\t\tcatch (DllNotFoundException ex) {TAG}: three catch clauses; IL2CPP's active-exception slots dropped\n\
\t\t{{\n\
\t\t\tDebug.LogError(\"Failed to load the atmokyTrueSpatial library: \" + ex.Message + \". Make sure you imported the Runtimes via atmoky -> Import Runtimes\");\n\
\t\t}}\n\
\t\tcatch (EntryPointNotFoundException ex2)\n\
\t\t{{\n\
\t\t\tDebug.LogError(\"Failed to find a required function in the atmokyTrueSpatial library: \" + ex2.Message + \". You might have older version of the runtimes, please re-import the runtimes via atmoky -> Import Runtimes\");\n\
\t\t}}\n\
\t\tcatch (Exception ex3)\n\
\t\t{{\n\
\t\t\tDebug.LogError(\"An unexpected error occurred: \" + ex3.Message);\n\
\t\t}}\n\
\t}}\n"
        );
        let s = replace_method_anchored(orig2, sig_anchor, &body, "318: OnRuntimeInitialized")?;
        tree.set(p2, s);
        msgs.push("318: AtmokyVersionCheck - catch clauses".into());
    } else {
        msgs.push("318: AtmokyVersionCheck already applied".into());
    }

    Ok((0, msgs.join("; ")))
}
