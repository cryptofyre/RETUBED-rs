use super::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::Result;
use regex::Regex;
use std::sync::LazyLock;

static RES: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"__Rewind\.Effect\("__native_0x4BDFB20\(&this\.<>t__builder,[^"]*"\);"#).unwrap()
});
static EXC: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"__Rewind\.Effect\("__native_0x4BDFA50\(&this\.<>t__builder,[^"]*"\);"#).unwrap()
});
static SM_DECL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?:struct|class) (CG_\w+_d__\d+)(?:<[^>]*>)? : [^\n]*IAsyncStateMachine").unwrap()
});
static CATCH: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"catch \(Exception( \w+)?\)").unwrap());
static BUILDER: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"public ([\w.<>, ]+) CG__t__builder;").unwrap());

pub fn run(tree: &mut SourceTree, _ctx: &NativeCtx<'_>) -> Result<(i32, String)> {
    let results = tree.par_transform_cs(|rel, s| {
        if !s.contains("0x4BDFB20") && !s.contains("0x4BDFA50") {
            return (None, (0usize, 0usize, Vec::new()));
        }
        let mut hits: Vec<(usize, usize, bool)> = Vec::new();
        for m in RES.find_iter(s) {
            hits.push((m.start(), m.end(), true));
        }
        for m in EXC.find_iter(s) {
            hits.push((m.start(), m.end(), false));
        }
        hits.sort_by_key(|h| h.0);

        let mut edits: Vec<(usize, usize, String)> = Vec::new();
        let mut n_res = 0usize;
        let mut n_exc = 0usize;
        let mut skipped = Vec::new();

        for (ms, me, is_res) in hits {
            let last_decl = SM_DECL.find_iter(&s[..ms]).last();
            let btype = last_decl
                .and_then(|d| BUILDER.captures(&s[d.end()..]))
                .map(|c| c[1].to_string());
            let line = s[..ms].bytes().filter(|&b| b == b'\n').count() + 1;
            if btype.as_deref() != Some("Awaitable.AwaitableAsyncMethodBuilder") {
                skipped.push(format!(
                    "{rel}:{line}  builder={}",
                    btype.as_deref().unwrap_or("None")
                ));
                continue;
            }
            if is_res {
                edits.push((ms, me, "CG__t__builder.SetResult();".to_string()));
                n_res += 1;
            } else {
                let last_catch = CATCH.captures_iter(&s[..ms]).last();
                let Some(cm) = last_catch else {
                    skipped.push(format!("{rel}:{line}  SetException without nearby catch"));
                    continue;
                };
                let c0 = cm.get(0).unwrap();
                if s[c0.end()..ms].bytes().filter(|&b| b == b'\n').count() > 4 {
                    skipped.push(format!("{rel}:{line}  SetException without nearby catch"));
                    continue;
                }
                let var = cm
                    .get(1)
                    .map(|g| g.as_str().trim().to_string())
                    .filter(|v| !v.is_empty());
                let var_name = match var {
                    Some(v) => v,
                    None => {
                        edits.push((c0.start(), c0.end(), "catch (Exception CG_ex)".to_string()));
                        "CG_ex".to_string()
                    }
                };
                edits.push((ms, me, format!("CG__t__builder.SetException({var_name});")));
                n_exc += 1;
            }
        }

        if edits.is_empty() {
            return (None, (n_res, n_exc, skipped));
        }
        edits.sort_by(|a, b| b.0.cmp(&a.0));
        let mut out = s.to_string();
        for (a, z, rep) in edits {
            out.replace_range(a..z, &rep);
        }
        (Some(out), (n_res, n_exc, skipped))
    });

    let mut tot_r = 0usize;
    let mut tot_e = 0usize;
    let mut skipped = Vec::new();
    for (_, (r, e, sk)) in results {
        tot_r += r;
        tot_e += e;
        skipped.extend(sk);
    }

    let mut log = format!(
        "004: {{'SetResult': {tot_r}, 'SetException': {tot_e}}} skipped {}\n",
        skipped.len()
    );
    for k in skipped {
        log.push_str(&format!("   skip {k}\n"));
    }
    Ok((0, log))
}
