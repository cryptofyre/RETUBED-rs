use crate::lib_helpers::{build_table_path, read_text_lf};
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Result};
use std::collections::BTreeMap;

pub fn run(tree: &mut SourceTree, ctx: &NativeCtx<'_>) -> Result<(i32, String)> {
    if !tree.has_assembly("Sirenix.Serialization") {
        return Ok((0, "134: no Sirenix in the tree".to_string()));
    }
    let table_path = build_table_path(ctx, "134_sirenix_assembly_attributes", "cs.txt")?;
    let text = read_text_lf(&table_path)?;

    let mut sections: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut cur: Option<String> = None;
    for line in text.split('\n') {
        if let Some(rest) = line.strip_prefix("//== ") {
            let asm = rest.trim().to_string();
            sections.entry(asm.clone()).or_default();
            cur = Some(asm);
            continue;
        }
        if let Some(ref asm) = cur {
            if !line.trim().is_empty() {
                sections.entry(asm.clone()).or_default().push(line.to_string());
            }
        }
    }

    let mut n = 0usize;
    let n_asm = sections.len();
    for (asm, lines) in sections {
        if !tree.has_assembly(&asm) {
            bail!("134: {asm} not in the tree");
        }
        n += lines.iter().filter(|l| l.starts_with("[assembly:")).count();
        let content = format!(
            "// GENERATED (port/REPAIRS.md #134) from the game build's assembly metadata.\n{}\n",
            lines.join("\n")
        );
        tree.set(format!("{asm}/Properties/AssemblyAttributes.cs"), content);
    }

    Ok((
        0,
        format!("134: {n} assembly attributes in {n_asm} Sirenix assemblies"),
    ))
}
