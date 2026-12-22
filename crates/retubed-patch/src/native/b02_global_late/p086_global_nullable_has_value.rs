use super::{count_newlines, start_chars_before};
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::Result;
use regex::Regex;
use std::sync::LazyLock;

static SITE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"__Rewind\.Opaque<(?P<t>long|int)>\("__struct_bits\((?P<x>\w+)\)"\) & 0xFF(?P<l>L?)\b"#)
        .unwrap()
});
static LINE_VAL: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\b(\w+)\.(?:GetValueOrDefault\(\)|Value\b)").unwrap());

pub fn run(tree: &mut SourceTree, _ctx: &NativeCtx<'_>) -> Result<(i32, String)> {
    let results = tree.par_transform_cs(|rel, s| {
        if !s.contains("__struct_bits(") || !s.contains("& 0xFF") {
            return (None, (0usize, Vec::new()));
        }
        let mut out = String::new();
        let mut last = 0usize;
        let mut k = 0usize;
        let mut report = Vec::new();

        for m in SITE.captures_iter(s) {
            let full = m.get(0).unwrap();
            let x = &m["x"];
            let ls = s[..full.start()].rfind('\n').map_or(0, |i| i + 1);
            let le = s[full.end()..]
                .find('\n')
                .map_or(s.len(), |d| full.end() + d);
            let line = &s[ls..le];
            let b_start = start_chars_before(s, full.start(), 6000);
            let before = &s[b_start..full.start()];
            let p_start = start_chars_before(s, full.start(), 20000);
            let before_20k = &s[p_start..full.start()];

            let decl_b = Regex::new(&format!(r"\b[\w.<>]+\? {}\b", regex::escape(x))).unwrap();
            let decl_20k = Regex::new(&format!(r"[\w.<>]+\? {}\b", regex::escape(x))).unwrap();

            let v = if decl_b.is_match(before) || decl_20k.is_match(before_20k) {
                Some(x.to_string())
            } else {
                LINE_VAL.captures(line).map(|g| g[1].to_string())
            };

            let Some(v) = v else {
                let ln = count_newlines(&s[..full.start()]) + 1;
                report.push(format!("{rel}:{ln} ({x})"));
                continue;
            };
            let is_long = !m["l"].is_empty();
            let one = if is_long { "1L" } else { "1" };
            let zero = if is_long { "0L" } else { "0" };
            out.push_str(&s[last..full.start()]);
            out.push_str(&format!(
                "({v}.HasValue ? {one} : {zero}) /* REPAIRED (port/REPAIRS.md #086): Nullable.HasValue */"
            ));
            last = full.end();
            k += 1;
        }

        if k > 0 {
            out.push_str(&s[last..]);
            (Some(out), (k, report))
        } else {
            (None, (0usize, report))
        }
    });

    let mut total = 0usize;
    let mut report = Vec::new();
    for (_, (k, r)) in results {
        total += k;
        report.extend(r);
    }

    let extra = if report.is_empty() {
        String::new()
    } else {
        format!("; not resolved ({}): {}", report.len(), report.join(", "))
    };
    Ok((
        0,
        format!("086: Nullable.HasValue byte reads restored {total}{extra}\n"),
    ))
}
