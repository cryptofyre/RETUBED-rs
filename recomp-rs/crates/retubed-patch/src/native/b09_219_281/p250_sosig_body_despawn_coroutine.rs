use crate::lib_helpers::{replace_method, resolve_or_literal};
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Result};

const P: &str = "Footlong/Footlong/AI/SosigBody.cs";
const TAG: &str = "// REPAIRED (port/REPAIRS.md #250)";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    if !tree.exists(P) {
        return Ok((0, "250: Footlong not in this tree".into()));
    }
    let s = tree.get(P).unwrap().to_string();
    if s.contains(TAG) {
        return Ok((0, "250: already applied".into()));
    }

    let needle = resolve_or_literal(
        &s,
        "A1:3267:1:2:38:94615db8195c049e:94615db8195c049e22ae66ae:7deebb9aa92b7d72f782ee6f",
    )?;
    if s.matches(&needle).count() != 1 {
        bail!("250: DespawnCoroutine not found exactly once");
    }
    let i = s.find(&needle).unwrap();
    // Match Python's 1500-char slice safely on UTF-8 boundaries.
    let window: String = s[i..].chars().take(1500).collect();
    if !window.contains("int num = num2;") || !window.contains("sosigBody.despawning = true;") {
        bail!("250: DespawnCoroutine is not the shape this patch expects");
    }

    let new_method = format!(
        "\t\tprivate IEnumerator DespawnCoroutine() {TAG}: re-lifted from <DespawnCoroutine>d__191.MoveNext (0x504AC68)\n\
\t\t{{\n\
\t\t\tif (despawning)\n\
\t\t\t{{\n\
\t\t\t\tyield break;\n\
\t\t\t}}\n\
\t\t\tdespawning = true;\n\
\t\t\tyield return new WaitForSeconds(UnityEngine.Random.Range(15f, 25f));\n\
\t\t\tList<int> randomLinks = new List<int>();\n\
\t\t\trandomLinks.Add(0);\n\
\t\t\trandomLinks.Add(1);\n\
\t\t\trandomLinks.Add(2);\n\
\t\t\trandomLinks.Add(3);\n\
\t\t\trandomLinks.Shuffle();\n\
\t\t\tfor (int l = 0; l < 4; l++)\n\
\t\t\t{{\n\
\t\t\t\tSosigLink link = links[randomLinks[l]];\n\
\t\t\t\tif (link.IsExploded)\n\
\t\t\t\t{{\n\
\t\t\t\t\tcontinue;\n\
\t\t\t\t}}\n\
\t\t\t\tExplodeLink(link, default);\n\
\t\t\t\tyield return new WaitForSeconds(UnityEngine.Random.Range(0.01f, 0.03f));\n\
\t\t\t}}\n\
\t\t\tUnityEngine.Object.Destroy(gameObject);\n\
\t\t}}"
    );

    let out = replace_method(&s, r"private IEnumerator DespawnCoroutine\(\)", &new_method)?;
    tree.set(P, out);
    Ok((0,
        "250: SosigBody.DespawnCoroutine re-lifted (explode the links, destroy the body)".into(),
    ))
}
