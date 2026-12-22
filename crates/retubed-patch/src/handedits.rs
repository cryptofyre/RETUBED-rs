use crate::lib_helpers::{read_text_lf, resolve, Anchor};
use crate::vfs::SourceTree;
use anyhow::{bail, Context, Result};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

const FILE_MARK: &str = "### FILE: ";
const OLD_MARK: &str = "<<<<<<< OLD\n";
const ANCHOR_MARK: &str = "<<<<<<< OLD-ANCHOR ";
const SEP_MARK: &str = "=======\n";
const NEW_MARK: &str = ">>>>>>> NEW\n";

#[derive(Debug, Clone)]
pub enum OldSpec {
    Text(String),
    Anchor(Anchor),
}

#[derive(Debug, Clone)]
pub struct HandEditBlock {
    pub file: String,
    pub old: OldSpec,
    pub new_text: String,
}

fn split_lines_keepends(s: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = 0usize;
    for (idx, b) in s.bytes().enumerate() {
        if b == b'\n' {
            out.push(&s[start..=idx]);
            start = idx + 1;
        }
    }
    if start < s.len() {
        out.push(&s[start..]);
    }
    out
}

pub fn line_starts(s: &str, needle: &str) -> Vec<usize> {
    if needle.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut from = 0usize;
    while let Some(rel) = s[from..].find(needle) {
        let i = from + rel;
        if i == 0 || s.as_bytes()[i - 1] == b'\n' {
            out.push(i);
        }
        from = i + 1;
        while from < s.len() && !s.is_char_boundary(from) {
            from += 1;
        }
    }
    out
}

pub fn parse(text: &str) -> Result<Vec<HandEditBlock>> {
    let lines = split_lines_keepends(text);
    let mut blocks = Vec::new();
    let mut i = 0usize;
    let mut cur_file = String::new();

    while i < lines.len() {
        let l = lines[i];
        if let Some(rest) = l.strip_prefix(FILE_MARK) {
            cur_file = rest.trim().to_string();
            i += 1;
            continue;
        }
        if l == OLD_MARK || l.starts_with(ANCHOR_MARK) {
            let j = lines[i + 1..]
                .iter()
                .position(|&x| x == SEP_MARK)
                .map(|d| i + 1 + d)
                .context("missing ======= separator in hand edit file")?;
            let k = lines[j + 1..]
                .iter()
                .position(|&x| x == NEW_MARK)
                .map(|d| j + 1 + d)
                .context("missing >>>>>>> NEW marker in hand edit file")?;
            let old = if l == OLD_MARK {
                OldSpec::Text(lines[i + 1..j].concat())
            } else {
                let spec = l[ANCHOR_MARK.len()..].trim();
                OldSpec::Anchor(Anchor::parse(spec)?)
            };
            let new_text = lines[j + 1..k].concat();
            blocks.push(HandEditBlock {
                file: cur_file.clone(),
                old,
                new_text,
            });
            i = k + 1;
            continue;
        }
        i += 1;
    }
    Ok(blocks)
}

/// Apply a hand-edit file to `tree` in memory (matches `port/patches/_handedits.py`).
/// Returns `(exit_code, output_text)`. Exit code 3 means keep-going had skipped blocks.
pub fn apply_to_tree(
    tree: &mut SourceTree,
    data_path: &Path,
    tag: &str,
    keep_going: bool,
    report_dir: Option<&Path>,
) -> Result<(i32, String)> {
    let raw = read_text_lf(data_path)
        .with_context(|| format!("read hand edits {}", data_path.display()))?;
    let blocks = parse(&raw)?;
    let mut done = 0usize;
    let mut skipped = 0usize;
    let mut failed: Vec<(String, String, String, String)> = Vec::new();
    let mut cache: BTreeMap<String, String> = BTreeMap::new();
    let mut out_log = String::new();

    for b in blocks {
        if !cache.contains_key(&b.file) {
            if let Some(t) = tree.get(&b.file) {
                cache.insert(b.file.clone(), t.to_string());
            } else if keep_going {
                let old_s = match &b.old {
                    OldSpec::Text(t) => t.clone(),
                    OldSpec::Anchor(a) => format!("(anchor {})\n", a.spec),
                };
                failed.push((b.file, "file missing".to_string(), old_s, b.new_text));
                continue;
            } else {
                bail!("{tag}: missing file {}", b.file);
            }
        }
        let s = cache[&b.file].clone();
        let (old_text, spec_opt) = match &b.old {
            OldSpec::Text(t) => (Some(t.clone()), None),
            OldSpec::Anchor(a) => (resolve(&s, a), Some(a.spec.clone())),
        };
        let hits = match &old_text {
            Some(old) if !old.is_empty() => line_starts(&s, old),
            _ => Vec::new(),
        };
        let n = hits.len();
        if n == 1 {
            let i = hits[0];
            let old = old_text.unwrap();
            let updated = format!("{}{}{}", &s[..i], b.new_text, &s[i + old.len()..]);
            cache.insert(b.file, updated);
            done += 1;
        } else if n == 0 && !b.new_text.is_empty() && !line_starts(&s, &b.new_text).is_empty() {
            skipped += 1;
        } else if keep_going {
            let old_s = match (spec_opt, old_text) {
                (Some(sp), _) => format!("(anchor {sp})\n"),
                (None, Some(t)) => t,
                (None, None) => String::new(),
            };
            failed.push((b.file, format!("OLD found {n} times"), old_s, b.new_text));
        } else {
            let detail = match (spec_opt, old_text) {
                (Some(sp), _) => format!("anchor {sp}"),
                (None, Some(t)) => t.chars().take(400).collect(),
                (None, None) => "(unresolved anchor)".to_string(),
            };
            return Ok((
                1,
                format!("{tag}: {}: OLD occurs {n} times:\n{detail}\n", b.file),
            ));
        }
    }

    let n_files = cache.len();
    for (rel, content) in cache {
        tree.set(rel, content);
    }

    out_log.push_str(&format!(
        "{tag}: {done} hand edits applied, {skipped} already present, {n_files} files\n"
    ));

    if !failed.is_empty() {
        if let Some(rd) = report_dir {
            fs::create_dir_all(rd)?;
            let rp = rd.join(format!("{tag}_failed_hand_edits.txt"));
            let mut body = String::new();
            for (rel, why, old, new_t) in &failed {
                body.push_str(&format!(
                    "{FILE_MARK}{rel}   ({why})\n{OLD_MARK}{old}{SEP_MARK}{new_t}{NEW_MARK}\n"
                ));
            }
            fs::write(&rp, body)?;
            out_log.push_str(&format!(
                "{tag}: {} hand edits NOT applied (keep-going) -> {}\n",
                failed.len(),
                rp.display()
            ));
        }
        return Ok((3, out_log));
    }

    Ok((0, out_log))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lib_helpers::make_anchor;

    #[test]
    fn apply_to_tree_normalizes_crlf_hand_edits() {
        let tmp = tempfile::tempdir().unwrap();
        let mut tree = SourceTree::load_from_disk(tmp.path()).unwrap();
        let orig = "class C {\n\tint a = 1;\n\tint b = 2;\n}\n";
        tree.set("Asm/C.cs", orig.to_string());

        let pos = orig.find("\tint b = 2;\n").unwrap();
        let anchor = make_anchor(orig, pos, "\tint b = 2;\n".len());

        let edits_crlf = format!(
            "### FILE: Asm/C.cs\r\n\
<<<<<<< OLD\r\n\
\tint a = 1;\r\n\
=======\r\n\
\tint a = 10;\r\n\
>>>>>>> NEW\r\n\
<<<<<<< OLD-ANCHOR {anchor}\r\n\
=======\r\n\
\tint b = 20;\r\n\
>>>>>>> NEW\r\n"
        );
        let edits_path = tmp.path().join("edits.txt");
        fs::write(&edits_path, edits_crlf).unwrap();

        let (rc, log) = apply_to_tree(&mut tree, &edits_path, "test", false, None).unwrap();
        assert_eq!(rc, 0, "{log}");
        assert_eq!(
            tree.get("Asm/C.cs").unwrap(),
            "class C {\n\tint a = 10;\n\tint b = 20;\n}\n"
        );
    }
}
