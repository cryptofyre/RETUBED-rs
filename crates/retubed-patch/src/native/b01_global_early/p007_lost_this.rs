use crate::lib_helpers::{block_end, write_report};
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::Result;
use regex::Regex;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::LazyLock;

static NUL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?:\(\((?P<T>[\w.]+(?:<[^()]*?>)?)\)null\)|__Rewind\.Reference<(?P<T2>[\w.]+(?:<[^()]*?>)?)>\((?:\w+ \? 1 : 0|(?:\((?:uint|int|long|ulong|nint)\))?\w+)\))\.(?P<m>\w+)",
    )
    .unwrap()
});
static CLS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\b(?:class|struct)\s+(\w+)(?:<[^>\n]*>)?\s*(?::\s*([^{\n]+))?").unwrap()
});
static SIG: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?m)^(?P<ind>\t+)(?:\[[^\n]*\][ \t]*)*(?P<mods>(?:(?:public|private|protected|internal|static|override|virtual|abstract|sealed|unsafe|extern|async|new|readonly)\s+)+)[\w<>\[\],.? ]+?\s+\w+\s*(?:<[^>\n]*>)?\s*\([^\n]*\)\s*(?:where [^\n]*)?\n(?P<ind2>\t+)\{",
    )
    .unwrap()
});
static LOCALFN: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?m)^(\t+)internal (static )?([^\n]*\bCG_\w+_g__\w+\()").unwrap()
});
static COMMENTS_STRS: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"//[^\n]*|"(?:[^"\\\n]|\\.)*""#).unwrap());
static CG_THIS_FIELD: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"public ([\w.]+(?:<[^>\n]*>)?) CG__4__this;").unwrap());
static OTHER_FIELD: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?:public|private|internal) ([\w.]+)(?:<[^>\n]*>)? (\w+);").unwrap()
});

fn ancestors(bases: &HashMap<String, BTreeSet<String>>, c: &str) -> HashSet<String> {
    let mut seen = HashSet::new();
    let mut todo = vec![c.to_string()];
    while let Some(cur) = todo.pop() {
        if let Some(bs) = bases.get(&cur) {
            for b in bs {
                if seen.insert(b.clone()) {
                    todo.push(b.clone());
                }
            }
        }
    }
    seen
}

fn short_type(t: &str) -> &str {
    let no_gen = t.split('<').next().unwrap_or(t);
    no_gen.rsplit('.').next().unwrap_or(no_gen)
}

pub fn run(tree: &mut SourceTree, ctx: &NativeCtx<'_>) -> Result<(i32, String)> {
    // Pass 1: build class/struct base hierarchy across all .cs files
    let mut bases: HashMap<String, BTreeSet<String>> = HashMap::new();
    for (_, s) in tree.iter() {
        for m in CLS.captures_iter(s) {
            let name = m[1].to_string();
            let entry = bases.entry(name).or_default();
            if let Some(b_str) = m.get(2) {
                for x in b_str.as_str().split(',') {
                    let xt = x.trim();
                    if !xt.is_empty() {
                        entry.insert(short_type(xt).to_string());
                    }
                }
            }
        }
    }

    // Pass 2: transform files in parallel
    let results = tree.par_transform_cs(|rel, orig| {
        let mut access = 0usize;
        let mut s = if orig.contains("CG_") {
            LOCALFN
                .replace_all(orig, |caps: &regex::Captures| {
                    access += 1;
                    let ind = caps.get(1).map_or("", |m| m.as_str());
                    let st = caps.get(2).map_or("", |m| m.as_str());
                    let rest = caps.get(3).map_or("", |m| m.as_str());
                    format!("{ind}private {st}{rest}")
                })
                .into_owned()
        } else {
            orig.to_string()
        };

        let mut fixed = 0usize;
        let mut unresolved: Vec<String> = Vec::new();
        let mut inferred: Vec<String> = Vec::new();

        if s.contains("null).") || s.contains("__Rewind.Reference<") {
            let mut spans: Vec<(usize, usize, bool)> = Vec::new();
            for sm in SIG.captures_iter(&s) {
                if sm.name("ind").map_or("", |m| m.as_str())
                    != sm.name("ind2").map_or("", |m| m.as_str())
                {
                    continue;
                }
                let m0 = sm.get(0).unwrap();
                let mods = sm.name("mods").map_or("", |m| m.as_str());
                let is_static = mods.split_whitespace().any(|w| w == "static");
                if let Ok(end) = block_end(&s, m0.end() - 1) {
                    spans.push((m0.start(), end, is_static));
                }
            }

            let mut cspans: Vec<(usize, usize, usize, String)> = Vec::new();
            for c in CLS.captures_iter(&s) {
                let m0 = c.get(0).unwrap();
                if let Some(rel_b) = s[m0.end()..].find('{') {
                    let open = m0.end() + rel_b;
                    if let Ok(end) = block_end(&s, open) {
                        cspans.push((m0.start(), end, m0.end(), c[1].to_string()));
                    }
                }
            }

            let mut edits: Vec<(usize, usize, String)> = Vec::new();
            for m in NUL.captures_iter(&s) {
                let m0 = m.get(0).unwrap();
                let ms = m0.start();
                let me = m0.end();
                let line = s[..ms].bytes().filter(|&b| b == b'\n').count() + 1;
                let m_t = m
                    .name("T")
                    .or_else(|| m.name("T2"))
                    .map_or("", |x| x.as_str());
                let member = m.name("m").map_or("", |x| x.as_str());

                let meth = spans.iter().rfind(|sp| sp.0 <= ms && ms < sp.1);
                let encl = cspans.iter().rfind(|sp| sp.0 <= ms && ms < sp.1);
                let cname = encl.map(|e| e.3.as_str());
                let t_short = short_type(m_t);

                let mut why: Option<String> = None;
                let mut recv = "this";

                if let Some(&(a, z, is_static)) = meth {
                    if is_static {
                        why = Some("static method".to_string());
                    } else if let Some(encl_sp) = encl {
                        let cn = encl_sp.3.as_str();
                        if t_short == cn || ancestors(&bases, cn).contains(t_short) {
                            let body = &s[a..z];
                            let ev_pat = format!(
                                r"{}\s*[(<]|\bthis\.{}\b",
                                regex::escape(member),
                                regex::escape(member)
                            );
                            let evidence = Regex::new(&ev_pat).ok().is_some_and(|re| {
                                re.find_iter(body).any(|m| {
                                    if m.as_str().starts_with("this.") {
                                        return true;
                                    }
                                    !body[..m.start()].chars().next_back().is_some_and(|c| {
                                        c.is_alphanumeric()
                                            || matches!(c, '_' | '.' | ')' | ']')
                                    })
                                })
                            });
                            if !evidence {
                                let ca = encl_sp.0;
                                let cz = encl_sp.1;
                                let cf_pat = format!(
                                    r"(?m)^\t+(?:\[[^\]\n]*\]\s*)*(?:(?:public|private|protected|internal|static|readonly|new)\s+)+{}(?:<[^>\n]*>)?(?:\[\])?\s+\w+\s*[;=]",
                                    regex::escape(t_short)
                                );
                                let cls_fields = Regex::new(&cf_pat)
                                    .ok()
                                    .is_some_and(|re| re.is_match(&s[ca..cz]));
                                let rest = NUL.replace_all(body, "");
                                let rest = COMMENTS_STRS.replace_all(&rest, "");
                                let t_word = Regex::new(&format!(r"\b{}\b", regex::escape(t_short)))
                                    .ok()
                                    .is_some_and(|re| re.is_match(&rest));
                                if t_word || cls_fields {
                                    why = Some(format!("no unqualified use of {member} in the method"));
                                } else {
                                    inferred.push(format!(
                                        "{rel}:{line}  {} -> this.{member} (sole candidate)",
                                        m0.as_str()
                                    ));
                                }
                            }
                        } else if cn.starts_with("CG_") {
                            let decl_end = encl_sp.2;
                            let cls_end = encl_sp.1;
                            let ftype = CG_THIS_FIELD
                                .captures(&s[decl_end..cls_end])
                                .map(|fm| short_type(&fm[1]).to_string());
                            let body = &s[a..z];
                            if let Some(ft) = ftype {
                                if ft != t_short && !ancestors(&bases, &ft).contains(t_short) {
                                    why = Some(format!(
                                        "{t_short} is not CG__4__this type {ft} or a base"
                                    ));
                                } else {
                                    let cg_ev = Regex::new(&format!(
                                        r"\bCG__4__this\.{}\b",
                                        regex::escape(member)
                                    ))
                                    .ok()
                                    .is_some_and(|re| re.is_match(body));
                                    if cg_ev {
                                        recv = "CG__4__this";
                                    } else {
                                        let has_other_fields = OTHER_FIELD
                                            .captures_iter(&s[decl_end..cls_end])
                                            .any(|g| {
                                                let fname = &g[2];
                                                if fname == "CG__4__this" {
                                                    return false;
                                                }
                                                let gshort = short_type(&g[1]);
                                                gshort == t_short
                                                    || ancestors(&bases, gshort).contains(t_short)
                                            });
                                        let t_loc_pat = format!(
                                            r"{}\s+\w+\s*[=;]",
                                            regex::escape(m_t)
                                        );
                                        let t_locals =
                                            Regex::new(&t_loc_pat).ok().is_some_and(|re| {
                                                re.find_iter(body).any(|m| {
                                                    !body[..m.start()].chars().next_back().is_some_and(
                                                        |c| {
                                                            c.is_alphanumeric()
                                                                || matches!(c, '_' | '.')
                                                        },
                                                    )
                                                })
                                            });
                                        if has_other_fields || t_locals {
                                            why = Some(format!(
                                                "ambiguous receiver for {member} (other {t_short} slots/locals)"
                                            ));
                                        } else {
                                            recv = "CG__4__this";
                                            inferred.push(format!(
                                                "{rel}:{line}  {} -> CG__4__this.{member}",
                                                m0.as_str()
                                            ));
                                        }
                                    }
                                }
                            } else {
                                why = Some(format!("{t_short}: {cn} has no CG__4__this"));
                            }
                        } else {
                            why = Some(format!("{t_short} is not {cn} or a base"));
                        }
                    } else {
                        why = Some(format!("{t_short} is not {} or a base", cname.unwrap_or("None")));
                    }
                } else {
                    why = Some("no enclosing method found".to_string());
                }

                if let Some(w) = why {
                    unresolved.push(format!("{rel}:{line}  {}  -- {w}", m0.as_str()));
                } else {
                    edits.push((ms, me, format!("{recv}.{member}")));
                }
            }

            edits.sort_by(|a, b| b.0.cmp(&a.0));
            for (a, z, rep) in &edits {
                s.replace_range(*a..*z, rep);
            }
            fixed = edits.len();
        }

        let changed = (s != orig).then_some(s);
        (changed, (fixed, access, unresolved, inferred))
    });

    let mut total_fixed = 0usize;
    let mut total_access = 0usize;
    let mut all_unresolved = Vec::new();
    let mut all_inferred = Vec::new();
    for (_, (f, a, u, inf)) in results {
        total_fixed += f;
        total_access += a;
        all_unresolved.extend(u);
        all_inferred.extend(inf);
    }

    let mut unres_txt = all_unresolved.join("\n");
    unres_txt.push('\n');
    write_report(ctx, "007_unresolved.txt", &unres_txt)?;

    let mut inf_txt = all_inferred.join("\n");
    inf_txt.push('\n');
    write_report(ctx, "007_inferred.txt", &inf_txt)?;

    let log = format!(
        "007: lost-this rewritten {total_fixed} (of which inferred: {} -> 007_inferred.txt), left for review {} (-> 007_unresolved.txt); local-function methods made private {total_access}\n",
        all_inferred.len(),
        all_unresolved.len()
    );
    Ok((0, log))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn large_file_over_2mb_does_not_panic_or_truncate() {
        let mut src = String::with_capacity(2_300_000);
        src.push_str("public class Huge\n{\n");
        let chunk = "\t[Attr]\n\tinternal void DummyMethodName(int a, int b)\n\t{\n\t\tint x = a + b;\n\t}\n";
        while src.len() < 2_200_000 {
            src.push_str(chunk);
        }
        src.push_str("\tinternal static void CG_Foo_g__Local()\n\t{\n\t}\n");
        src.push_str("\tpublic void Tail()\n\t{\n\t\tTarget();\n\t\t((Huge)null).Target();\n\t}\n");
        src.push_str("}\n");
        assert!(src.len() > 2_200_000);

        let tmp = tempfile::tempdir().unwrap();
        let mut tree = SourceTree::load_from_disk(tmp.path()).unwrap();
        tree.set("Asm/Huge.cs", src);
        let ctx = NativeCtx {
            patches_dir: tmp.path(),
            game_version: "v200599",
            keep_going: false,
            report_dir: Some(tmp.path()),
            derived_dir: None,
            libil2cpp_path: None,
            rewrite_pcvr: false,
            gate: None,
        };
        let (rc, log) = run(&mut tree, &ctx).unwrap();
        assert_eq!(rc, 0, "{log}");
        let out = tree.get("Asm/Huge.cs").unwrap();
        assert!(out.contains("\tprivate static void CG_Foo_g__Local()"), "{log}");
        assert!(out.contains("\t\tthis.Target();"), "{log}");
        assert!(!out.contains("((Huge)null).Target();"), "{log}");
    }
}
