use crate::lib_helpers::{block_end, remove_type, replace_method};
use crate::vfs::SourceTree;
use anyhow::{bail, Context, Result};
use fancy_regex::Regex as FancyRegex;
use regex::Regex;
use std::collections::BTreeMap;
use std::sync::LazyLock;

const SSU: &str = "Sirenix.Serialization.Utilities.";

const SHARED_TYPES: &[&str] = &[
    "ReferenceEqualityComparer",
    "WeakValueSetter",
    "WeakValueGetter",
    "ValueSetter",
    "ValueGetter",
    "FastTypeComparer",
    "Cache",
    "ICache",
    "ImmutableList",
];

const SHARED_EXT: &[(&str, &str)] = &[
    ("GetNiceFullName", "TypeExtensions"),
    ("GetNiceName", "TypeExtensions"),
    ("IsCastableTo", "TypeExtensions"),
    ("GetCastMethodDelegate", "TypeExtensions"),
    ("InheritsFrom", "TypeExtensions"),
    ("ImplementsOpenGenericInterface", "TypeExtensions"),
    ("ImplementsOpenGenericClass", "TypeExtensions"),
    ("GetArgumentsOfInheritedOpenGenericInterface", "TypeExtensions"),
    ("IsDefined", "MemberInfoExtensions"),
    ("GetAttribute", "MemberInfoExtensions"),
    ("SafeIsUnityNull", "UnityExtensions"),
];

static FILE_ENTRY_RE: LazyLock<FancyRegex> =
    LazyLock::new(|| crate::lib_helpers::compile_fancy(r"(?ms)^//== FILE ([^\n]+)\n(.*?)(?=^//== FILE |\z)").unwrap());
static USING_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?m)^//== USING ([^\n]+)\n").unwrap());
static ITEM_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?s)^//== (METHOD|TYPE) ([^\n]+)\n(.*)$").unwrap());
static NEEDS_UNSAFE_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\bfixed\s*\(|\w\*[\s)]|\*\(\(?\w+\*|&\w+\b[^&]").unwrap());
static YIELD_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\byield\b").unwrap());
static UNSAFE_KW_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\bunsafe\b").unwrap());
static MOD_PREFIX_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(\s*(?:(?:public|private|internal|protected|static|override|virtual|sealed|new|abstract|extern)\s+)*)")
        .unwrap()
});
static ADD_USING_RE: LazyLock<FancyRegex> =
    LazyLock::new(|| crate::lib_helpers::compile_fancy(r"(?m)^(using [^\n]+;\n)(?!using )").unwrap());
static CG_TYPE_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?m)^[ \t]*(?:(?:private|internal|public|sealed|static)\s+)*(?:class|struct)\s+(CG_\w+)")
        .unwrap()
});

/// Disambiguate types and extension methods shared between `Sirenix.Serialization.Utilities`
/// and `Sirenix.Utilities` (exact port of `_sirenix_tables.disambiguate`).
pub fn disambiguate(mut body: String) -> String {
    for t in SHARED_TYPES {
        let pat = format!(r"(?<![\w.]){t}\b(?=\s*[<\s(.;,)\[])");
        let re = crate::lib_helpers::compile_fancy(&pat).unwrap();
        body = re
            .replace_all(&body, format!("{SSU}{t}").as_str())
            .into_owned();
    }
    for (ext, cls) in SHARED_EXT {
        let pat = format!(r"((?:\w+\.)*\w+(?:\(\))?)\.{ext}\(\)");
        let re = Regex::new(&pat).unwrap();
        body = re
            .replace_all(&body, |caps: &regex::Captures| {
                format!("{SSU}{cls}.{ext}({})", &caps[1])
            })
            .into_owned();
    }
    body
}

struct FileEntry {
    usings: Vec<String>,
    items: Vec<(String, String, String)>,
}

/// Apply a Sirenix body-replacement table (exact port of `_sirenix_tables.apply_table`).
/// Returns `(methods_replaced, files_touched, cg_types_removed)`.
pub fn apply_table(
    tree: &mut SourceTree,
    text: &str,
    tag: &str,
    label: &str,
) -> Result<(usize, usize, usize)> {
    let mut files: BTreeMap<String, FileEntry> = BTreeMap::new();
    let mut pos = 0usize;
    while let Ok(Some(m)) = FILE_ENTRY_RE.captures_from_pos(text, pos) {
        let full = m.get(0).unwrap();
        let f = m.get(1).unwrap().as_str().to_string();
        let rest_raw = m.get(2).unwrap().as_str();
        let usings: Vec<String> = USING_RE
            .captures_iter(rest_raw)
            .map(|c| c[1].to_string())
            .collect();
        let rest = USING_RE.replace_all(rest_raw, "").into_owned();
        let entry = files.entry(f).or_insert_with(|| FileEntry {
            usings: Vec::new(),
            items: Vec::new(),
        });
        entry.usings.extend(usings);
        if let Some(im) = ITEM_RE.captures(&rest) {
            entry
                .items
                .push((im[1].to_string(), im[2].to_string(), im[3].to_string()));
        }
        pos = full.end().max(pos + 1);
    }

    let mut n = 0usize;
    let mut removed = 0usize;
    let nfiles = files.len();

    for (f, d) in files {
        let mut s = tree
            .get(&f)
            .with_context(|| format!("{label}: missing file {f}"))?
            .to_string();

        for u in &d.usings {
            let needle = format!("using {u};");
            if !s.contains(&needle) {
                if let Ok(Some(m)) = ADD_USING_RE.find(&s) {
                    let insert = format!("{}{needle}\n", m.as_str());
                    s = format!("{}{insert}{}", &s[..m.start()], &s[m.end()..]);
                }
            }
        }

        let both = s.contains("using Sirenix.Serialization.Utilities;")
            && s.contains("using Sirenix.Utilities;");

        for (kind, rx, body_raw) in &d.items {
            if kind == "TYPE" {
                let re = crate::lib_helpers::compile_fancy(rx)?;
                let mut ms = Vec::new();
                let mut p = 0usize;
                while let Ok(Some(m)) = re.find_from_pos(&s, p) {
                    ms.push((m.start(), m.end()));
                    p = m.end().max(p + 1);
                }
                if ms.len() != 1 {
                    bail!("{label}: {f}: type {rx:?}: {} matches", ms.len());
                }
                let (mstart, mend) = ms[0];
                let mut st = s[..mstart].rfind('\n').map_or(0, |i| i + 1);
                while st > 0 {
                    let pe = st - 1;
                    let ps = s[..pe].rfind('\n').map_or(0, |i| i + 1);
                    if s[ps..pe].trim().starts_with('[') {
                        st = ps;
                    } else {
                        break;
                    }
                }
                let brace = s[mend..]
                    .find('{')
                    .map(|x| mend + x)
                    .with_context(|| format!("{label}: {f}: missing '{{' for type {rx:?}"))?;
                let end = block_end(&s, brace)?;
                let mut body = body_raw.clone();
                if both {
                    body = disambiguate(body);
                }
                let body_trimmed = body.trim_end_matches('\n');
                let tagged = match body_trimmed.find('\n') {
                    Some(nl) => format!("{} {tag}{}", &body_trimmed[..nl], &body_trimmed[nl..]),
                    None => format!("{body_trimmed} {tag}"),
                };
                s = format!("{}{tagged}{}", &s[..st], &s[end..]);
                n += 1;
                continue;
            }

            let mut body = body_raw.clone();
            if both {
                body = disambiguate(body);
            }
            let mut lines: Vec<String> = body
                .trim_end_matches('\n')
                .split('\n')
                .map(str::to_string)
                .collect();
            let rest_joined = if lines.len() > 1 {
                lines[1..].join("\n")
            } else {
                String::new()
            };
            let needs_unsafe =
                NEEDS_UNSAFE_RE.is_match(&rest_joined) && !YIELD_RE.is_match(&body);
            for line in &mut lines {
                let tr = line.trim();
                if !tr.is_empty() && !tr.starts_with('[') {
                    if needs_unsafe && !UNSAFE_KW_RE.is_match(line) {
                        *line = MOD_PREFIX_RE.replace(line, "${1}unsafe ").into_owned();
                    }
                    line.push(' ');
                    line.push_str(tag);
                    break;
                }
            }
            s = replace_method(&s, rx, &lines.join("\n"))
                .with_context(|| format!("{label}: {f}"))?;
            n += 1;
        }

        loop {
            let mut dropped = false;
            let cgs: Vec<(String, String)> = CG_TYPE_RE
                .captures_iter(&s)
                .map(|c| (c[0].trim().to_string(), c[1].to_string()))
                .collect();
            for (decl, cg) in cgs {
                if let Ok(without) = remove_type(&s, &decl) {
                    let use_re = Regex::new(&format!(r"\b{}\b", regex::escape(&cg))).unwrap();
                    if !use_re.is_match(&without) {
                        s = without;
                        dropped = true;
                        removed += 1;
                        break;
                    }
                }
            }
            if !dropped {
                break;
            }
        }

        tree.set(f, s);
    }

    Ok((n, nfiles, removed))
}
