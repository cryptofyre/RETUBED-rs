use super::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Result};
use regex::Regex;
use std::collections::HashMap;
use std::fs;
use std::sync::LazyLock;

const LEGACY: &str = "v200551";

static TOK: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"__native_0x([0-9A-F]+)|0x([0-9A-F]+)|(\d+)").unwrap());

#[inline]
fn is_word_or_dot(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '.'
}

pub fn run(tree: &mut SourceTree, ctx: &NativeCtx<'_>) -> Result<(i32, String)> {
    if ctx.game_version == LEGACY {
        return Ok((
            0,
            format!(
                "000: reference build {}, nothing to renumber\n",
                ctx.game_version
            ),
        ));
    }
    let map_path = ctx
        .patches_dir
        .join(format!("000_build_map.{}.tsv", ctx.game_version));
    if !map_path.exists() {
        bail!(
            "000: no build map for {}; run _analysis/tools/buildmap/make_build_map.py",
            ctx.game_version
        );
    }

    let raw = fs::read_to_string(&map_path)?;
    let mut native: HashMap<String, String> = HashMap::new();
    let mut slot: HashMap<String, String> = HashMap::new();
    for line in raw.lines() {
        let line = line.trim_end_matches('\r');
        if line.is_empty() {
            continue;
        }
        let mut parts = line.split('\t');
        if let (Some(k), Some(n), Some(r)) = (parts.next(), parts.next(), parts.next()) {
            if k == "native" {
                native.insert(n.to_string(), r.to_string());
            } else {
                slot.insert(n.to_string(), r.to_string());
            }
        }
    }

    let results = tree.par_transform_cs(|_rel, s| {
        if !s.contains("__native_0x") && !s.contains("0x") && !has_long_digits(s) {
            return (None, (0usize, 0usize, 0usize, false));
        }
        let mut out = String::new();
        let mut last = 0usize;
        let mut c_native = 0usize;
        let mut c_slot = 0usize;
        let mut c_hex = 0usize;
        let mut changed = false;

        for caps in TOK.captures_iter(s) {
            let m = caps.get(0).unwrap();
            let rep = if let Some(g1) = caps.get(1) {
                match native.get(g1.as_str()) {
                    Some(r) => {
                        c_native += 1;
                        Some(format!("__native_0x{r}"))
                    }
                    None => None,
                }
            } else if let Some(g2) = caps.get(2) {
                let h = g2.as_str();
                let valid_len = (6..=9).contains(&h.len());
                let prev_bad = s[..m.start()].chars().next_back().is_some_and(is_word_or_dot);
                let next_bad = s[m.end()..].chars().next().is_some_and(is_word_or_dot);
                if valid_len && !prev_bad && !next_bad {
                    let mapped = native.get(h).cloned().or_else(|| {
                        let dec = u64::from_str_radix(h, 16).ok()?;
                        let d = slot.get(&dec.to_string())?;
                        let dv: u64 = d.parse().ok()?;
                        Some(format!("{dv:X}"))
                    });
                    match mapped {
                        Some(r) => {
                            c_hex += 1;
                            Some(format!("0x{r}"))
                        }
                        None => None,
                    }
                } else {
                    None
                }
            } else if let Some(g3) = caps.get(3) {
                let d = g3.as_str();
                let valid_len = (9..=10).contains(&d.len());
                let prev_bad = s[..m.start()].chars().next_back().is_some_and(is_word_or_dot);
                let mut after = s[m.end()..].chars();
                let next_ch = match after.next() {
                    Some('L') => after.next(),
                    other => other,
                };
                let next_bad = next_ch.is_some_and(is_word_or_dot);
                if valid_len && !prev_bad && !next_bad {
                    match slot.get(d) {
                        Some(r) => {
                            c_slot += 1;
                            Some(r.clone())
                        }
                        None => None,
                    }
                } else {
                    None
                }
            } else {
                None
            };

            if let Some(r) = rep {
                out.push_str(&s[last..m.start()]);
                out.push_str(&r);
                last = m.end();
                changed = true;
            }
        }

        if changed {
            out.push_str(&s[last..]);
            (Some(out), (c_native, c_slot, c_hex, true))
        } else {
            (None, (0, 0, 0, false))
        }
    });

    let mut tot_n = 0usize;
    let mut tot_s = 0usize;
    let mut tot_h = 0usize;
    let mut files = 0usize;
    for (_, (n, s, h, ch)) in results {
        tot_n += n;
        tot_s += s;
        tot_h += h;
        if ch {
            files += 1;
        }
    }

    Ok((
        0,
        format!(
            "000: {} -> {LEGACY} numbering: {tot_n} native addresses, {tot_s} slots, {tot_h} hex addresses in notes, {files} files\n",
            ctx.game_version
        ),
    ))
}

#[inline]
fn has_long_digits(s: &str) -> bool {
    let mut run = 0usize;
    for b in s.bytes() {
        if b.is_ascii_digit() {
            run += 1;
            if run >= 9 {
                return true;
            }
        } else {
            run = 0;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tok_boundary_matching() {
        let tmp = tempfile::tempdir().unwrap();
        let map_path = tmp.path().join("000_build_map.v200599.tsv");
        fs::write(
            &map_path,
            "native\t1234\tABCD\nnative\t12345678\t87654321\nslot\t1234567890\t9876543210\nslot\t123456789\t999999999\n",
        )
        .unwrap();

        let src = [
            "__native_0x1234",
            "0x12345678",
            "0x1234567890",
            "foo0x12345678",
            "1234567890L",
            "12345678901",
            "a123456789",
            "123456789",
            "123456789Lx",
        ]
        .join("\n");

        let mut tree = SourceTree::load_from_disk(tmp.path()).unwrap();
        tree.set("Asm/Test.cs", src);
        let ctx = NativeCtx {
            patches_dir: tmp.path(),
            game_version: "v200599",
            keep_going: false,
            report_dir: None,
            derived_dir: None,
            libil2cpp_path: None,
            rewrite_pcvr: false,
            gate: None,
        };
        let (rc, log) = run(&mut tree, &ctx).unwrap();
        assert_eq!(rc, 0, "{log}");
        let out: Vec<&str> = tree.get("Asm/Test.cs").unwrap().lines().collect();
        assert_eq!(
            out,
            vec![
                "__native_0xABCD",
                "0x87654321",
                "0x1234567890",
                "foo0x12345678",
                "9876543210L",
                "12345678901",
                "a123456789",
                "999999999",
                "123456789Lx",
            ]
        );
    }
}
