use crate::lib_helpers::{replace_method_anchored, replace_once};
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Context, Result};
use regex::{Captures, Regex};

const TAG: &str = "// REPAIRED (port/REPAIRS.md #117)";
const P: &str = "Footlong/Footlong/BoxGridRenderer.cs";

const ANCHOR_GET: &str =
    "A1:223:1:2:51:a14a3c9a2f3cefa1:a14a3c9a2f3cefa17956876d:fdb3a22260c0ab46c1e49cf9";
const ANCHOR_CLEAR: &str =
    "A1:245:1:2:29:a090a81cb4363bea:a090a81cb4363bea72e68788:1a971f7576b3c15443708887";
const ANCHOR_ALLOC: &str =
    "A1:353:2:4:132:3cbd9dc877ea0c93:c4e139d1bc96e72d3a998f29:72d2759e4bc790723618b8bf";

const GET_RENDERER: &str = "\
\t\tpublic BoxRenderer GetRenderer(int x, int y, int z)\n\
\t\t{\n\
\t\t\t// REPAIRED (port/REPAIRS.md #117)\n\
\t\t\tBoxRenderer[,,] array = renderers;\n\
\t\t\treturn (array != null) ? array[x, y, z] : null;\n\
\t\t}\n";

const CLEAR_RENDERERS: &str = "\
\t\tprivate void ClearRenderers()\n\
\t\t{\n\
\t\t\t// REPAIRED (port/REPAIRS.md #117)\n\
\t\t\tBoxRenderer[,,] array = renderers;\n\
\t\t\tif (array != null)\n\
\t\t\t{\n\
\t\t\t\tfor (int i = 0; i < array.GetLength(0); i++)\n\
\t\t\t\t{\n\
\t\t\t\t\tfor (int j = 0; j < array.GetLength(1); j++)\n\
\t\t\t\t\t{\n\
\t\t\t\t\t\tfor (int k = 0; k < array.GetLength(2); k++)\n\
\t\t\t\t\t\t{\n\
\t\t\t\t\t\t\tif ((bool)array[i, j, k].gameObject)\n\
\t\t\t\t\t\t\t{\n\
\t\t\t\t\t\t\t\tUnityEngine.Object.DestroyImmediate(array[i, j, k].gameObject);\n\
\t\t\t\t\t\t\t}\n\
\t\t\t\t\t\t}\n\
\t\t\t\t\t}\n\
\t\t\t\t}\n\
\t\t\t}\n\
\t\t\trenderers = null;\n\
\t\t}\n";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let s = tree
        .get(P)
        .with_context(|| format!("117: missing {P}"))?
        .to_string();

    let s = replace_method_anchored(&s, ANCHOR_GET, GET_RENDERER, "117: GetRenderer")?;
    let s = replace_method_anchored(&s, ANCHOR_CLEAR, CLEAR_RENDERERS, "117: ClearRenderers")?;
    let s = replace_once(
        &s,
        ANCHOR_ALLOC,
        &format!("renderers = new BoxRenderer[m_grid.x, m_grid.y, m_grid.z]; {TAG}"),
        "117: allocation",
    )?;

    let re_store = Regex::new(
        r#"(?m)^([ \t]*)long num22 = __Rewind\.Opaque<long>\("__load8\(__address\(__reference_arithmetic\(\(t71 \+ 16L\)\)\)\)"\);\n[ \t]*__Rewind\.Effect\("__store8\(__address\(\(__address\(__reference_arithmetic\(\(t71 [^\n]*\n"#,
    )?;
    let mut n = 0usize;
    let s = re_store
        .replace_all(&s, |caps: &Captures<'_>| {
            n += 1;
            format!(
                "{}array[(int)num11, (int)num15, (int)num20] = boxRenderer; {TAG}\n",
                &caps[1]
            )
        })
        .into_owned();
    if n != 1 {
        bail!("117: store: {n}");
    }

    let left = Regex::new(r"__Rewind\.(?:Opaque|Effect|Reference)")?
        .find_iter(&s)
        .count();
    tree.set(P, s);
    Ok((0,
        format!("117: BoxGridRenderer renderers grid; placeholders left: {left}"),
    ))
}
