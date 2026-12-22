use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::Result;
use regex::Regex;
use std::sync::LazyLock;

static ACCESS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?m)^(?P<ind>[ \t]*)(?P<dst>\w+\.\w+)\.m_Access = (?P<tmp>\w+);[ \t]*\n").unwrap()
});
static STORE_END: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[ \t]*\w+\.\w+(?:\.\w+)* = [^;\n]+;[ \t]*\n$").unwrap());
static STRAGGLER_HDR: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?m)^[ \t]*(?P<dst>\w+\.\w+) = [\w.]+; // REPAIRED \(port/REPAIRS\.md #047\)")
        .unwrap()
});

pub fn run(tree: &mut SourceTree, _ctx: &NativeCtx<'_>) -> Result<(i32, String)> {
    let results = tree.par_transform_cs(|_, orig| {
        if !orig.contains(".m_Access = ") && !orig.contains("#047") {
            return (None, 0usize);
        }
        let mut s = orig.to_string();
        let mut n_fold = 0usize;

        loop {
            let mut found: Option<(usize, String, String, String)> = None;
            for c in ACCESS.captures_iter(&s) {
                let m0 = c.get(0).unwrap();
                let tmp = &c["tmp"];
                let src_re = Regex::new(&format!(
                    r"\b{} = (?P<src>[\w.]+)\.m_Access;",
                    regex::escape(tmp)
                ))
                .unwrap();
                if let Some(last_src) = src_re.captures_iter(&s[..m0.start()]).last() {
                    found = Some((
                        m0.start(),
                        c["ind"].to_string(),
                        c["dst"].to_string(),
                        last_src["src"].to_string(),
                    ));
                    break;
                }
            }
            let Some((c_start, ind, dst, src)) = found else {
                break;
            };

            let dst_esc = regex::escape(&dst);
            let mut start = c_start;
            while start > 0 {
                let ps = s[..start - 1].rfind('\n').map_or(0, |i| i + 1);
                if STORE_END.is_match(&s[ps..start]) {
                    start = ps;
                } else {
                    break;
                }
            }

            let dst_store_re = Regex::new(&format!(
                r"^[ \t]*{dst_esc}\.m_\w+(?:\.\w+)* = [^;\n]+;[ \t]*\n$"
            ))
            .unwrap();
            let mut i = start;
            let mut lines: Vec<(usize, usize)> = Vec::new();
            while let Some(rel_nl) = s[i..].find('\n') {
                let e = i + rel_nl;
                let line = &s[i..e + 1];
                if dst_store_re.is_match(line) {
                    lines.push((i, e + 1));
                } else if !STORE_END.is_match(line) {
                    break;
                }
                i = e + 1;
            }
            if lines.is_empty() {
                break;
            }

            let first = lines[0].0;
            let mut new_s = format!(
                "{}{ind}{dst} = {src}; // REPAIRED (port/REPAIRS.md #047): whole lookup copy\n",
                &s[..first]
            );
            let mut pos = lines[0].1;
            for &(a, b) in &lines[1..] {
                new_s.push_str(&s[pos..a]);
                pos = b;
            }
            new_s.push_str(&s[pos..]);
            s = new_s;
            n_fold += 1;
        }

        // Stragglers: field stores into a lookup that is copied whole nearby
        let mut changed = true;
        while changed {
            changed = false;
            let hits: Vec<(usize, usize, String)> = STRAGGLER_HDR
                .captures_iter(&s)
                .map(|w| {
                    let m0 = w.get(0).unwrap();
                    (m0.start(), m0.end(), w["dst"].to_string())
                })
                .collect();
            for (ws, we, dst) in hits {
                let dst_esc = regex::escape(&dst);
                let mut lo_floor = ws.saturating_sub(3000);
                while lo_floor > 0 && !s.is_char_boundary(lo_floor) {
                    lo_floor -= 1;
                }
                let lo = s[..lo_floor].rfind('\n').unwrap_or(0);
                let mut hi_ceil = (we + 3000).min(s.len());
                while hi_ceil < s.len() && !s.is_char_boundary(hi_ceil) {
                    hi_ceil += 1;
                }
                let hi = s[hi_ceil..].find('\n').map_or(s.len(), |d| hi_ceil + d);
                let seg_re = Regex::new(&format!(
                    r"(?m)^[ \t]*{dst_esc}\.m_\w+(?:\.\w+)* = [^;\n]+;[ \t]*\n"
                ))
                .unwrap();
                let mut k = 0usize;
                let seg2 = seg_re
                    .replace_all(&s[lo..hi], |_: &regex::Captures| {
                        k += 1;
                        ""
                    })
                    .into_owned();
                if k > 0 {
                    s = format!("{}{seg2}{}", &s[..lo], &s[hi..]);
                    n_fold += k;
                    changed = true;
                    break;
                }
            }
        }

        let changed_opt = (s != orig).then_some(s);
        (changed_opt, n_fold)
    });

    let n_fold: usize = results.into_iter().map(|(_, n)| n).sum();
    Ok((0, format!("047: lookup copies folded {n_fold}\n")))
}
