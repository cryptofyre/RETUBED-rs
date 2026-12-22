use super::{count_newlines, end_chars_after, regex_subn, start_chars_before};
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::Result;
use fancy_regex::Regex as FancyRegex;
use regex::Regex;
use std::sync::LazyLock;

const R: &str = " /* REPAIRED (port/REPAIRS.md #085): interface call */";

static SITE: LazyLock<FancyRegex> = LazyLock::new(|| {
    crate::lib_helpers::compile_fancy(
        r#"(?m)^(?<ind>\t+)long \w+ = __Rewind\.Opaque<long>\("__load8\(__undefined\(\)\)"\);\n\k<ind>long (?<res>\w+) = __Rewind\.Opaque<long>\("__call_indirect\(t\d+, t\d+, (?<args>[^"]*)\)"\);\n"#,
    )
    .unwrap()
});
static DECL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?P<type>I(?:Enumerator|Enumerable|List)<[\w.<>]+>|IStorage) (?P<var>\w+) = [^;\n]+;")
        .unwrap()
});
static CUR_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(\w+)\.Current").unwrap());
static IDX_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^conv\.u8\((?P<i>[^)]*)\)").unwrap());

pub fn run(tree: &mut SourceTree, _ctx: &NativeCtx<'_>) -> Result<(i32, String)> {
    let results = tree.par_transform_cs(|rel, orig| {
        if !orig.contains("__call_indirect(t") || !orig.contains("__load8(__undefined())") {
            return (None, (0usize, Vec::new()));
        }
        let mut s = orig.to_string();
        let mut changed = false;
        let mut n = 0usize;
        let mut report = Vec::new();

        loop {
            let mut found: Option<(usize, usize, String, String, String)> = None;
            let mut pos = 0usize;
            while let Ok(Some(cand)) = SITE.captures_from_pos(&s, pos) {
                let full = cand.get(0).unwrap();
                let args = cand.name("args").unwrap().as_str();
                if args.contains("__undefined() + 8L") {
                    found = Some((
                        full.start(),
                        full.end(),
                        cand.name("ind").unwrap().as_str().to_string(),
                        cand.name("res").unwrap().as_str().to_string(),
                        args.to_string(),
                    ));
                    break;
                }
                pos = full.end();
            }
            let Some((m_start, m_end, ind, res, args)) = found else {
                break;
            };

            let b_start = start_chars_before(&s, m_start, 1500);
            let a_end = end_chars_after(&s, m_end, 1500);
            let before = &s[b_start..m_start];
            let after = &s[m_end..a_end];

            let mut recv: Option<(String, String)> = DECL
                .captures_iter(before)
                .last()
                .map(|c| (c["type"].to_string(), c["var"].to_string()));
            let line = count_newlines(&s[..m_start]) + 1;

            let a300 = &after[..end_chars_after(after, 0, 300)];
            let a1200 = &after[..end_chars_after(after, 0, 1200)];
            let a200 = &after[..end_chars_after(after, 0, 200)];
            let a600 = &after[..end_chars_after(after, 0, 600)];

            let re_bool = Regex::new(&format!(
                r"\(\(int\){} & 1\) (!=|==) 0",
                regex::escape(&res)
            ))
            .unwrap();
            let re_ref = Regex::new(&format!(
                r"__Rewind\.Reference<(?P<t>[\w.<>]+)>\({}\)",
                regex::escape(&res)
            ))
            .unwrap();
            let re_cmp = Regex::new(&format!(r"< \(int\){}\b", regex::escape(&res))).unwrap();

            let use_bool = re_bool.captures(a300);
            let use_ref = re_ref.captures(a1200);
            let use_cmp = re_cmp.is_match(a200);

            if recv.is_none()
                || (recv
                    .as_ref()
                    .is_some_and(|(t, _)| t.starts_with("IEnumerable"))
                    && use_bool.is_some())
            {
                if let Some(cur) = CUR_RE.captures(a600) {
                    if use_bool.is_some() {
                        recv = Some(("IEnumerator<>".to_string(), cur[1].to_string()));
                    }
                }
            }

            let Some((rtype, rvar)) = recv else {
                report.push(format!("{rel}:{line} no receiver"));
                let tail = s[m_start..].replacen("__call_indirect(t", "__call_indirect_unresolved(t", 1);
                s.replace_range(m_start.., &tail);
                changed = true;
                continue;
            };

            let mut repl_opt: Option<(String, String)> = None;

            if rtype.starts_with("IEnumerator") && use_bool.is_some() {
                let bm = use_bool.unwrap();
                let b_full = bm.get(0).unwrap().as_str();
                let b_rep = if &bm[1] == "!=" {
                    format!("{res}_ok")
                } else {
                    format!("!{res}_ok")
                };
                repl_opt = Some((
                    format!("{ind}bool {res}_ok = {rvar}.MoveNext();{R}\n"),
                    after.replacen(b_full, &b_rep, 1),
                ));
            } else if rtype.starts_with("IEnumerator") && use_ref.is_some() {
                let (after_new, _) = regex_subn(&re_ref, after, |k| format!("(({}){res}_obj)", &k["t"]));
                repl_opt = Some((
                    format!("{ind}object {res}_obj = {rvar}.Current;{R}\n"),
                    after_new,
                ));
            } else if rtype.starts_with("IEnumerable")
                && use_ref
                    .as_ref()
                    .is_some_and(|c| c["t"].starts_with("IEnumerator"))
            {
                let (after_new, _) = regex_subn(&re_ref, after, |k| format!("(({}){res}_obj)", &k["t"]));
                repl_opt = Some((
                    format!("{ind}object {res}_obj = {rvar}.GetEnumerator();{R}\n"),
                    after_new,
                ));
            } else if rtype.starts_with("IList") && use_cmp {
                repl_opt = Some((
                    format!("{ind}long {res} = {rvar}.Count;{R}\n"),
                    after.to_string(),
                ));
            } else if rtype.starts_with("IList") && use_ref.is_some() {
                if let Some(idx) = IDX_RE.captures(&args) {
                    let i_expr = idx["i"].replace("this.<i>5__2", "CG_i_5__2");
                    let (after_new, _) =
                        regex_subn(&re_ref, after, |k| format!("(({}){res}_obj)", &k["t"]));
                    repl_opt = Some((
                        format!("{ind}object {res}_obj = {rvar}[{i_expr}];{R}\n"),
                        after_new,
                    ));
                }
            } else if rtype == "IStorage" {
                if let Ok(Some(m2)) = SITE.captures_from_pos(after, 0) {
                    let m2_full = m2.get(0).unwrap();
                    if m2_full.start() == 0 {
                        let m2_res = m2.name("res").unwrap().as_str();
                        let ref2_re = Regex::new(&format!(
                            r"__Rewind\.Reference<(?P<t>[\w.<>]+)>\({}\)",
                            regex::escape(m2_res)
                        ))
                        .unwrap();
                        let slice_end = end_chars_after(after, m2_full.end(), 300);
                        if ref2_re.is_match(&after[m2_full.end()..slice_end]) {
                            let (after_new, _) = regex_subn(
                                &ref2_re,
                                &after[m2_full.end()..],
                                |k| format!("(({}){m2_res}_obj)", &k["t"]),
                            );
                            repl_opt = Some((
                                format!("{ind}object {m2_res}_obj = {rvar}.GetStored().GetEnumerator();{R}\n"),
                                after_new,
                            ));
                        }
                    }
                }
            }

            let Some((repl, after_new)) = repl_opt else {
                report.push(format!("{rel}:{line} receiver {rtype} {rvar}: use not recognized"));
                let tail = s[m_start..].replacen("__call_indirect(t", "__call_indirect_unresolved(t", 1);
                s.replace_range(m_start.., &tail);
                changed = true;
                continue;
            };

            let mut next = String::with_capacity(s.len());
            next.push_str(&s[..m_start]);
            next.push_str(&repl);
            next.push_str(&after_new);
            next.push_str(&s[a_end..]);
            s = next;
            n += 1;
            changed = true;
        }

        if changed {
            s = s.replace("__call_indirect_unresolved(t", "__call_indirect(t");
            (Some(s), (n, report))
        } else {
            (None, (n, report))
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
        format!("; not resolved ({}): {}", report.len(), report.join("; "))
    };
    Ok((0, format!("085: interface calls restored {total}{extra}\n")))
}
