use crate::lib_helpers::{build_table_path, read_text_lf};
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::Result;
use regex::Regex;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::LazyLock;

static SLOT_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\*\(string\*\)(\d+)L").unwrap());
static HAVE_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"public static string L(\d+)").unwrap());

pub fn run(tree: &mut SourceTree, ctx: &NativeCtx<'_>) -> Result<(i32, String)> {
    let table_path = build_table_path(ctx, "050_string_literals", "tsv")?;
    let raw = read_text_lf(&table_path)?;
    let mut table: HashMap<String, String> = HashMap::new();
    for line in raw.split('\n') {
        if !line.trim().is_empty() {
            let (a, t) = match line.split_once('\t') {
                Some((a, t)) => (a, t),
                None => (line, ""),
            };
            table.insert(a.trim().to_string(), t.to_string());
        }
    }

    let results = tree.par_transform_cs(|_rel, s| {
        if !s.contains("*(string*)") {
            return (None, (0usize, Vec::<String>::new()));
        }
        let mut count = 0usize;
        let mut used_addrs = Vec::new();
        let replaced = SLOT_RE.replace_all(s, |caps: &regex::Captures| {
            let a = &caps[1];
            if table.contains_key(a) {
                used_addrs.push(a.to_string());
                count += 1;
                format!("global::Footlong.PortCompat.PortLiterals.L{a}")
            } else {
                caps[0].to_string()
            }
        });
        if count > 0 && replaced.as_ref() != s {
            (Some(replaced.into_owned()), (count, used_addrs))
        } else {
            (None, (count, used_addrs))
        }
    });

    let mut used: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut n = 0usize;
    for (rel, (cnt, addrs)) in results {
        if cnt == 0 {
            continue;
        }
        n += cnt;
        let asm = rel.split('/').next().unwrap_or("").to_string();
        let entry = used.entry(asm).or_default();
        for a in addrs {
            entry.insert(a);
        }
    }

    for (asm, addrs) in used {
        let p = format!("{asm}/Footlong/PortCompat/PortLiterals.cs");
        let mut allx: BTreeSet<String> = match tree.get(&p) {
            Some(existing) => HAVE_RE
                .captures_iter(existing)
                .map(|c| c[1].to_string())
                .collect(),
            None => BTreeSet::new(),
        };
        allx.extend(addrs);

        let body: Vec<String> = allx
            .iter()
            .map(|a| {
                let val = table
                    .get(a)
                    .ok_or_else(|| anyhow::anyhow!("050: missing literal address {a} in table"))?;
                Ok(format!("\t\tpublic static string L{a} = \"{val}\";"))
            })
            .collect::<Result<Vec<_>>>()?;

        let content = format!(
            "// Port-added (port/REPAIRS.md #050) - NOT recovered code: string literals the recovered code takes a `ref` to,\n\
             // decoded from their IL2CPP literal slots (address in the name).\n\
             namespace Footlong.PortCompat\n\
             {{\n\
             \tinternal static class PortLiterals\n\
             \t{{\n{}\n\t}}\n}}\n",
            body.join("\n")
        );
        tree.set(p, content);
    }

    Ok((0, format!("050: string literal slots resolved {n}")))
}
