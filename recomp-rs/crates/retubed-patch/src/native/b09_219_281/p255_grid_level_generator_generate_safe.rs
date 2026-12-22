use crate::lib_helpers::resolve_or_literal;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Result};

const P: &str = "Footlong/Footlong/PCG/GridLevelGenerator.cs";
const TAG: &str = "// REPAIRED (port/REPAIRS.md #255)";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    if !tree.exists(P) {
        return Ok((0, "255: GridLevelGenerator not in the tree".into()));
    }
    let s = tree.get(P).unwrap().to_string();
    if s.contains(TAG) {
        return Ok((0, "255: already applied".into()));
    }

    let old = "\t\t\tcatch (OperationCanceledException)\n\
\t\t\t{\n\
\t\t\t}\n\
\t\t\tcatch (Exception exception)\n\
\t\t\t{\n\
\t\t\t\tDebug.LogException(exception, this);\n\
\t\t\t}";
    let new = format!(
        "\t\t\tcatch (Exception ex) {TAG}: one catch (Exception), 0x4F8C560..0x4F8C604\n\
\t\t\t{{\n\
\t\t\t\tDebug.LogError(\"Error during level generation. See next log for details.\", this);\n\
\t\t\t\tDebug.LogError(ex.ToString());\n\
\t\t\t}}"
    );

    let needle = resolve_or_literal(
        &s,
        "A1:3250:1:2:67:c0c3ab4e523238d7:c0c3ab4e523238d764667b13:1e27f9053af675f3e706817a",
    )?;
    let i = s
        .find(&needle)
        .ok_or_else(|| anyhow::anyhow!("255: GenerateSafe not found"))?;
    let j = s[i..]
        .find(old)
        .map(|off| i + off)
        .ok_or_else(|| anyhow::anyhow!("255: #103's handler not found in GenerateSafe"))?;
    if j > i + 600 || s.matches(old).count() != 1 {
        bail!("255: #103's handler not found in GenerateSafe");
    }

    let out = format!("{}{new}{}", &s[..j], &s[j + old.len()..]);
    tree.set(P, out);
    Ok((0,
        "255: GridLevelGenerator.GenerateSafe logs as the game does (LogError x2, no cancellation case)".into(),
    ))
}
