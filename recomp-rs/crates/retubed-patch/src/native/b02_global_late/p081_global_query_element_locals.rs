use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::Result;
use regex::Regex;
use std::collections::BTreeMap;
use std::sync::LazyLock;

static DECON: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?m)^(?P<ind>\t+)resolvedChunk\.Get\(index\)\.Deconstruct\((?P<outs>[^;]*)\);\n")
        .unwrap()
});
static DECL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?P<type>(?:InternalCompilerInterface\.Unchecked(?:RefRO|RefRW)|DynamicBuffer|RefRO|RefRW|EnabledRef\w*)<[\w.]+>) (?P<var>\w+) = default;",
    )
    .unwrap()
});

fn upsert(list: &mut Vec<(String, String)>, k: String, v: String) {
    if let Some((_, ev)) = list.iter_mut().find(|(ek, _)| ek == &k) {
        *ev = v;
    } else {
        list.push((k, v));
    }
}

pub fn run(tree: &mut SourceTree, _ctx: &NativeCtx<'_>) -> Result<(i32, String)> {
    let results = tree.par_transform_cs(|_rel, s| {
        if !s.contains("resolvedChunk.Get(index).Deconstruct(") {
            return (None, (0usize, 0usize));
        }
        let mut out = s.to_string();
        let mut k = 0usize;
        let matches: Vec<(usize, usize, String, String)> = DECON
            .captures_iter(s)
            .map(|c| {
                let m = c.get(0).unwrap();
                (m.start(), m.end(), c["ind"].to_string(), c["outs"].to_string())
            })
            .collect();

        for (d_start, d_end, ind, outs_raw) in matches.into_iter().rev() {
            let brace_pos = out[..d_start].rfind("\n\t\t{\n");
            let start = match brace_pos {
                Some(bp) => out[..bp + 1].rfind("\n\t\t"),
                None => None,
            };
            let end = out[d_end..]
                .find("\n\t\t}\n")
                .map(|off| d_end + off)
                .unwrap_or_else(|| {
                    out.char_indices()
                        .next_back()
                        .map_or(0, |(idx, _)| idx)
                });
            let body = match start {
                Some(st) if st <= end => &out[st..end],
                _ => "",
            };

            let mut decls: Vec<(String, String)> = Vec::new();
            for m in DECL.captures_iter(body) {
                upsert(&mut decls, m["var"].to_string(), m["type"].to_string());
            }

            let outs: Vec<String> = outs_raw
                .split(',')
                .map(str::trim)
                .filter_map(|o| o.strip_prefix("out ").map(str::to_string))
                .collect();

            let mut by_type: BTreeMap<String, Vec<String>> = BTreeMap::new();
            for o in &outs {
                if let Some((_, ty)) = decls.iter().find(|(v, _)| v == o) {
                    by_type.entry(ty.clone()).or_default().push(o.clone());
                }
            }

            let mut adds = String::new();
            for (v, t) in &decls {
                if outs.iter().any(|o| o == v) {
                    continue;
                }
                let Some(matching) = by_type.get(t) else {
                    continue;
                };
                if matching.len() != 1 {
                    continue;
                }
                let ve = regex::escape(v);
                let assigned_re = crate::lib_helpers::compile_fancy(&format!(
                    r"(?<![\w.]){ve} = (?!default;)|\bout {ve}\b|\bref {ve}\s*[,)]"
                ))
                .unwrap();
                if assigned_re.is_match(body).unwrap_or(false) {
                    continue;
                }
                let body_no_decl = body.replace(&format!("{t} {v} = default;"), "");
                let read_re = crate::lib_helpers::compile_fancy(&format!(r"(?<![\w.]){ve}\b(?!\s*=)")).unwrap();
                if !read_re.is_match(&body_no_decl).unwrap_or(false) {
                    continue;
                }
                let short_t = t
                    .split('<')
                    .next()
                    .unwrap_or("")
                    .rsplit('.')
                    .next()
                    .unwrap_or("");
                adds.push_str(&format!(
                    "{ind}{v} = {}; // REPAIRED (port/REPAIRS.md #081): the query element's {short_t}, read through a never-assigned local\n",
                    matching[0]
                ));
                k += 1;
            }
            if !adds.is_empty() {
                out.insert_str(d_end, &adds);
            }
        }

        if k > 0 {
            (Some(out), (k, 1usize))
        } else {
            (None, (0usize, 0usize))
        }
    });

    let mut n = 0usize;
    let mut files = 0usize;
    let mut log = String::new();
    for (rel, (k, f)) in results {
        if k > 0 {
            log.push_str(&format!("  {rel}: {k}\n"));
            n += k;
            files += f;
        }
    }
    log.push_str(&format!(
        "081: query element locals assigned {n} in {files} files\n"
    ));

    Ok((0, log))
}
