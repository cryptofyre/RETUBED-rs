use super::{count_newlines, regex_subn};
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::Result;
use fancy_regex::Regex as FancyRegex;
use regex::Regex;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;

const BASE: &str = "VersionedJsonSaveComponent";

static GGVM: LazyLock<FancyRegex> = LazyLock::new(|| {
    crate::lib_helpers::compile_fancy(
        r#"(?m)^(?<ind>\t+)long \w+ = __Rewind\.Opaque<long>\("__GetGenericVirtualMethod\(__load8\(\(m\d+ \+ 8L\)\), &ISaveDataScope\.GetOrCreateComponent\)"\);\n\k<ind>long \w+ = __Rewind\.Opaque<long>\("__load8\(\(t\d+ \+ 8L\)\)"\);\n\k<ind>(?<lhs>long (?<res>\w+) = __Rewind\.Opaque<long>|return __Rewind\.Opaque<(?<rett>[\w.<>]+)>)\("__call_indirect\(t\d+, t\d+, (?<a1>"(?:\\"|[^"])*?"|\\"[^"\\]*\\"|t\d+), (?<a2>\\"[^"\\]*\\"|t\d+), t\d+\)"\);\n"#,
    )
    .unwrap()
});
static SEARCH_IF: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"if \(__Rewind\.Opaque<long>\("__undefined\(\)"\) == 0L\)"#).unwrap());
static SLOW: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r#"(?m)^(?P<ind>\t+)long (?P<v>\w+) = __Rewind\.Opaque<long>\("__InterfaceInvokeDataSlow\([^"]*\)"\);$"#,
    )
    .unwrap()
});
static HDR: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?m)^(?P<ind>\t+)(?:(?:public|private|protected|internal|static|override|virtual|async|unsafe|new|sealed)\s+)+[\w<>\[\], .?]+\s+\w+(?:<[^>()]*>)?\([^)]*\)\s*$",
    )
    .unwrap()
});
static SUBCLASS: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"class (\w+) : VersionedJsonSaveComponent").unwrap());
static WORD_RE: LazyLock<FancyRegex> =
    LazyLock::new(|| crate::lib_helpers::compile_fancy(r"[A-Z]?[a-z]+|[A-Z]+(?![a-z])").unwrap());
static NS_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?m)^namespace ([\w.]+)").unwrap());
static SCOPE_LOC: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"ISaveDataScope (\w+) = ").unwrap());
static SCOPE_PARAM: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"ISaveDataScope (\w+)[,)]").unwrap());
static LOC_EXPR: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"string \w+ = ([\w.]+)\.Namespace;").unwrap());

fn words(x: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let mut pos = 0usize;
    while let Ok(Some(m)) = WORD_RE.find_from_pos(x, pos) {
        let low = m.as_str().to_lowercase();
        if !matches!(
            low.as_str(),
            "save"
                | "location"
                | "data"
                | "saved"
                | "the"
                | "get"
                | "set"
                | "manager"
                | "component"
                | "name"
        ) {
            out.insert(low.trim_end_matches('s').to_string());
        }
        pos = m.end();
    }
    out
}

fn stem_of_rel(rel: &str) -> &str {
    let base = rel.rsplit('/').next().unwrap_or(rel);
    match base.rsplit_once('.') {
        Some((stem, _)) if !stem.is_empty() => stem,
        _ => base,
    }
}

struct Site {
    m_start: usize,
    m_end: usize,
    ind: String,
    res: Option<String>,
    rett: Option<String>,
    ns: Option<String>,
    name: Option<String>,
    scope: Option<String>,
    loc: Option<String>,
    ty: Option<String>,
    before: (usize, usize),
    after: (usize, usize),
}

pub fn run(tree: &mut SourceTree, _ctx: &NativeCtx<'_>) -> Result<(i32, String)> {
    // Pass 1: collect all VersionedJsonSaveComponent subclasses across the tree.
    let mut all_types: BTreeMap<String, String> = BTreeMap::new();
    for (rel, text) in tree.iter() {
        for m in SUBCLASS.captures_iter(text) {
            all_types
                .entry(m[1].to_string())
                .or_insert_with(|| rel.to_string());
        }
    }

    // Pass 2: rewrite ISaveDataScope.GetOrCreateComponent call sites.
    let paths = tree.cs_paths();
    let mut n = 0usize;
    let mut report = Vec::new();

    for rel in paths {
        let s = tree.get(&rel).unwrap().to_string();
        if !s.contains("&ISaveDataScope.GetOrCreateComponent") {
            continue;
        }
        let mut sites: Vec<Site> = Vec::new();
        let mut pos = 0usize;
        while let Ok(Some(m)) = GGVM.captures_from_pos(&s, pos) {
            let full = m.get(0).unwrap();
            let hdr = HDR.captures_iter(&s[..full.start()]).last();
            let Some(h) = hdr else {
                report.push(format!("{rel}: no method header"));
                pos = full.end();
                continue;
            };
            let h_full = h.get(0).unwrap();
            let hdr_start = h_full.start();
            let mstart = h_full.end();
            let close_pat = format!("\n{}}}\n", &h["ind"]);
            let mend = s[full.end()..]
                .find(&close_pat)
                .map(|off| full.end() + off)
                .unwrap_or_else(|| s.char_indices().next_back().map_or(0, |(i, _)| i));
            let before = &s[hdr_start..full.start()];
            let after = &s[full.end()..mend];

            let arg = |a: &str, prop: &str| -> Option<String> {
                if a.starts_with(r#"\""#) {
                    Some(a.replace(r#"\""#, "\""))
                } else {
                    let re = Regex::new(&format!(r"string (\w+) = ([\w.]+)\.{prop};")).unwrap();
                    re.captures_iter(before).last().map(|c| c[1].to_string())
                }
            };

            let ns = arg(m.name("a1").unwrap().as_str(), "Namespace");
            let name = arg(m.name("a2").unwrap().as_str(), "Name");
            let hdr_slice_end = (mstart + 2).min(s.len());
            let scope = SCOPE_LOC
                .captures_iter(before)
                .last()
                .map(|c| c[1].to_string())
                .or_else(|| {
                    SCOPE_PARAM
                        .captures_iter(&s[hdr_start..hdr_slice_end])
                        .last()
                        .map(|c| c[1].to_string())
                });
            let loc = LOC_EXPR
                .captures_iter(before)
                .last()
                .map(|c| c[1].to_string());
            let res = m.name("res").map(|g| g.as_str().to_string());
            let rett = m.name("rett").map(|g| g.as_str().to_string());
            let mut ty = rett.clone();
            if ty.is_none() {
                if let Some(ref rv) = res {
                    let u_re = Regex::new(&format!(
                        r"__Rewind\.Reference<(?P<t>[\w.<>]+)>\({}\)",
                        regex::escape(rv)
                    ))
                    .unwrap();
                    ty = u_re.captures(after).map(|c| c["t"].to_string());
                }
            }

            sites.push(Site {
                m_start: full.start(),
                m_end: full.end(),
                ind: m.name("ind").unwrap().as_str().to_string(),
                res,
                rett,
                ns,
                name,
                scope,
                loc,
                ty,
                before: (hdr_start, full.start()),
                after: (full.end(), mend),
            });
            pos = full.end();
        }

        // base-typed sites: borrow T from a site with the same location expression
        let snapshot_types: Vec<(Option<String>, Option<String>)> =
            sites.iter().map(|st| (st.loc.clone(), st.ty.clone())).collect();
        for (idx, st) in sites.iter_mut().enumerate() {
            if st.ty.is_none() || st.ty.as_deref() == Some(BASE) {
                for (j, (oloc, oty)) in snapshot_types.iter().enumerate() {
                    if j != idx && *oloc == st.loc {
                        if let Some(t) = oty.as_deref() {
                            if t != BASE {
                                st.ty = Some(t.to_string());
                                break;
                            }
                        }
                    }
                }
            }
        }

        // still base-typed: file's only save-component class, else best word overlap
        let file_types: Vec<String> = SUBCLASS.captures_iter(&s).map(|c| c[1].to_string()).collect();
        let stem_words = words(stem_of_rel(&rel));
        for st in &mut sites {
            if st.ty.is_none() || st.ty.as_deref() == Some(BASE) {
                if file_types.len() == 1 {
                    st.ty = Some(file_types[0].clone());
                } else {
                    let cands: Vec<String> = if !file_types.is_empty() {
                        file_types.clone()
                    } else {
                        all_types.keys().cloned().collect()
                    };
                    let mut key = stem_words.clone();
                    if let Some(ref l) = st.loc {
                        key.extend(words(l));
                    }
                    let mut scored: Vec<(usize, String)> = cands
                        .into_iter()
                        .map(|t| {
                            let ov = key.intersection(&words(&t)).count();
                            (ov, t)
                        })
                        .collect();
                    scored.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| b.1.cmp(&a.1)));
                    if let Some((best_score, best_t)) = scored.first() {
                        if *best_score > 0
                            && (scored.len() == 1 || *best_score > scored[1].0)
                        {
                            st.ty = Some(best_t.clone());
                        }
                    }
                }
            }
        }

        sites.sort_by(|a, b| b.m_start.cmp(&a.m_start));
        let mut out = s.clone();
        for st in sites {
            let line = count_newlines(&s[..st.m_start]) + 1;
            let (Some(ns), Some(name), Some(scope), Some(mut tname)) =
                (st.ns, st.name, st.scope, st.ty)
            else {
                report.push(format!("{rel}:{line} missing site field"));
                continue;
            };
            if tname == BASE {
                report.push(format!("{rel}:{line} unresolved base type {tname}"));
                continue;
            }
            if st.rett.is_none() {
                if let Some(ref rv) = st.res {
                    let rv_e = regex::escape(rv);
                    let strip_re = Regex::new(&format!(
                        r"__Rewind\.Reference<[\w.<>]+>\({rv_e}\)"
                    ))
                    .unwrap();
                    let stripped = strip_re.replace_all(&s[st.m_end..st.after.1], "");
                    let num_use =
                        crate::lib_helpers::compile_fancy(&format!(r"(?<![\w.<(]){rv_e}(?![\w)])")).unwrap();
                    if num_use.is_match(&stripped).unwrap_or(false) {
                        report.push(format!("{rel}:{line} result {rv} used as a number (hand repair)"));
                        continue;
                    }
                }
            }

            if let Some(tfile) = all_types.get(&tname) {
                if !tfile.eq_ignore_ascii_case(&rel) {
                    if let Some(tf_text) = tree.get(tfile) {
                        if let Some(nsm) = NS_RE.captures(tf_text) {
                            tname = format!("{}.{}", &nsm[1], tname);
                        }
                    }
                }
            }

            let call = format!("{scope}.GetOrCreateComponent<{tname}>({ns}, {name})");
            let ind = &st.ind;
            let (b0, b1) = st.before;
            let (_, a1) = st.after;
            let a1_c = a1.min(out.len());
            let m_end_c = st.m_end.min(a1_c);
            let mut before_txt = out[b0..b1].to_string();
            if let Some(last_if) = SEARCH_IF.find_iter(&before_txt).last() {
                before_txt.replace_range(
                    last_if.start()..last_if.end(),
                    "if (true) /* REPAIRED (port/REPAIRS.md #087): interface-dispatch search */",
                );
            }
            let (new_stmt, tail_fixed) = if st.rett.is_some() {
                (
                    format!("{ind}return {call}; // REPAIRED (port/REPAIRS.md #087)\n"),
                    out[m_end_c..a1_c].to_string(),
                )
            } else {
                let rv = st.res.as_deref().unwrap();
                let ref_re = Regex::new(&format!(
                    r"__Rewind\.Reference<([\w.<>]+)>\({}\)",
                    regex::escape(rv)
                ))
                .unwrap();
                let (tf, _) =
                    regex_subn(&ref_re, &out[m_end_c..a1_c], |k| format!("(({}){rv}_obj)", &k[1]));
                (
                    format!("{ind}{tname} {rv}_obj = {call}; // REPAIRED (port/REPAIRS.md #087)\n"),
                    tf,
                )
            };

            let mut next = String::with_capacity(out.len());
            next.push_str(&out[..b0]);
            next.push_str(&before_txt);
            next.push_str(&new_stmt);
            next.push_str(&tail_fixed);
            next.push_str(&out[a1_c..]);
            out = next;
            n += 1;
        }

        let (out2, _) = regex_subn(&SLOW, &out, |k| {
            format!(
                "{}long {} = 0L; // REPAIRED (port/REPAIRS.md #087): interface-dispatch slow path",
                &k["ind"], &k["v"]
            )
        });
        if out2 != s {
            tree.set(rel, out2);
        }
    }

    let extra = if report.is_empty() {
        String::new()
    } else {
        format!("; not resolved ({}): {}", report.len(), report.join("; "))
    };
    Ok((
        0,
        format!("087: ISaveDataScope.GetOrCreateComponent calls restored {n}{extra}\n"),
    ))
}
