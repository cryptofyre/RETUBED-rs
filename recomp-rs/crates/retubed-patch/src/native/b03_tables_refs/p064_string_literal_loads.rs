use crate::lib_helpers::{build_table_path, read_text_lf};
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{Context, Result};
use regex::Regex;
use std::collections::HashMap;
use std::sync::LazyLock;

static LOAD_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"__Rewind\.Opaque<(string|object)>\("__load8\((\d+)L\)"\)"#).unwrap()
});

fn cs_escape(t: &str) -> String {
    let mut out = String::with_capacity(t.len() + 2);
    out.push('"');
    for ch in t.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

pub fn run(tree: &mut SourceTree, ctx: &NativeCtx<'_>) -> Result<(i32, String)> {
    let table_path = build_table_path(ctx, "064_string_literal_loads", "tsv")?;
    let raw = read_text_lf(&table_path)?;
    let mut table: HashMap<String, String> = HashMap::new();
    for line in raw.split('\n') {
        if !line.trim().is_empty() {
            let (a, t) = match line.split_once('\t') {
                Some((a, t)) => (a, t),
                None => (line, ""),
            };
            let decoded: String = serde_json::from_str(t)
                .with_context(|| format!("064: invalid JSON string for slot {a}: {t:?}"))?;
            table.insert(a.to_string(), decoded);
        }
    }

    let results = tree.par_transform_cs(|_rel, s| {
        if !s.contains("__Rewind.Opaque<") {
            return (None, 0usize);
        }
        let mut count = 0usize;
        let replaced = LOAD_RE.replace_all(s, |caps: &regex::Captures| {
            let addr = &caps[2];
            if let Some(val) = table.get(addr) {
                count += 1;
                let lit = cs_escape(val);
                if &caps[1] == "string" {
                    lit
                } else {
                    format!("(object){lit}")
                }
            } else {
                caps[0].to_string()
            }
        });
        if count > 0 && replaced.as_ref() != s {
            (Some(replaced.into_owned()), count)
        } else {
            (None, count)
        }
    });

    let n: usize = results.into_iter().map(|(_, c)| c).sum();
    Ok((0, format!("064: string literal loads resolved {n}")))
}
