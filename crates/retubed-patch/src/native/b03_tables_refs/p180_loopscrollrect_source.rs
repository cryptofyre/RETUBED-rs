use crate::lib_helpers::{build_table_path, read_text_lf};
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Context, Result};
use fancy_regex::Regex as FancyRegex;
use std::sync::LazyLock;

const TAG: &str = "// REPAIRED (port/REPAIRS.md #180): whole file = LoopScrollRect source at cb18906158c4 (MIT), the revision the game ships";
const ASM: &str = "LoopScrollRect.Runtime";

static ENTRY_RE: LazyLock<FancyRegex> = LazyLock::new(|| {
    crate::lib_helpers::compile_fancy(r"(?ms)^//== FILE ([^\n]+)\n//== EXPECT ([^\n]+)\n(.*?)(?=^//== FILE |\z)")
        .unwrap()
});

pub fn run(tree: &mut SourceTree, ctx: &NativeCtx<'_>) -> Result<(i32, String)> {
    if !tree.has_assembly(ASM) {
        return Ok((0, "180: no LoopScrollRect.Runtime in the tree".to_string()));
    }

    let table_path = build_table_path(ctx, "180_loopscrollrect_source", "cs.txt")?;
    let table = read_text_lf(&table_path)?;

    let mut entries = Vec::new();
    let mut pos = 0usize;
    while let Ok(Some(m)) = ENTRY_RE.captures_from_pos(&table, pos) {
        let full = m.get(0).unwrap();
        entries.push((
            m.get(1).unwrap().as_str().to_string(),
            m.get(2).unwrap().as_str().to_string(),
            m.get(3).unwrap().as_str().to_string(),
        ));
        pos = full.end().max(pos + 1);
    }
    if entries.len() != 12 {
        bail!("180: table has {} files, expected 12", entries.len());
    }

    let mut done = 0usize;
    let mut changed = 0usize;
    for (rel, expect, body) in entries {
        let s = tree
            .get(&rel)
            .with_context(|| format!("180: missing file {rel}"))?;
        if s.starts_with(TAG) {
            done += 1;
            continue;
        }
        let n = s.split('\n').filter(|l| l.trim() == expect).count();
        if n != 1 {
            bail!("180: {rel}: expected declaration {expect:?} x{n}");
        }
        tree.set(rel, format!("{TAG}\n{body}"));
        changed += 1;
    }

    if changed == 0 {
        return Ok((0, "180: already applied".to_string()));
    }
    Ok((
        0,
        format!(
            "180: LoopScrollRect.Runtime: {changed} files replaced by the cb18906158c4 source ({done} already done)"
        ),
    ))
}
