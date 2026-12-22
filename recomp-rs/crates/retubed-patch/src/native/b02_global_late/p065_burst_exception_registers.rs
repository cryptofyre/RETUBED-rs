use super::fancy_subn;
use crate::lib_helpers::block_end;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{anyhow, Result};
use regex::Regex;
use std::collections::BTreeSet;
use std::sync::LazyLock;

static BURST_TYPE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\[BurstCompile[^\]]*\]\s*(?:\[[^\]]*\]\s*)*(?:\w+\s+)*(?:struct|class)\s+\w+")
        .unwrap()
});
static EX_DECL: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?m)^[ \t]*Exception (\w+);\n").unwrap());

pub fn run(tree: &mut SourceTree, _ctx: &NativeCtx<'_>) -> Result<(i32, String)> {
    let results = tree.par_transform_cs(|rel, s| -> (Option<String>, Result<usize>) {
        if !s.contains("BurstCompile") {
            return (None, Ok(0));
        }
        let mut out = s.to_string();
        let mut n = 0usize;
        let matches: Vec<usize> = BURST_TYPE.find_iter(s).map(|m| m.end()).collect();

        for mend in matches.into_iter().rev() {
            let Some(off) = out[mend..].find('{') else {
                return (None, Err(anyhow!("065: missing '{{' after BurstCompile in {rel}")));
            };
            let o = mend + off;
            let e = match block_end(&out, o) {
                Ok(v) => v,
                Err(err) => return (None, Err(err)),
            };
            let mut body = out[o..e].to_string();
            let vars: BTreeSet<String> = EX_DECL
                .captures_iter(&body)
                .map(|c| c[1].to_string())
                .collect();
            for v in vars {
                let ve = regex::escape(&v);
                let real_assign = crate::lib_helpers::compile_fancy(&format!(r"\b{ve} = (?!null;)")).unwrap();
                if real_assign.is_match(&body).unwrap_or(false) {
                    continue;
                }
                let tail_re = crate::lib_helpers::compile_fancy(&format!(
                    r"(?m)^(?<i>[ \t]*)if \({ve} == null\)\n\k<i>\{{\n\k<i>\treturn;\n\k<i>\}}\n\k<i>throw {ve};\n"
                ))
                .unwrap();
                if !tail_re.is_match(&body).unwrap_or(false) {
                    continue;
                }
                let (b1, _) = fancy_subn(&tail_re, &body, |t| {
                    format!(
                        "{}return; // REPAIRED (port/REPAIRS.md #065): re-throw tail of a removed landing pad (Burst)\n",
                        t.name("i").unwrap().as_str()
                    )
                });
                let decl_re = Regex::new(&format!(r"(?m)^[ \t]*Exception {ve};\n")).unwrap();
                let null_re = Regex::new(&format!(r"(?m)^[ \t]*{ve} = null;\n")).unwrap();
                let b2 = decl_re.replace_all(&b1, "");
                body = null_re.replace_all(&b2, "").into_owned();
                n += 1;
            }
            out.replace_range(o..e, &body);
        }

        if out != s {
            (Some(out), Ok(n))
        } else {
            (None, Ok(n))
        }
    });

    let mut total = 0usize;
    for (_, res) in results {
        total += res?;
    }

    Ok((0, format!("065: Burst re-throw tails removed: {total}\n")))
}
