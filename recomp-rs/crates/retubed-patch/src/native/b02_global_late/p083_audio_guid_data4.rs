use super::{count_newlines, start_chars_before};
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::Result;
use regex::Regex;
use std::sync::LazyLock;

static D4: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?m)^(?P<ind>\t+)(?P<x>[\w.]+)\.Guid\.Data4 = \(int\)\(\(uint\)\w+ >> 32\);$")
        .unwrap()
});

pub fn run(tree: &mut SourceTree, _ctx: &NativeCtx<'_>) -> Result<(i32, String)> {
    let results = tree.par_transform_cs(|rel, s| {
        if !s.contains(">> 32);") || !s.contains("Guid.Data4") {
            return (None, (0usize, 0usize, Vec::new()));
        }
        let mut out = String::new();
        let mut last = 0usize;
        let mut k = 0usize;
        let mut missed = Vec::new();

        for m in D4.captures_iter(s) {
            let full = m.get(0).unwrap();
            let x = &m["x"];
            let ind = &m["ind"];
            let b_start = start_chars_before(s, full.start(), 600);
            let before = &s[b_start..full.start()];

            let d1_re = Regex::new(&format!(
                r"{}\.Guid\.Data1 = (?P<src>[^;\n]+)\.Guid\.Data1;",
                regex::escape(x)
            ))
            .unwrap();
            let mut src_opt = d1_re
                .captures_iter(before)
                .last()
                .map(|c| c["src"].to_string());

            if src_opt.is_none() {
                let v_re = Regex::new(&format!(
                    r"{}\.Guid\.Data1 = (?P<v>\w+);",
                    regex::escape(x)
                ))
                .unwrap();
                if let Some(vm) = v_re.captures_iter(before).last() {
                    let w_start = start_chars_before(s, full.start(), 4000);
                    let wide = &s[w_start..full.start()];
                    let d1_wide = Regex::new(&format!(
                        r"\b{} = (?P<src>[^;\n]+)\.Guid\.Data1;",
                        regex::escape(&vm["v"])
                    ))
                    .unwrap();
                    src_opt = d1_wide
                        .captures_iter(wide)
                        .last()
                        .map(|c| c["src"].to_string());
                }
            }

            let Some(src) = src_opt else {
                let line = count_newlines(&s[..full.start()]) + 1;
                missed.push(format!("{rel}:{line}"));
                continue;
            };
            out.push_str(&s[last..full.start()]);
            out.push_str(&format!(
                "{ind}{x}.Guid.Data4 = {src}.Guid.Data4; // REPAIRED (port/REPAIRS.md #083): was Data3 (a 32-bit shift by 32)"
            ));
            last = full.end();
            k += 1;
        }

        if k > 0 {
            out.push_str(&s[last..]);
            (Some(out), (k, 1usize, missed))
        } else {
            (None, (0usize, 0usize, missed))
        }
    });

    let mut n = 0usize;
    let mut files = 0usize;
    let mut missed = Vec::new();
    for (_, (k, f, ms)) in results {
        n += k;
        files += f;
        missed.extend(ms);
    }

    let extra = if missed.is_empty() {
        String::new()
    } else {
        format!(
            "; no Data1 source for {}: {}",
            missed.len(),
            missed.join(", ")
        )
    };
    Ok((
        0,
        format!("083: FMOD GUID Data4 restored {n} in {files} files{extra}\n"),
    ))
}
