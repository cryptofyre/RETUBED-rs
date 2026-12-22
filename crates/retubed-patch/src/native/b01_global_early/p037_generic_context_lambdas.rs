use crate::lib_helpers::{block_end, replace_method, resolve_spec};
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{Context, Result};
use regex::Regex;
use std::collections::HashSet;
use std::sync::LazyLock;

const TAG: &str = "REPAIRED (port/REPAIRS.md #037)";
const ITEM_FILTER: &str = "Footlong.Content.Definitions/Footlong/Content/ItemFilter.cs";

static SIG: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?m)^(?<ind>\t+)(?:\[[^\n]*\][ \t]*)*(?:(?:public|private|protected|internal|static|override|virtual|abstract|sealed|unsafe|extern|async|new)\s+)+[\w<>\[\],.? ]+?\s+\w+\s*(?:<(?<tps>[^<>\n]+)>)?\s*\([^\n]*\)\s*(?:where [^\n]*)?\n(?<ind2>\t+)\{",
    )
    .unwrap()
});
static HANDLE_LOAD: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"[ \t]*(\w+)\.value = \(nint\)__Rewind\.Opaque<long>\("__load8\(m0\)"\);\n"#)
        .unwrap()
});
static LAMBDA_INIT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"__Rewind\.Reference<(?P<D>[^\n]+?)>\((?P<b>\w+)\)\.\.ctor\(\(object\)(?P<o>[\w.@]+), \(IntPtr\)\(nint\)__ldftn\((?P<C>[\w.<>]+)\.(?P<M>\w+)\)\);",
    )
    .unwrap()
});
static EXT_REF_GEN: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"ExternalReference<(\w+)>").unwrap());

pub fn run(tree: &mut SourceTree, _ctx: &NativeCtx<'_>) -> Result<(i32, String)> {
    let results = tree.par_transform_cs(|_, orig| {
        if !orig.contains("GetTypeFromHandle(")
            && !orig.contains("ExternalReference<object>")
            && !orig.contains("__ldftn")
        {
            return (None, (0usize, 0usize, 0usize));
        }
        let mut s = orig.to_string();
        let mut typeof_n = 0usize;
        let mut lambdas_n = 0usize;
        let mut extref_n = 0usize;

        let matches: Vec<_> = SIG
            .captures_iter(orig)
            .filter(|m| &m["ind"] == &m["ind2"])
            .map(|m| {
                let m0 = m.get(0).unwrap();
                let tps = m.name("tps").map_or("", |x| x.as_str()).to_string();
                (m0.end() - 1, tps)
            })
            .collect();

        for (o, tps_raw) in matches.into_iter().rev() {
            let Ok(z) = block_end(&s, o) else {
                continue;
            };
            let mut body = s[o..z].to_string();
            let tps: Vec<&str> = tps_raw
                .split(',')
                .map(str::trim)
                .filter(|t| !t.is_empty())
                .collect();

            // typeof(T)
            if tps.len() == 1 && body.contains("GetTypeFromHandle(") {
                let hms: Vec<(String, String)> = HANDLE_LOAD
                    .captures_iter(&body)
                    .map(|hm| (hm[0].to_string(), hm[1].to_string()))
                    .collect();
                for (full, h) in hms {
                    body = body.replacen(&full, "", 1);
                    let re = Regex::new(&format!(
                        r"Type\.GetTypeFromHandle\({}\)",
                        regex::escape(&h)
                    ))
                    .unwrap();
                    let rep = format!("typeof({})", tps[0]);
                    let mut n = 0usize;
                    body = re
                        .replace_all(&body, |_: &regex::Captures| {
                            n += 1;
                            rep.clone()
                        })
                        .into_owned();
                    typeof_n += n;
                }
            }

            // cached lambdas
            let lms: Vec<(String, String, String, String, String)> = LAMBDA_INIT
                .captures_iter(&body)
                .map(|lm| {
                    (
                        lm[0].to_string(),
                        lm["D"].to_string(),
                        lm["b"].to_string(),
                        lm["o"].to_string(),
                        lm["M"].to_string(),
                    )
                })
                .collect();
            for (full, d_ty, b_var, o_var, m_name) in lms {
                let rep = format!("{d_ty} __d_{b_var} = new {d_ty}({o_var}.{m_name}); // {TAG}: cached lambda");
                body = body.replacen(&full, &rep, 1);
                body = body.replace(
                    &format!("__Rewind.Reference<{d_ty}>({b_var})"),
                    &format!("__d_{b_var}"),
                );
                lambdas_n += 1;
            }

            // ExternalReference<object> standing for the method's one ExternalReference<X>
            if body.contains("ExternalReference<object>") {
                let xs: HashSet<String> = EXT_REF_GEN
                    .captures_iter(&body)
                    .map(|c| c[1].to_string())
                    .filter(|x| x != "object")
                    .collect();
                if xs.len() == 1 {
                    let x = xs.into_iter().next().unwrap();
                    let n = body.matches("ExternalReference<object>").count();
                    body = body.replace("ExternalReference<object>", &format!("ExternalReference<{x}>"));
                    extref_n += n;
                }
            }

            if body != s[o..z] {
                s.replace_range(o..z, &body);
            }
        }

        let changed = (s != orig).then_some(s);
        (changed, (typeof_n, lambdas_n, extref_n))
    });

    let (mut typeof_n, mut lambdas_n, mut extref_n) = (0, 0, 0);
    for (_, (t, l, e)) in results {
        typeof_n += t;
        lambdas_n += l;
        extref_n += e;
    }

    let mut itemfilter = 0usize;
    let mut s = tree
        .get(ITEM_FILTER)
        .with_context(|| format!("037: missing file {ITEM_FILTER}"))?
        .to_string();
    if !s.contains(TAG) {
        let anchors: [(&str, String); 4] = [
            (
                "A1:61:1:2:137:57a0cc38406a2580:57a0cc38406a2580ebf6c1f8:7f78628162328bcf1792af9a",
                format!(
                    "\t\t// {TAG}: fully-shared generic body rebuilt from the sibling overloads' semantics (inferred)\n\
\t\tprotected bool ContainsAny<TItem, TCompare>(IReadOnlyList<TItem> haystack, IReadOnlyList<TCompare> needles, Func<TItem, TCompare> getter)\n\
\t\t{{\n\
\t\t\tif (haystack == null)\n\
\t\t\t{{\n\
\t\t\t\treturn false;\n\
\t\t\t}}\n\
\t\t\tforeach (TItem item in haystack)\n\
\t\t\t{{\n\
\t\t\t\tTCompare value = getter(item);\n\
\t\t\t\tforeach (TCompare needle in needles)\n\
\t\t\t\t{{\n\
\t\t\t\t\tif (EqualityComparer<TCompare>.Default.Equals(value, needle))\n\
\t\t\t\t\t{{\n\
\t\t\t\t\t\treturn true;\n\
\t\t\t\t\t}}\n\
\t\t\t\t}}\n\
\t\t\t}}\n\
\t\t\treturn false;\n\
\t\t}}"
                ),
            ),
            (
                "A1:294:1:2:137:2f0b9a10b5a5b376:2f0b9a10b5a5b37612b1a588:39154153d66c684be75c0553",
                format!(
                    "\t\t// {TAG}: fully-shared generic body rebuilt from the sibling overloads' semantics (inferred)\n\
\t\tprotected bool ContainsAll<TItem, TCompare>(IReadOnlyList<TItem> haystack, IReadOnlyList<TCompare> needles, Func<TItem, TCompare> getter)\n\
\t\t{{\n\
\t\t\tif (haystack == null)\n\
\t\t\t{{\n\
\t\t\t\treturn false;\n\
\t\t\t}}\n\
\t\t\tforeach (TItem item in haystack)\n\
\t\t\t{{\n\
\t\t\t\tif (!needles.Contains(getter(item)))\n\
\t\t\t\t{{\n\
\t\t\t\t\treturn false;\n\
\t\t\t\t}}\n\
\t\t\t}}\n\
\t\t\treturn true;\n\
\t\t}}"
                ),
            ),
            (
                "A1:567:1:2:71:28f80b46b40f12c9:28f80b46b40f12c9ea5c75e8:16029a030483b874c75bcd5f",
                format!(
                    "\t\t// {TAG}: fully-shared generic body rebuilt (Enum.HasFlag on haystack; inferred)\n\
\t\tprotected bool ContainsAnyFlag<T>(T haystack, IReadOnlyList<T> needles) where T : Enum\n\
\t\t{{\n\
\t\t\tif (needles == null)\n\
\t\t\t{{\n\
\t\t\t\treturn false;\n\
\t\t\t}}\n\
\t\t\tforeach (T needle in needles)\n\
\t\t\t{{\n\
\t\t\t\tif (haystack.HasFlag(needle))\n\
\t\t\t\t{{\n\
\t\t\t\t\treturn true;\n\
\t\t\t\t}}\n\
\t\t\t}}\n\
\t\t\treturn false;\n\
\t\t}}"
                ),
            ),
            (
                "A1:680:1:2:72:15acebd80f8df10c:15acebd80f8df10c3d283a19:d90fc7f342554dba3f873690",
                format!(
                    "\t\t// {TAG}: fully-shared generic body rebuilt (Enum.HasFlag on haystack; inferred)\n\
\t\tprotected bool ContainsAllFlags<T>(T haystack, IReadOnlyList<T> needles) where T : Enum\n\
\t\t{{\n\
\t\t\tif (needles == null)\n\
\t\t\t{{\n\
\t\t\t\treturn false;\n\
\t\t\t}}\n\
\t\t\tforeach (T needle in needles)\n\
\t\t\t{{\n\
\t\t\t\tif (!haystack.HasFlag(needle))\n\
\t\t\t\t{{\n\
\t\t\t\t\treturn false;\n\
\t\t\t\t}}\n\
\t\t\t}}\n\
\t\t\treturn true;\n\
\t\t}}"
                ),
            ),
        ];
        for (spec, replacement) in &anchors {
            let old = resolve_spec(&s, spec)?
                .with_context(|| format!("037: anchor not found in {ITEM_FILTER}: {spec}"))?;
            s = replace_method(&s, &regex::escape(&old), replacement)?;
        }
        let has_linq = resolve_spec(
            &s,
            "A1:3:1:0:18:9cff1c8a89cc1778:9cff1c8a89cc1778354a4f57:9cff1c8a89cc1778354a4f57",
        )?
        .is_some_and(|needle| s.contains(&needle));
        if !has_linq {
            s = format!("using System.Linq;\n{s}");
        }
        tree.set(ITEM_FILTER, s);
        itemfilter = 4;
    }

    Ok((
        0,
        format!(
            "037: {{'typeof': {typeof_n}, 'lambdas': {lambdas_n}, 'extref': {extref_n}, 'itemfilter': {itemfilter}}}\n"
        ),
    ))
}
