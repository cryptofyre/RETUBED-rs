use super::{fancy_subn, fancy_subn_count, regex_subn};
use crate::lib_helpers::{block_end, compile_fancy};
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::Result;
use fancy_regex::Regex as FancyRegex;
use regex::Regex;
use std::sync::LazyLock;

static UNINIT: LazyLock<FancyRegex> = LazyLock::new(|| {
    compile_fancy(
        r"(?m)^(?<i>[ \t]*)(?<T>[\w.<>]+) (?<v>\w+) = \(\k<T>\)FormatterServices\.GetUninitializedObject\(typeof\(\k<T>\)\);\n(?<inits>(?:[ \t]*\k<v>\.\w+ = [^;\n]+;\n)*)[ \t]*(?:\(\([\w.<>]+\)\k<v>\)|\k<v>)\.\.ctor\((?<args>[^;\n]*)\);\n",
    )
    .unwrap()
});
static OBJNEW: LazyLock<FancyRegex> = LazyLock::new(|| {
    compile_fancy(
        r#"(?m)^(?<i>[ \t]*)(?<decl>long )?(?<V>\w+) = __Rewind\.Opaque<long>\("__ObjectNew\([^"\n]*\)"\);\n[ \t]*__Rewind\.Reference<(?<T>[\w.<>, ]+)>\(\k<V>\)\.\.ctor\((?<args>[^;\n]*)\);\n"#,
    )
    .unwrap()
});
static SIG: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?m)^(?<ind>\t+)(?:\[[^\n]*\][ \t]*)*(?:(?:public|private|protected|internal|static|override|virtual|abstract|sealed|unsafe|extern|async|new|readonly)\s+)*(?<rest>[\w<>\[\],.? ]+?\s+\w+\s*(?:<[^<>\n]+>)?\s*\([^\n]*\)\s*(?::\s*(?:base|this)\([^\n]*\))?\s*(?:where [^\n]*)?)\n(?<ind2>\t+)\{",
    )
    .unwrap()
});

fn is_control_kw(rest: &str) -> bool {
    let first = rest.split(|c: char| !c.is_alphanumeric() && c != '_').next().unwrap_or("");
    matches!(
        first,
        "while" | "if" | "for" | "foreach" | "switch" | "using" | "lock" | "catch" | "fixed"
            | "return" | "else" | "do" | "try" | "unsafe" | "new"
    )
}
static COPY_LINE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?m)^(?P<i>[ \t]*)(?P<A>\w+) = (?P<B>\w+);\n").unwrap());

fn upsert_ordered(list: &mut Vec<(String, String)>, k: String, v: String) {
    if let Some((_, val)) = list.iter_mut().find(|(ek, _)| ek == &k) {
        *val = v;
    } else {
        list.push((k, v));
    }
}

pub fn run(tree: &mut SourceTree, _ctx: &NativeCtx<'_>) -> Result<(i32, String)> {
    let results = tree.par_transform_cs(|_rel, s| {
        if !s.contains("..ctor(") {
            return (None, (0usize, 0usize, 0usize, 0usize));
        }
        let mut n_uninit = 0usize;
        let mut n_objnew = 0usize;
        let mut n_chained = 0usize;
        let mut n_refs = 0usize;

        let (mut out, _) = fancy_subn(&UNINIT, s, |m| {
            n_uninit += 1;
            let ind = m.name("i").unwrap().as_str();
            let t = m.name("T").unwrap().as_str();
            let v = m.name("v").unwrap().as_str();
            let args = m.name("args").unwrap().as_str();
            format!("{ind}{t} {v} = new {t}({args}); // REPAIRED (port/REPAIRS.md #052)\n")
        });

        if out.contains("__ObjectNew") {
            let sigs: Vec<(usize, usize)> = SIG
                .captures_iter(&out)
                .filter(|c| &c["ind"] == &c["ind2"] && !is_control_kw(&c["rest"]))
                .map(|c| {
                    let m = c.get(0).unwrap();
                    (m.start(), m.end())
                })
                .collect();
            for (_, sig_end) in sigs.into_iter().rev() {
                let o = sig_end - 1;
                let Ok(z) = block_end(&out, o) else {
                    continue;
                };
                let b0 = out[o..z].to_string();
                let mut objs: Vec<(String, String)> = Vec::new();

                let (mut body, _) = fancy_subn(&OBJNEW, &b0, |mm| {
                    let t = mm.name("T").unwrap().as_str();
                    if t == "object"
                        || t.starts_with("Predicate<")
                        || t.starts_with("Action<")
                        || t.starts_with("Func<")
                    {
                        return mm.get(0).unwrap().as_str().to_string();
                    }
                    let v = mm.name("V").unwrap().as_str();
                    let ind = mm.name("i").unwrap().as_str();
                    let decl_opt = mm.name("decl").map(|d| d.as_str()).unwrap_or("");
                    let args = mm.name("args").unwrap().as_str();
                    upsert_ordered(&mut objs, v.to_string(), t.to_string());
                    n_objnew += 1;
                    let decl = if !decl_opt.is_empty() {
                        format!("{t} {v}__obj = ")
                    } else {
                        format!("{v}__obj = ")
                    };
                    format!(
                        "{ind}{decl_opt}{v} = 1L; // REPAIRED (port/REPAIRS.md #052): object handle\n{ind}{decl}new {t}({args});\n"
                    )
                });

                if objs.is_empty() {
                    continue;
                }

                // handle copies follow the object
                let mut changed = true;
                while changed {
                    changed = false;
                    let copies: Vec<(String, String, String, String)> = COPY_LINE
                        .captures_iter(&body)
                        .map(|mm| {
                            (
                                mm.get(0).unwrap().as_str().to_string(),
                                mm["i"].to_string(),
                                mm["A"].to_string(),
                                mm["B"].to_string(),
                            )
                        })
                        .collect();
                    for (full, ind, a, b) in copies {
                        let b_ty = objs.iter().find(|(k, _)| k == &b).map(|(_, t)| t.clone());
                        let a_known = objs.iter().any(|(k, _)| k == &a);
                        if let Some(bt) = b_ty {
                            if !a_known && !body.contains(&format!("{a}__obj")) {
                                upsert_ordered(&mut objs, a.clone(), bt);
                                let rep = format!("{full}{ind}{a}__obj = {b}__obj;\n");
                                body = body.replacen(&full, &rep, 1);
                                n_chained += 1;
                                changed = true;
                                break;
                            }
                        }
                    }
                }

                for (v, t) in &objs {
                    let zero_re = Regex::new(&format!(
                        r"(?m)^(?P<i>[ \t]*){} = 0L;\n",
                        regex::escape(v)
                    ))
                    .unwrap();
                    let (b1, _) = regex_subn(&zero_re, &body, |mm| {
                        format!("{}{}{v}__obj = null;\n", &mm[0], &mm["i"])
                    });
                    body = b1;

                    let ref_re = Regex::new(&format!(
                        r"__Rewind\.Reference<(?P<X>[\w.<>, ]+)>\({}\)",
                        regex::escape(v)
                    ))
                    .unwrap();
                    let (b2, k_refs) = regex_subn(&ref_re, &body, |mm| {
                        let x = &mm["X"];
                        if x == t {
                            format!("{v}__obj")
                        } else {
                            format!("(({x})(object){v}__obj)")
                        }
                    });
                    body = b2;
                    n_refs += k_refs;

                    let obj_decl_re = Regex::new(&format!(
                        r"\b{} {}__obj\b",
                        regex::escape(t),
                        regex::escape(v)
                    ))
                    .unwrap();
                    if !obj_decl_re.is_match(&body) {
                        let bare_decl_re = compile_fancy(&format!(
                            r"(?m)^(?<i>[ \t]*)long {};\n",
                            regex::escape(v)
                        ))
                        .unwrap();
                        let (b3, k) = fancy_subn_count(&bare_decl_re, &body, 1, |mm| {
                            format!(
                                "{}{}{}__obj = null;\n",
                                mm.get(0).unwrap().as_str(),
                                mm.name("i").unwrap().as_str(),
                                format!("{t} {v}")
                            )
                        });
                        body = b3;
                        if k == 0 {
                            let init_decl_re = compile_fancy(&format!(
                                r"(?m)^(?<i>[ \t]*)long {} = [^;\n]+;\n",
                                regex::escape(v)
                            ))
                            .unwrap();
                            let (b4, _) = fancy_subn_count(&init_decl_re, &body, 1, |mm| {
                                format!(
                                    "{}{}{t} {v}__obj = null;\n",
                                    mm.get(0).unwrap().as_str(),
                                    mm.name("i").unwrap().as_str()
                                )
                            });
                            body = b4;
                        }
                    }
                }

                if body != b0 {
                    out.replace_range(o..z, &body);
                }
            }
        }

        if out == s {
            (None, (n_uninit, n_objnew, n_chained, n_refs))
        } else {
            (Some(out), (n_uninit, n_objnew, n_chained, n_refs))
        }
    });

    let mut uninit = 0usize;
    let mut objnew = 0usize;
    let mut chained = 0usize;
    let mut refs = 0usize;
    for (_, (u, o, c, r)) in results {
        uninit += u;
        objnew += o;
        chained += c;
        refs += r;
    }

    Ok((
        0,
        format!(
            "052: {{'uninit': {uninit}, 'objnew': {objnew}, 'chained': {chained}, 'refs': {refs}}}\n"
        ),
    ))
}
