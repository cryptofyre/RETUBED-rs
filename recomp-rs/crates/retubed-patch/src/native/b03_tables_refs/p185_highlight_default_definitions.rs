use crate::lib_helpers::{build_table_path, read_text_lf, resolve_spec};
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Context, Result};
use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use fancy_regex::Regex as FancyRegex;
use sha2::{Digest, Sha256};
use std::sync::LazyLock;

const TAG: &str = "// REPAIRED (port/REPAIRS.md #185)";
const ASM: &str = "BrewedInk.MarkdownSupport.Highlight";
const EXPECTED_NAME: &str = "Highlight.Resources.DefaultDefinitions.xml";
const OLD_ANCHOR: &str =
    "A1:12:2:0:126:887c03740f247c57:aa2eaa52e2d9c365899ddb98:b1e751c3c405687f4b3459bc";

static RES_RE: LazyLock<FancyRegex> = LazyLock::new(|| {
    crate::lib_helpers::compile_fancy(r"(?ms)^//== RESOURCE (\S+) (\d+) ([0-9a-f]{64})\n(.*?)(?=^//== |\z)").unwrap()
});

pub fn run(tree: &mut SourceTree, ctx: &NativeCtx<'_>) -> Result<(i32, String)> {
    if !tree.has_assembly(ASM) {
        return Ok((0, format!("185: no {ASM} in the tree")));
    }

    let table_path = build_table_path(ctx, "185_highlight_resources", "txt")?;
    let table = read_text_lf(&table_path)?;

    let mut res: Vec<(String, Vec<String>)> = Vec::new();
    let mut pos = 0usize;
    while let Ok(Some(m)) = RES_RE.captures_from_pos(&table, pos) {
        let full = m.get(0).unwrap();
        let name = m.get(1).unwrap().as_str().to_string();
        let expected_size: usize = m.get(2).unwrap().as_str().parse()?;
        let expected_hash = m.get(3).unwrap().as_str();
        let body = m.get(4).unwrap().as_str();
        let lines: Vec<String> = body
            .split('\n')
            .filter(|l| !l.is_empty())
            .map(str::to_string)
            .collect();
        let joined = lines.join("");
        let data = B64
            .decode(joined.as_bytes())
            .with_context(|| format!("185: base64 decode failed for {name}"))?;
        let mut hasher = Sha256::new();
        hasher.update(&data);
        let digest = hex::encode(hasher.finalize());
        if data.len() != expected_size || digest != expected_hash {
            bail!("185: resource {name}: size / hash mismatch");
        }
        res.push((name, lines));
        pos = full.end().max(pos + 1);
    }

    let names: Vec<&str> = res.iter().map(|(n, _)| n.as_str()).collect();
    if names != [EXPECTED_NAME] {
        bail!("185: resources {names:?}");
    }

    let conf_rel = format!("{ASM}/Highlight/Configuration/DefaultConfiguration.cs");
    let new_line = format!(
        "\t\t\tStream manifestResourceStream = executingAssembly.GetManifestResourceStream(\"{EXPECTED_NAME}\") \
         ?? global::Footlong.PortCompat.PortResources_BrewedInk_MarkdownSupport_Highlight.Open(\"{EXPECTED_NAME}\"); \
         {TAG}: the game's embedded resource, from the APK\n"
    );
    let s = tree
        .get(&conf_rel)
        .with_context(|| format!("185: missing file {conf_rel}"))?
        .to_string();
    if s.contains(&new_line) {
        return Ok((0, "185: already applied".to_string()));
    }
    let old = resolve_spec(&s, OLD_ANCHOR)?
        .with_context(|| "185: DefaultConfiguration resource load anchor not found")?;
    let cnt = s.matches(&old).count();
    if cnt != 1 {
        bail!("185: DefaultConfiguration resource load x{cnt}");
    }
    tree.set(conf_rel, s.replace(&old, &new_line));

    let mut out = vec![
        "// Port-added (port/REPAIRS.md #185) - NOT recovered code: the managed resources the game build kept for this".to_string(),
        "// assembly (APK assets/bin/Data/Managed/Resources/BrewedInk.MarkdownSupport.Highlight.dll-resources.dat), which an".to_string(),
        "// assembly compiled from source cannot embed.".to_string(),
        "using System;".to_string(),
        "using System.IO;".to_string(),
        String::new(),
        "namespace Footlong.PortCompat".to_string(),
        "{".to_string(),
        "\tinternal static class PortResources_BrewedInk_MarkdownSupport_Highlight".to_string(),
        "\t{".to_string(),
    ];
    for (i, (_name, lines)) in res.iter().enumerate() {
        out.push(format!(
            "\t\tprivate static readonly string[] Resource{i} = new string[]"
        ));
        out.push("\t\t{".to_string());
        for l in lines {
            out.push(format!("\t\t\t\"{l}\","));
        }
        out.push("\t\t};".to_string());
        out.push(String::new());
    }
    out.push("\t\tpublic static Stream Open(string name)".to_string());
    out.push("\t\t{".to_string());
    for (i, (name, _)) in res.iter().enumerate() {
        out.push(format!("\t\t\tif (name == \"{name}\")"));
        out.push("\t\t\t{".to_string());
        out.push(format!(
            "\t\t\t\treturn new MemoryStream(Convert.FromBase64String(string.Concat(Resource{i})), false);"
        ));
        out.push("\t\t\t}".to_string());
    }
    out.push("\t\t\treturn null;".to_string());
    out.push("\t\t}".to_string());
    out.push("\t}".to_string());
    out.push("}".to_string());
    out.push(String::new());

    let out_rel = format!("{ASM}/PortCompat/PortResources_BrewedInk_MarkdownSupport_Highlight.cs");
    tree.set(out_rel, out.join("\n"));

    let approx_bytes: usize = res[0].1.iter().map(String::len).sum::<usize>() * 3 / 4;
    Ok((
        0,
        format!("185: Highlight: DefaultDefinitions.xml ({approx_bytes} bytes) as a port-added resource"),
    ))
}
