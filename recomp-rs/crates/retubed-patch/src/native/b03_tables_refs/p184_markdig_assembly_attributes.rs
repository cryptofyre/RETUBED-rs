use crate::lib_helpers::{build_table_path, read_text_lf};
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Result};

const ASM: &str = "BrewedInk.MarkdownSupport.Markdig";

pub fn run(tree: &mut SourceTree, ctx: &NativeCtx<'_>) -> Result<(i32, String)> {
    if !tree.has_assembly(ASM) {
        return Ok((0, format!("184: no {ASM} in the tree")));
    }

    let table_path = build_table_path(ctx, "184_markdig_assembly_attributes", "cs.txt")?;
    let raw = read_text_lf(&table_path)?;
    let lines: Vec<&str> = raw.split('\n').collect();
    if lines.first().map(|l| l.trim()) != Some(format!("//== {ASM}").as_str()) {
        bail!("184: table is not for {ASM}");
    }
    let body: Vec<&str> = lines[1..]
        .iter()
        .copied()
        .filter(|l| !l.trim().is_empty())
        .collect();
    if !body
        .iter()
        .any(|l| l.contains(r#"AssemblyFileVersionAttribute("0.36.3.0")"#))
    {
        bail!("184: table lacks AssemblyFileVersion 0.36.3.0");
    }

    let rel = format!("{ASM}/Properties/AssemblyAttributes.cs");
    let text = format!(
        "// GENERATED (port/REPAIRS.md #184) from the game build's assembly metadata.\n{}\n",
        body.join("\n")
    );
    if tree.get(&rel) == Some(text.as_str()) {
        return Ok((0, "184: already applied".to_string()));
    }
    let n_attrs = body.iter().filter(|l| l.starts_with("[assembly:")).count();
    tree.set(rel, text);
    Ok((0, format!("184: {n_attrs} assembly attributes for {ASM}")))
}
