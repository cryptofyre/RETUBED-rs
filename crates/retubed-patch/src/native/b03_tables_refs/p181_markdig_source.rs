use crate::lib_helpers::{build_table_path, read_text_lf};
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Result};
use fancy_regex::Regex as FancyRegex;
use regex::Regex;
use std::collections::BTreeSet;
use std::sync::LazyLock;

const TAG: &str = "// REPAIRED (port/REPAIRS.md #181): Markdig source at 8e22754db405 (BSD-2-Clause), rewritten to C# 9";
const ASM: &str = "BrewedInk.MarkdownSupport.Markdig";

static ENTRY_RE: LazyLock<FancyRegex> =
    LazyLock::new(|| crate::lib_helpers::compile_fancy(r"(?ms)^//== FILE ([^\n]+)\n(.*?)(?=^//== FILE |\z)").unwrap());
static DECL_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?m)^\s*(?:\[[^\]\n]*\]\s*)*(?:(?:public|private|internal|protected|static|sealed|abstract|readonly|ref|unsafe|partial|new)\s+)*(?:class|struct|interface|enum|record)\s+(\w+)",
    )
    .unwrap()
});
static DELEG_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?m)^\s*(?:(?:public|private|internal|protected|unsafe|new)\s+)*delegate\s+[\w<>\[\],.? ]+?\s(\w+)\s*[<(]",
    )
    .unwrap()
});

const EMBEDDED: &[&str] = &[
    "EmbeddedAttribute",
    "NullableAttribute",
    "NullableContextAttribute",
    "RefSafetyRulesAttribute",
    "Unset",
];

fn collect_type_names(text: &str, out: &mut BTreeSet<String>) {
    for c in DECL_RE.captures_iter(text) {
        out.insert(c[1].to_string());
    }
    for c in DELEG_RE.captures_iter(text) {
        out.insert(c[1].to_string());
    }
}

pub fn run(tree: &mut SourceTree, ctx: &NativeCtx<'_>) -> Result<(i32, String)> {
    if !tree.has_assembly(ASM) {
        return Ok((0, format!("181: no {ASM} in the tree")));
    }

    let table_path = build_table_path(ctx, "181_markdig_source", "cs.txt")?;
    let table = read_text_lf(&table_path)?;

    let mut entries = Vec::new();
    let mut pos = 0usize;
    while let Ok(Some(m)) = ENTRY_RE.captures_from_pos(&table, pos) {
        let full = m.get(0).unwrap();
        entries.push((
            m.get(1).unwrap().as_str().to_string(),
            m.get(2).unwrap().as_str().to_string(),
        ));
        pos = full.end().max(pos + 1);
    }
    if entries.len() != 304 {
        bail!("181: table has {} files, expected 304", entries.len());
    }

    if let Some(marker) = tree.get(&entries[0].0) {
        if marker.starts_with(TAG) {
            return Ok((0, "181: already applied".to_string()));
        }
    }

    let old_files = tree.assembly_paths(ASM);
    let mut old_names = BTreeSet::new();
    for f in &old_files {
        if let Some(text) = tree.get(f) {
            collect_type_names(text, &mut old_names);
        }
    }
    let mut new_names = BTreeSet::new();
    for (_, body) in &entries {
        collect_type_names(body, &mut new_names);
    }

    let lost: Vec<&str> = old_names
        .difference(&new_names)
        .filter(|n| !n.starts_with("CG_") && !n.starts_with("__") && !EMBEDDED.contains(&n.as_str()))
        .map(String::as_str)
        .collect();
    if !lost.is_empty() {
        bail!("181: types of the recovered assembly the source lacks: {lost:?}");
    }
    if old_files.len() != 321 {
        bail!(
            "181: the recovered assembly has {} files, expected 321",
            old_files.len()
        );
    }

    let old_count = old_files.len();
    for f in old_files {
        tree.remove(&f);
    }
    let new_count = entries.len();
    for (rel, body) in entries {
        tree.set(rel, format!("{TAG}\n{body}"));
    }

    Ok((
        0,
        format!("181: {ASM}: {old_count} recovered files replaced by {new_count} Markdig source files"),
    ))
}
