use crate::lib_helpers::{block_end, remove_type};
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::Result;
use regex::Regex;
use std::sync::LazyLock;

static DIRECT_CLS: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"class (\w+?)_([0-9A-F]{8})_BurstDirectCall\b").unwrap());
static STATIC_WORD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\bstatic\b").unwrap());
static MONO_PINVOKE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?m)^[ \t]*\[MonoPInvokeCallback\([^\n]*\)\]\n").unwrap());

fn span_with_attrs(s: &str, start: usize) -> usize {
    let mut ls = s[..start].rfind('\n').map_or(0, |i| i + 1);
    while ls > 0 {
        let pe = ls - 1;
        let ps = s[..pe].rfind('\n').map_or(0, |i| i + 1);
        if s[ps..pe].trim().starts_with('[') {
            ls = ps;
        } else {
            break;
        }
    }
    ls
}

fn cut_member(s: &str, start: usize) -> Result<String> {
    let a = span_with_attrs(s, start);
    let brace = s[start..].find('{').map(|d| start + d);
    let semi = s[start..].find(';').map(|d| start + d);
    let mut z = match (semi, brace) {
        (Some(se), None) => se + 1,
        (Some(se), Some(br)) if se < br => se + 1,
        (_, Some(br)) => block_end(s, br)?,
        (None, None) => s.len(),
    };
    while z < s.len() && matches!(s.as_bytes()[z], b' ' | b'\t') {
        z += 1;
    }
    for _ in 0..2 {
        if s[z..].starts_with('\n') {
            z += 1;
        }
    }
    Ok(format!("{}{}", &s[..a], &s[z..]))
}

pub fn run(tree: &mut SourceTree, _ctx: &NativeCtx<'_>) -> Result<(i32, String)> {
    let to_remove: Vec<String> = tree
        .cs_paths()
        .into_iter()
        .filter(|rel| {
            let fname = rel.rsplit('/').next().unwrap_or(rel);
            (fname.starts_with("__JobReflectionRegistrationOutput__") && fname.ends_with(".cs"))
                || fname == "_BurstDirectCallInitializer.cs"
        })
        .collect();

    let removed_files = to_remove.len();
    for rel in to_remove {
        tree.remove(&rel);
    }

    let results = tree.par_transform_cs(|rel, orig| {
        if !orig.contains("_BurstDirectCall") {
            return (None, (0usize, Vec::new()));
        }
        let mut s = orig.to_string();
        let mut restored = 0usize;
        let mut problems: Vec<String> = Vec::new();

        let matches: Vec<(String, String)> = DIRECT_CLS
            .captures_iter(&s)
            .map(|c| (c[1].to_string(), c[2].to_string()))
            .collect();

        for (name, bid) in matches {
            let direct = format!("{name}_{bid}_BurstDirectCall");
            let deleg = format!("{name}_{bid}_PostfixBurstDelegate");
            let mm_re = Regex::new(&format!(
                r"(?m)^[ \t]*(?:\[[^\n]*\]\s*)*((?:\w+ )*?)[\w<>\[\],. ]+ {}_BurstManaged\(",
                regex::escape(&name)
            ))
            .unwrap();
            let sm_re = Regex::new(&format!(
                r"(?m)^[ \t]*((?:\w+ )*?)[\w<>\[\],. ]+ {}\([^\n]*\)\s*\n[ \t]*\{{\s*\n[ \t]*(?:return )?{}\.Invoke\(",
                regex::escape(&name),
                regex::escape(&direct)
            ))
            .unwrap();

            let mm = mm_re.captures(&s);
            let sm = sm_re.captures(&s);
            if mm.is_none() || sm.is_none() {
                problems.push(format!(
                    "{rel}: {name}: managed={} stub={}",
                    mm.is_some(),
                    sm.is_some()
                ));
                continue;
            }
            let mm = mm.unwrap();
            let sm = sm.unwrap();
            let mm_end = mm.get(0).unwrap().end();
            let Some(mbody_rel) = s[mm_end..].find('{') else {
                problems.push(format!("{rel}: {name}: missing managed body brace"));
                continue;
            };
            let mbody_open = mm_end + mbody_rel;
            let Ok(mbody_end) = block_end(&s, mbody_open) else {
                problems.push(format!("{rel}: {name}: unbalanced managed body"));
                continue;
            };
            let mbody = s[mbody_open..mbody_end].to_string();
            let managed_unsafe = mm[1].split_whitespace().any(|w| w == "unsafe");

            let sm0 = sm.get(0).unwrap();
            let search_from = sm0.end().saturating_sub(direct.len() + 20);
            let Some(sbody_rel) = s[search_from..].find('{') else {
                problems.push(format!("{rel}: {name}: missing stub body brace"));
                continue;
            };
            let sbody_open = search_from + sbody_rel;
            let Ok(sbody_end) = block_end(&s, sbody_open) else {
                problems.push(format!("{rel}: {name}: unbalanced stub body"));
                continue;
            };
            let sig_anchor = sm.get(1).map_or_else(|| sm0.start(), |g| g.start());
            let sig_line_start = s[..sig_anchor].rfind('\n').map_or(0, |i| i + 1);
            let mut header = s[sig_line_start..sbody_open].to_string();
            if managed_unsafe && !header.split_whitespace().any(|w| w == "unsafe") {
                header = STATIC_WORD.replace(&header, "unsafe static").into_owned();
            }
            s = format!("{}{header}{mbody}{}", &s[..sig_line_start], &s[sbody_end..]);
            let a = span_with_attrs(&s, sig_line_start);
            let attrs = MONO_PINVOKE
                .replace_all(&s[a..sig_line_start], "")
                .into_owned();
            s = format!("{}{attrs}{}", &s[..a], &s[sig_line_start..]);

            let mm2_re = Regex::new(&format!(r"[\w>\]] {}_BurstManaged\(", regex::escape(&name)))
                .unwrap();
            if let Some(mm2) = mm2_re.find(&s) {
                match cut_member(&s, mm2.start()) {
                    Ok(ns) => s = ns,
                    Err(e) => {
                        problems.push(format!("{rel}: {name}: cut managed failed: {e}"));
                        continue;
                    }
                }
            }
            match remove_type(&s, &format!("class {direct}")) {
                Ok(ns) => s = ns,
                Err(e) => {
                    problems.push(format!("{rel}: {name}: remove {direct} failed: {e}"));
                    continue;
                }
            }
            let dl_re =
                Regex::new(&format!(r"delegate [^\n]* {}\(", regex::escape(&deleg))).unwrap();
            if let Some(dl) = dl_re.find(&s) {
                match cut_member(&s, dl.start()) {
                    Ok(ns) => s = ns,
                    Err(e) => {
                        problems.push(format!("{rel}: {name}: cut delegate failed: {e}"));
                        continue;
                    }
                }
            }
            s = s.replace(&format!("{direct}.Invoke("), &format!("{name}("));
            restored += 1;
        }

        if s.contains("_BurstDirectCall") || s.contains("_PostfixBurstDelegate") {
            problems.push(format!("{rel}: generated Burst names remain"));
        }
        (Some(s), (restored, problems))
    });

    let mut total_restored = 0usize;
    let mut all_problems = Vec::new();
    for (_, (r, p)) in results {
        total_restored += r;
        all_problems.extend(p);
    }

    let mut log = format!(
        "008: Burst methods restored {total_restored}, JobReflectionRegistration files deleted {removed_files}, problems {}\n",
        all_problems.len()
    );
    for p in all_problems {
        log.push_str(&format!("    {p}\n"));
    }
    Ok((0, log))
}
