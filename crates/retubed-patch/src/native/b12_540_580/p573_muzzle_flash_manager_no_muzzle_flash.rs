use crate::lib_helpers::{block_end, read_text_lf};
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Context, Result};
use regex::Regex;

const N: &str = "573";
const P: &str = "Footlong/Footlong/MuzzleFlashManager.cs";
const TAG: &str = "// PORT (port/REPAIRS.md #573)";
const HELPER: &str = "Footlong/Footlong/PortCompat/PortMuzzleLight.cs";
const API: &str = "global::Footlong.PortCompat.PortMuzzleLight";
const RENDER_SIG: &str = r"private void BeginRendering\(ScriptableRenderContext \w+, Camera \w+\)";

fn body_start<'a>(s: &'a str, signature_rx: &str, what: &str) -> Result<(usize, &'a str, regex::Captures<'a>)> {
    let re = Regex::new(&format!(r"{signature_rx}\s*\{{"))?;
    let ms: Vec<_> = re.captures_iter(s).collect();
    if ms.len() != 1 {
        bail!("{N}: {what}: x{}", ms.len());
    }
    let caps = ms.into_iter().next().unwrap();
    let a = caps.get(0).unwrap().end() - 1;
    let b = block_end(s, a)?;
    let re_first = Regex::new(r"\n([ \t]+)\S")?;
    let first = re_first
        .captures(&s[a..b])
        .with_context(|| format!("{N}: {what}: an empty body"))?;
    let ind = first.get(1).unwrap().as_str();
    Ok((a + 1, ind, caps))
}

fn body_end<'a>(s: &'a str, signature_rx: &str, what: &str) -> Result<(usize, &'a str)> {
    let re = Regex::new(&format!(r"{signature_rx}\s*\{{"))?;
    let ms: Vec<_> = re.find_iter(s).collect();
    if ms.len() != 1 {
        bail!("{N}: {what}: x{}", ms.len());
    }
    let a = ms[0].end() - 1;
    let close = block_end(s, a)? - 1;
    let Some(rel_k) = s[a..close].rfind('\n') else {
        bail!("{N}: {what}: the closing brace is not on a line of its own");
    };
    let mut k = a + rel_k;
    if !s[k + 1..close].trim().is_empty() {
        bail!("{N}: {what}: the closing brace is not on a line of its own");
    }
    if k > 0 && s.as_bytes()[k - 1] == b'\r' {
        k -= 1;
    }
    let re_first = Regex::new(r"\n([ \t]+)\S")?;
    let first = re_first
        .captures(&s[a..close])
        .with_context(|| format!("{N}: {what}: an empty body"))?;
    let ind = first.get(1).unwrap().as_str();
    Ok((k, ind))
}

fn insert_lines(s: &mut String, nl: &str, at: usize, indent: &str, lines: &[String]) {
    let joined = lines
        .iter()
        .map(|ln| {
            if ln.is_empty() {
                String::new()
            } else {
                format!("{indent}{ln}")
            }
        })
        .collect::<Vec<_>>()
        .join(nl);
    let ins = format!("{nl}{joined}");
    s.insert_str(at, &ins);
}

pub fn run(tree: &mut SourceTree, ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    if !tree.exists(P) {
        return Ok((0, format!("{N}: MuzzleFlashManager not in this tree - skipped")));
    }

    let helper_src = ctx.patches_dir.join("573_PortMuzzleLight.cs");
    if !helper_src.exists() {
        bail!("{N}: 573_PortMuzzleLight.cs missing next to the patch");
    }
    let helper = read_text_lf(&helper_src)?;
    let needs_helper_write = match tree.get(HELPER) {
        None => true,
        Some(existing) => existing.replace("\r\n", "\n") != helper,
    };
    if needs_helper_write {
        tree.set(HELPER.to_string(), helper);
    }

    // Match Python _lib.read() universal-newline decoding (CRLF/CR -> LF)
    let mut s = tree.get(P).unwrap().replace("\r\n", "\n").replace('\r', "\n");
    let adjust = format!("{API}.Adjust(");
    if s.contains(TAG) && s.contains(&adjust) {
        return Ok((0, format!("{N}: already applied")));
    }
    let nl = if s.contains("\r\n") { "\r\n" } else { "\n" };

    let re_field = Regex::new(r"(?m)^[ \t]*private Light (\w+);[ \t]*\r?$")?;
    let fields: Vec<_> = re_field.captures_iter(&s).collect();
    if fields.len() != 1 {
        bail!("{N}: expected one Light field, found {}", fields.len());
    }
    let light = fields[0].get(1).unwrap().as_str().to_string();

    let adjust_lines = vec![format!(
        "{API}.Adjust(this.{light}); {TAG}: -muzzle-light-tiny / -muzzle-light-dark (debug tests): the light as the game left it, made tiny or dark (nothing without them)"
    )];

    if s.contains(TAG) {
        let (at_end, ind_end_ref) =
            body_end(&s, RENDER_SIG, "BeginRendering(ScriptableRenderContext, Camera)")?;
        let ind_end = ind_end_ref.to_string();
        insert_lines(&mut s, nl, at_end, &ind_end, &adjust_lines);
        tree.set(P.to_string(), s);
        return Ok((
            0,
            format!("{N}: MuzzleFlashManager - BeginRendering ends with the -muzzle-light-tiny / -muzzle-light-dark adjustment"),
        ));
    }

    let (at_flash, ind_flash_ref, m_flash) = body_start(
        &s,
        r"public void CreateLightFlash\(Vector3 (?P<p>\w+), Color \w+, float (?P<i>\w+), float (?P<r>\w+), float (?P<d>\w+)\)",
        "CreateLightFlash(Vector3, Color, float, float, float)",
    )?;
    let ind_flash = ind_flash_ref.to_string();
    let flash_p = m_flash.name("p").unwrap().as_str().to_string();
    let flash_i = m_flash.name("i").unwrap().as_str().to_string();
    let flash_r = m_flash.name("r").unwrap().as_str().to_string();
    let flash_d = m_flash.name("d").unwrap().as_str().to_string();

    let (at_render, ind_render_ref, _) =
        body_start(&s, RENDER_SIG, "BeginRendering(ScriptableRenderContext, Camera)")?;
    let ind_render = ind_render_ref.to_string();

    let (at_end, ind_end_ref) =
        body_end(&s, RENDER_SIG, "BeginRendering(ScriptableRenderContext, Camera)")?;
    let ind_end = ind_end_ref.to_string();

    let render_lines = vec![
        format!("if ({API}.Off) {TAG}: -no-muzzle-flash: the muzzle flash light stays off for every render"),
        "{".to_string(),
        format!("\tif (this.{light} != null && this.{light}.enabled)"),
        "\t{".to_string(),
        format!("\t\tthis.{light}.enabled = false;"),
        "\t}".to_string(),
        "\treturn;".to_string(),
        "}".to_string(),
    ];
    let flash_lines = vec![format!(
        "{API}.Report({flash_p}, {flash_i}, {flash_r}, {flash_d}); {TAG}: the flash asked for, for the debug log (one null check when nothing listens)"
    )];

    let mut insertions = vec![
        (at_flash, ind_flash, flash_lines),
        (at_render, ind_render, render_lines),
        (at_end, ind_end, adjust_lines),
    ];
    insertions.sort_by(|x, y| y.0.cmp(&x.0));
    for (at, ind, lines) in insertions {
        insert_lines(&mut s, nl, at, &ind, &lines);
    }

    tree.set(P.to_string(), s);
    Ok((
        0,
        format!("{N}: MuzzleFlashManager - -no-muzzle-flash holds the light off in BeginRendering; CreateLightFlash reports each flash; BeginRendering ends with the -muzzle-light-tiny / -muzzle-light-dark adjustment"),
    ))
}
