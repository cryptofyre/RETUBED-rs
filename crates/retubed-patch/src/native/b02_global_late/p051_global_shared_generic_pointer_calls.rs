use crate::lib_helpers::{block_end, compile_fancy};
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::Result;
use regex::Regex;
use std::sync::LazyLock;

static SIG: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?m)^(?<ind>\t+)(?:\[[^\n]*\][ \t]*)*(?:(?:public|private|protected|internal|static|override|virtual|abstract|sealed|unsafe|extern|async|new|readonly)\s+)*(?<rest>[\w<>\[\],.? ]+?\s+\w+\s*(?:<[^<>\n]+>)?\s*\([^\n]*\)\s*(?:where [^\n]*)?)\n(?<ind2>\t+)\{",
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
static CALL: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\(\((?P<T>[\w.<>, ]+)\*\)\(&(?P<v>[\w@]+)\)\)->").unwrap());
static REF: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"ref \*\((?P<T>[\w.<>, ]+)\*\)\(&(?P<v>[\w@]+)\)").unwrap());
static GEN_ARGS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"<([^<>]+)>").unwrap());

fn shared_of(t: &str) -> Option<String> {
    let m = GEN_ARGS.captures(t)?;
    let full = m.get(0)?;
    let args = m[1]
        .split(',')
        .map(|_| "object")
        .collect::<Vec<_>>()
        .join(", ");
    Some(format!("{}<{}>{}", &t[..full.start()], args, &t[full.end()..]))
}

pub fn run(tree: &mut SourceTree, _ctx: &NativeCtx<'_>) -> Result<(i32, String)> {
    let results = tree.par_transform_cs(|_rel, s| {
        if !s.contains("*)(&") {
            return (None, (0usize, 0usize, 0usize));
        }
        let mut out = s.to_string();
        let mut n_calls = 0usize;
        let mut n_refs = 0usize;
        let mut n_redecl = 0usize;

        let sigs: Vec<(usize, usize)> = SIG
            .captures_iter(s)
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
            let mut body = b0.clone();

            for (rx, is_call) in [(&*CALL, true), (&*REF, false)] {
                let matches: Vec<(String, String, String)> = rx
                    .captures_iter(&body)
                    .map(|c| {
                        (
                            c.get(0).unwrap().as_str().to_string(),
                            c["T"].to_string(),
                            c["v"].to_string(),
                        )
                    })
                    .collect();
                for (full, t, v) in matches {
                    let decl_pat = format!(
                        r"(?<![\w.<])(?<D>[\w.<>, ]+?)\s+{}\b\s*(?:=|;)",
                        regex::escape(&v)
                    );
                    let decl_re = compile_fancy(&decl_pat).unwrap();
                    let decl = decl_re.captures(&body).ok().flatten();
                    let d = decl.as_ref().map(|c| c.name("D").unwrap().as_str().trim());
                    if d == Some(t.as_str()) {
                        // already declared with T
                    } else if d.is_some() && shared_of(&t).as_deref() == d {
                        let gm = decl.as_ref().unwrap().name("D").unwrap();
                        body.replace_range(gm.start()..gm.end(), &t);
                        n_redecl += 1;
                    } else {
                        continue;
                    }
                    let rep = if is_call {
                        format!("{v}.")
                    } else {
                        format!("ref {v}")
                    };
                    body = body.replace(&full, &rep);
                    if is_call {
                        n_calls += 1;
                    } else {
                        n_refs += 1;
                    }
                }
            }

            if body != b0 {
                out.replace_range(o..z, &body);
            }
        }

        if out == s {
            (None, (n_calls, n_refs, n_redecl))
        } else {
            (Some(out), (n_calls, n_refs, n_redecl))
        }
    });

    let mut calls = 0usize;
    let mut refs = 0usize;
    let mut redeclared = 0usize;
    for (_, (c, r, d)) in results {
        calls += c;
        refs += r;
        redeclared += d;
    }

    Ok((
        0,
        format!("051: {{'calls': {calls}, 'refs': {refs}, 'redeclared': {redeclared}}}\n"),
    ))
}
