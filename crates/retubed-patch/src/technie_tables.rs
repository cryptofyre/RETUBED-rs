use crate::lib_helpers::{block_end, replace_method};
use crate::vfs::SourceTree;
use anyhow::{bail, Context, Result};
use fancy_regex::Regex as FancyRegex;
use regex::Regex;
use std::sync::LazyLock;

pub const ASM: &str = "TechniePhysicsCreator";

static FILE_ENTRY_RE: LazyLock<FancyRegex> =
    LazyLock::new(|| crate::lib_helpers::compile_fancy(r"(?ms)^//== FILE ([^\n]+)\n(.*?)(?=^//== FILE |\z)").unwrap());
static USING_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?m)^//== USING ([^\n]+)\n").unwrap());
static ITEM_RE: LazyLock<FancyRegex> = LazyLock::new(|| {
    crate::lib_helpers::compile_fancy(
        r"(?ms)^//== (METHOD|TYPE|FIELD) ([^\n]+)\n(.*?)(?=^//== (?:METHOD|TYPE|FIELD) |\z)",
    )
    .unwrap()
});
static ADD_USING_RE: LazyLock<FancyRegex> =
    LazyLock::new(|| crate::lib_helpers::compile_fancy(r"(?m)^(using [^\n]+;\n)(?!using )").unwrap());

pub fn have_assembly(tree: &SourceTree) -> bool {
    tree.has_assembly(ASM)
}

fn tag_first_line(body: &str, tag: &str) -> String {
    let mut lines: Vec<String> = body
        .trim_end_matches('\n')
        .split('\n')
        .map(str::to_string)
        .collect();
    for line in &mut lines {
        let tr = line.trim();
        if !tr.is_empty() && !tr.starts_with('[') {
            line.push(' ');
            line.push_str(tag);
            break;
        }
    }
    lines.join("\n")
}

pub struct TableFile {
    pub path: String,
    pub usings: Vec<String>,
    pub items: Vec<(String, String, String)>,
}

pub fn parse(text: &str) -> Vec<TableFile> {
    let mut out = Vec::new();
    let mut pos = 0usize;
    while let Ok(Some(m)) = FILE_ENTRY_RE.captures_from_pos(text, pos) {
        let full = m.get(0).unwrap();
        let f = m.get(1).unwrap().as_str().trim().to_string();
        let rest_raw = m.get(2).unwrap().as_str();
        let usings: Vec<String> = USING_RE
            .captures_iter(rest_raw)
            .map(|c| c[1].to_string())
            .collect();
        let rest = USING_RE.replace_all(rest_raw, "").into_owned();
        let mut items = Vec::new();
        let mut ip = 0usize;
        while let Ok(Some(im)) = ITEM_RE.captures_from_pos(&rest, ip) {
            let im_full = im.get(0).unwrap();
            items.push((
                im.get(1).unwrap().as_str().to_string(),
                im.get(2).unwrap().as_str().to_string(),
                im.get(3).unwrap().as_str().to_string(),
            ));
            ip = im_full.end().max(ip + 1);
        }
        out.push(TableFile {
            path: f,
            usings,
            items,
        });
        pos = full.end().max(pos + 1);
    }
    out
}

/// Apply a Technie member-replacement table (exact port of `_technie_tables.apply_table`).
/// Returns `(replaced, skipped, message)`.
pub fn apply_table(
    tree: &mut SourceTree,
    text: &str,
    tag: &str,
    label: &str,
) -> Result<(usize, usize, String)> {
    let mut n = 0usize;
    let mut skipped = 0usize;
    for tf in parse(text) {
        let mut s = tree
            .get(&tf.path)
            .with_context(|| format!("{label}: missing file {}", tf.path))?
            .to_string();
        for u in &tf.usings {
            let needle = format!("using {u};");
            if !s.contains(&needle) {
                if let Ok(Some(m)) = ADD_USING_RE.find(&s) {
                    let insert = format!("{}{needle}\n", m.as_str());
                    s = format!("{}{insert}{}", &s[..m.start()], &s[m.end()..]);
                }
            }
        }
        for (kind, rx, body) in &tf.items {
            let new = tag_first_line(body, tag);
            if !new.trim().is_empty() && s.contains(new.trim()) {
                skipped += 1;
                continue;
            }
            match kind.as_str() {
                "FIELD" => {
                    let old = rx.trim_end_matches('\n');
                    let old_nl = format!("{old}\n");
                    let cnt = s.matches(&old_nl).count();
                    if cnt != 1 {
                        bail!(
                            "{label}: {}: field line {:?}: {} matches",
                            tf.path,
                            old.trim(),
                            s.matches(old).count()
                        );
                    }
                    s = s.replacen(&old_nl, &format!("{new}\n"), 1);
                }
                "TYPE" => {
                    let re = crate::lib_helpers::compile_fancy(rx)?;
                    let mut ms = Vec::new();
                    let mut p = 0usize;
                    while let Ok(Some(m)) = re.find_from_pos(&s, p) {
                        ms.push((m.start(), m.end()));
                        p = m.end().max(p + 1);
                    }
                    if ms.len() != 1 {
                        bail!("{label}: {}: type {rx:?}: {} matches", tf.path, ms.len());
                    }
                    let (mstart, mend) = ms[0];
                    let mut st = s[..mstart].rfind('\n').map_or(0, |i| i + 1);
                    while st > 0 {
                        let pe = st - 1;
                        let ps = s[..pe].rfind('\n').map_or(0, |i| i + 1);
                        if s[ps..pe].trim().starts_with('[') {
                            st = ps;
                        } else {
                            break;
                        }
                    }
                    let brace = s[mend..]
                        .find('{')
                        .map(|x| mend + x)
                        .with_context(|| format!("{label}: {}: missing '{{' for type {rx:?}", tf.path))?;
                    let end = block_end(&s, brace)?;
                    s = format!("{}{new}{}", &s[..st], &s[end..]);
                }
                _ => {
                    s = replace_method(&s, rx, &new)
                        .with_context(|| format!("{label}: {}", tf.path))?;
                }
            }
            n += 1;
        }
        tree.set(tf.path, s);
    }
    let msg = format!("{label}: {n} members replaced, {skipped} already present");
    Ok((n, skipped, msg))
}
