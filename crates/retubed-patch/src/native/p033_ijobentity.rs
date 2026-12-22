use super::{diag_rel_path, NativeCtx};
use crate::lib_helpers::block_end;
use crate::vfs::SourceTree;
use anyhow::Result;
use fancy_regex::Regex as FancyRegex;
use regex::Regex;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;

const GEN_TYPES: &[&str] = &["InternalCompilerQueryAndHandleData", "InternalCompiler"];

static DECL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?m)^(?P<attrs>(?:[ \t]*\[[^\n]*\]\n)*)(?P<ind>[ \t]*)(?P<mods>(?:(?:public|internal|private|protected|unsafe)\s+)*)struct\s+(?P<name>\w+)\s*:\s*(?P<bases>[^\n{]*\bIJobEntity\b[^\n{]*)\n").unwrap()
});
static GEN_METHOD: LazyLock<FancyRegex> = LazyLock::new(|| {
    crate::lib_helpers::compile_fancy(
        r"(?m)^(?P<ind>\t+)(?:\[[^\n]*\]\n(?P=ind))*(?:public |private |internal )?(?:unsafe )?(?:void|JobHandle) (?:IJobChunk\.Execute|Execute(?=\(in ArchetypeChunk)|__ThrowCodeGenException|Run|RunByRef|Schedule|ScheduleByRef|ScheduleParallel|ScheduleParallelByRef)\([^\n]*\)\n(?P=ind)\{",
    )
    .unwrap()
});
static CG_ATTR: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?m)^[ \t]*\[CompilerGenerated\]\n").unwrap());
static INACC_JOB: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\.(__TypeHandle|__ChunkBaseEntityIndices)' is inaccessible").unwrap());
static SETTER_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\b([\w.@]+)\.__(TypeHandle|ChunkBaseEntityIndices) = (.+);").unwrap());

fn remove_block(body: &str, start: usize, match_end: usize) -> String {
    let Ok(mut end) = block_end(body, match_end - 1) else {
        return body.to_string();
    };
    let b = body.as_bytes();
    while end < b.len() && (b[end] == b' ' || b[end] == b'\t') {
        end += 1;
    }
    if body[end..].starts_with('\n') {
        end += 1;
    }
    if body[end..].starts_with('\n') {
        end += 1;
    }
    format!("{}{}", &body[..start], &body[end..])
}

pub fn run(tree: &mut SourceTree, ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let results = tree.par_transform_cs(|_rel, orig| {
        if !orig.contains("IJobEntity") {
            return (None, (0usize, 0usize, 0usize, 0usize));
        }
        let mut s = orig.to_string();
        let mut jobs = 0usize;
        let mut types = 0usize;
        let mut methods = 0usize;
        let mut fields = 0usize;

        let matches: Vec<_> = DECL.captures_iter(&s).map(|c| {
            let m0 = c.get(0).unwrap();
            (
                m0.start(),
                m0.end(),
                c["attrs"].to_string(),
                c["ind"].to_string(),
                c["mods"].to_string(),
                c["name"].to_string(),
                c["bases"].to_string(),
            )
        }).collect();

        for (ms, me, raw_attrs, ind, raw_mods, name, raw_bases) in matches.into_iter().rev() {
            let Some(rel_b) = s[me - 1..].find('{') else {
                continue;
            };
            let o = me - 1 + rel_b;
            let Ok(z) = block_end(&s, o) else {
                continue;
            };
            let orig_span = s[ms..z].to_string();
            let mut body = s[o..z].to_string();
            let inner = format!("{ind}\t");
            let inner_esc = regex::escape(&inner);

            for t in GEN_TYPES {
                let pat = format!(
                    r"(?m)^(?:{inner_esc}\[[^\n]*\]\n)*{inner_esc}(?:public |private |internal )?struct {t}\b[^\n]*\n{inner_esc}\{{",
                );
                let tre = Regex::new(&pat).unwrap();
                while let Some(tm) = tre.find(&body) {
                    let st = tm.start();
                    let en = tm.end();
                    body = remove_block(&body, st, en);
                    types += 1;
                }
            }

            while let Ok(Some(gm)) = GEN_METHOD.find(&body) {
                let st = gm.start();
                let en = gm.end();
                body = remove_block(&body, st, en);
                methods += 1;
            }

            let fre_pat = format!(
                r"(?m)^(?:{inner_esc}\[[^\n]*\]\n)*{inner_esc}(?:public |private |internal )?[\w.<>]+ (?:__TypeHandle|__ChunkBaseEntityIndices);\n\n?"
            );
            let fre = Regex::new(&fre_pat).unwrap();
            let mut k = 0usize;
            body = fre
                .replace_all(&body, |_: &regex::Captures<'_>| {
                    k += 1;
                    ""
                })
                .into_owned();
            fields += k;

            let mut setters = format!(
                "\n{inner}// Port-added (port/REPAIRS.md #033): the inlined generator scheduling code sets these.\n\
                 {inner}internal void __PortSetTypeHandle(InternalCompilerQueryAndHandleData.TypeHandle value)\n{inner}{{\n{inner}\t__TypeHandle = value;\n{inner}}}\n"
            );
            if orig_span.contains("__ChunkBaseEntityIndices") {
                setters.push_str(&format!(
                    "\n{inner}internal void __PortSetChunkBaseEntityIndices(Unity.Collections.NativeArray<int> value)\n{inner}{{\n{inner}\t__ChunkBaseEntityIndices = value;\n{inner}}}\n"
                ));
            }
            body.insert_str(1, &setters);

            let attrs = CG_ATTR.replace_all(&raw_attrs, "");
            let bases = raw_bases
                .split(',')
                .map(str::trim)
                .filter(|b| *b != "IJobChunk")
                .collect::<Vec<_>>()
                .join(", ");
            let mods = if raw_mods.contains("partial") {
                raw_mods
            } else {
                format!("{raw_mods}partial ")
            };
            let rep = format!("{attrs}{ind}{mods}struct {name} : {bases}\n{ind}{body}");
            s.replace_range(ms..z, &rep);
            jobs += 1;
        }

        if s != orig {
            (Some(s), (jobs, types, methods, fields))
        } else {
            (None, (jobs, types, methods, fields))
        }
    });

    let mut jobs = 0usize;
    let mut types = 0usize;
    let mut methods = 0usize;
    let mut fields = 0usize;
    for (_, (a, b, c, d)) in results {
        jobs += a;
        types += b;
        methods += c;
        fields += d;
    }

    let mut log = format!(
        "033: {{'jobs': {jobs}, 'types': {types}, 'methods': {methods}, 'fields': {fields}}}\n"
    );

    if let Some(gate) = ctx.gate.as_deref_mut() {
        let mut sites: BTreeMap<String, BTreeSet<usize>> = BTreeMap::new();
        for (_asm, _rc, errs, _fb) in gate.run_pass(tree, "port033_gate")? {
            for (fnm, ln, _col, code, msg) in errs {
                if code == "CS0122" && INACC_JOB.is_match(&msg) {
                    if let Some(rel) = diag_rel_path(tree, &fnm) {
                        sites.entry(rel).or_default().insert(ln);
                    }
                }
            }
        }
        let mut n = 0usize;
        for (rel, lns) in sites {
            let Some(orig) = tree.get(&rel).map(str::to_string) else {
                continue;
            };
            let mut lines: Vec<String> = orig.split('\n').map(str::to_string).collect();
            for ln in lns {
                if ln == 0 || ln > lines.len() {
                    continue;
                }
                let mut k = 0usize;
                let updated = SETTER_RE
                    .replace_all(&lines[ln - 1], |c: &regex::Captures<'_>| {
                        k += 1;
                        format!("{}.__PortSet{}({});", &c[1], &c[2], &c[3])
                    })
                    .into_owned();
                if k > 0 {
                    lines[ln - 1] = updated;
                    n += k;
                }
            }
            tree.set(rel, lines.join("\n"));
        }
        log.push_str(&format!(
            "033: generator-private job field stores -> setters {n}\n"
        ));
    }

    Ok((0, log))
}
