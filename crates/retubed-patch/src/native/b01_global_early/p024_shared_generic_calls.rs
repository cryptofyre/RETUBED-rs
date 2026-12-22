use crate::lib_helpers::{block_end, write_report};
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::Result;
use regex::Regex;
use std::sync::LazyLock;

static NOTE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r#"[ \t]*__Rewind\.Note\("(?P<txt>[^"\n]*which instantiation of (?P<callee>[\w.]+) is called was not recovered \(its code is shared by every instantiation over classes\)[^"\n]*)"\);\n"#,
    )
    .unwrap()
});
static SIG: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?m)^(?<ind>\t+)(?:\[[^\n]*\][ \t]*)*(?:(?:public|private|protected|internal|static|override|virtual|abstract|sealed|unsafe|extern|async|new)\s+)+[\w<>\[\],.? ]+?\s+(?<name>\w+)\s*<(?<tps>[^<>\n]+)>\s*\([^\n]*\)\s*(?:where [^\n]*)?\n(?<ind2>\t+)\{",
    )
    .unwrap()
});
static PROBE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"[ \t]*if \(__Rewind\.Opaque<long>\("__rgctx\(\)"\) == 0L\)\n[ \t]*\{\n[ \t]*\}\n"#)
        .unwrap()
});
static MULTI_SEMI: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?:;\s*){2,}").unwrap());
static PARTS_NOTE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\d+ part\(s\) of this method").unwrap());

pub fn run(tree: &mut SourceTree, ctx: &NativeCtx<'_>) -> Result<(i32, String)> {
    let results = tree.par_transform_cs(|rel, orig| {
        if !orig.contains("shared by every instantiation over classes") {
            return (None, (0usize, 0usize, 0usize, Vec::new()));
        }
        let mut s = orig.to_string();
        let mut methods = 0usize;
        let mut calls = 0usize;
        let mut skipped_n = 0usize;
        let mut skipped = Vec::new();

        let matches: Vec<_> = SIG
            .captures_iter(orig)
            .filter(|c| &c["ind"] == &c["ind2"])
            .map(|c| {
                let m0 = c.get(0).unwrap();
                (
                    m0.end() - 1,
                    c.name("name").unwrap().as_str().to_string(),
                    c.name("tps").unwrap().as_str().to_string(),
                )
            })
            .collect();

        for (a, mname, tps_raw) in matches.into_iter().rev() {
            let Ok(z) = block_end(&s, a) else {
                continue;
            };
            let mut body = s[a..z].to_string();
            let Some(nm) = NOTE.captures(&body) else {
                continue;
            };
            let nm0 = nm.get(0).unwrap().as_str().to_string();
            let nm_txt = nm["txt"].to_string();
            let nm_callee = nm["callee"].to_string();
            let tps: Vec<&str> = tps_raw.split(',').map(str::trim).collect();
            let callee = nm_callee.rsplit('.').next().unwrap_or(&nm_callee);

            let cast_tp = if tps.len() == 1 {
                regex::escape(tps[0])
            } else {
                "X".to_string()
            };
            let call_re = Regex::new(&format!(
                r"(?P<cast>\({cast_tp}\))?(?P<recv>(?:[\w.]+\.)?){}<object>\(",
                regex::escape(callee)
            ))
            .unwrap();

            if tps.len() != 1 || !call_re.is_match(&body) {
                skipped_n += 1;
                skipped.push(format!("{rel}: {mname}<{tps_raw}> -> {callee}"));
                continue;
            }
            let t_param = tps[0];
            let mut n = 0usize;
            body = call_re
                .replace_all(&body, |c: &regex::Captures| {
                    n += 1;
                    format!("{}{callee}<{t_param}>(", &c["recv"])
                })
                .into_owned();

            let unsafe_as_re = Regex::new(&format!(
                r"out System\.Runtime\.CompilerServices\.Unsafe\.As<{}, object>\(ref (\w+)\)",
                regex::escape(t_param)
            ))
            .unwrap();
            body = unsafe_as_re.replace_all(&body, "out $1").into_owned();

            let needle = format!(
                "which instantiation of {nm_callee} is called was not recovered (its code is shared by every instantiation over classes)"
            );
            let rest = nm_txt.replace(&needle, "");
            let rest = MULTI_SEMI.replace_all(&rest, "; ");
            let rest = rest.trim_matches(|c: char| c == ';' || c.is_whitespace());
            let others: Vec<&str> = rest
                .split("; ")
                .filter(|p| {
                    !p.is_empty()
                        && !p.starts_with("Rgctx value used as data")
                        && !PARTS_NOTE.is_match(p)
                })
                .collect();

            let ind_len = nm0.len() - nm0.trim_start().len();
            let ind = &nm0[..ind_len];
            let mut repl = format!(
                "{ind}// REPAIRED (port/REPAIRS.md #024): shared-generic call restored to {callee}<{t_param}>.\n"
            );
            if !others.is_empty() {
                repl.push_str(&format!("{ind}__Rewind.Note(\"{}\");\n", others.join("; ")));
            }
            body = body.replacen(&nm0, &repl, 1);
            body = PROBE.replace(&body, "").into_owned();

            s.replace_range(a..z, &body);
            methods += 1;
            calls += n;
        }

        let changed = (s != orig).then_some(s);
        (changed, (methods, calls, skipped_n, skipped))
    });

    let (mut methods, mut calls, mut sk_n) = (0, 0, 0);
    let mut skipped = Vec::new();
    for (_, (m, c, sn, sk)) in results {
        methods += m;
        calls += c;
        sk_n += sn;
        skipped.extend(sk);
    }
    let mut report = skipped.join("\n");
    report.push('\n');
    write_report(ctx, "024_skipped.txt", &report)?;

    Ok((
        0,
        format!(
            "024: {{'methods': {methods}, 'calls': {calls}, 'skipped': {sk_n}}} (skipped -> 024_skipped.txt)\n"
        ),
    ))
}
