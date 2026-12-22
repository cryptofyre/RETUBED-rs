use crate::lib_helpers::{block_end, read_text_lf, write_report};
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::Result;
use regex::Regex;
use std::collections::BTreeSet;
use std::sync::LazyLock;

const STUDIO: &[&str] = &[
    "Footlong",
    "FootlongAI",
    "Footlong.Ballistics",
    "Footlong.Content.Definitions",
    "Footlong.Content.System",
    "Footlong.Damage",
    "Footlong.Save",
    "Footlong.Platforms.Meta",
    "Assembly-CSharp",
];

const MODS: &str = r"(?:public|private|protected|internal|static|readonly|override|virtual|abstract|sealed|unsafe|extern|new|const|volatile|async|partial|ref|fixed)";

static TYPEDECL: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\b(?:class|struct|interface|enum|record)\s+(\w+)").unwrap());
static UPPER_IDENT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\b([A-Z]\w*)\b").unwrap());

fn type_spans(s: &str, name: &str) -> Vec<(usize, usize, String)> {
    let mut out = Vec::new();
    for m in TYPEDECL.captures_iter(s) {
        if &m[1] != name {
            continue;
        }
        let m0 = m.get(0).unwrap();
        let ls = s[..m0.start()].rfind('\n').map_or(0, |i| i + 1);
        let le = s[m0.start()..].find('\n').map_or(s.len(), |d| m0.start() + d);
        let line = &s[ls..le];
        if line.trim_start().starts_with("//") {
            continue;
        }
        let ind_len = line.len() - line.trim_start_matches('\t').len();
        let ind = format!("{}\t", &line[..ind_len]);
        if let Some(rel_b) = s[m0.end()..].find('{') {
            let o = m0.end() + rel_b;
            if let Ok(z) = block_end(s, o) {
                out.push((o, z, ind));
            }
        }
    }
    out
}

fn widen_in(s: &str, o: usize, z: usize, ind: &str, member: &str) -> (String, Option<bool>) {
    let body = &s[o..z];
    let pat = format!(
        r"(?m)^({ind})(?![ \t])((?:\[[^\n]*\]\s*)*)((?:{MODS} +)*)([^\s;=(){{}}][^\n;=(){{}}]*? ){}\b(\s*(?:[;={{(<\[:]|$))",
        regex::escape(member)
    );
    let Ok(re) = crate::lib_helpers::compile_fancy(&pat) else {
        return (s.to_string(), None);
    };
    for m in re.captures_iter(body).flatten() {
        let g1 = m.get(1).map_or("", |x| x.as_str());
        let g2 = m.get(2).map_or("", |x| x.as_str());
        let g3 = m.get(3).map_or("", |x| x.as_str());
        let g4 = m.get(4).map_or("", |x| x.as_str());
        let g5 = m.get(5).map_or("", |x| x.as_str());
        let mut mods: Vec<&str> = g3.split_whitespace().collect();
        let decl_type = g4.trim();
        if decl_type.starts_with("return ")
            || decl_type.starts_with("if ")
            || decl_type.starts_with("else")
        {
            continue;
        }
        if mods.contains(&"public") || mods.contains(&"internal") {
            return (s.to_string(), Some(false));
        }
        if mods.contains(&"private") {
            for item in &mut mods {
                if *item == "private" {
                    *item = "internal";
                }
            }
        } else if mods.contains(&"protected") {
            let mut next = vec!["protected", "internal"];
            for item in mods {
                if item != "protected" {
                    next.push(item);
                }
            }
            mods = next;
        } else {
            mods.insert(0, "internal");
        }
        let new_decl = format!("{g1}{g2}{} {g4}{member}{g5}", mods.join(" "));
        let m0 = m.get(0).unwrap();
        let a = o + m0.start();
        let b = o + m0.end();
        let mut out = format!("{}{new_decl}{}", &s[..a], &s[b..]);
        let used_types: BTreeSet<String> = UPPER_IDENT
            .captures_iter(g4)
            .map(|c| c[1].to_string())
            .collect();
        for t in used_types {
            let tre = Regex::new(&format!(
                r"(?m)^([ \t]*)(?:private )?((?:sealed |static |abstract |readonly |unsafe |partial )*(?:class|struct|enum|interface) {}\b)",
                regex::escape(&t)
            ))
            .unwrap();
            out = tre.replace_all(&out, "${1}internal ${2}").into_owned();
        }
        return (out, Some(true));
    }
    (s.to_string(), None)
}

pub fn run(tree: &mut SourceTree, ctx: &NativeCtx<'_>) -> Result<(i32, String)> {
    let members_txt = read_text_lf(&ctx.patches_dir.join("027_members.txt"))?;
    let members: Vec<String> = members_txt
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(String::from)
        .collect();

    let paths = tree.cs_paths();
    let mut done = 0usize;
    let mut missing = Vec::new();

    for spec in &members {
        let parts: Vec<&str> = spec.split('.').collect();
        if parts.len() < 2 {
            missing.push(spec.clone());
            continue;
        }
        let tname = parts[parts.len() - 2];
        let member = parts[parts.len() - 1];
        let mut hit = false;

        for rel in &paths {
            let Some(orig) = tree.get(rel) else {
                continue;
            };
            if !orig.contains(tname) {
                continue;
            }
            let mut s = orig.to_string();
            let spans = type_spans(&s, tname);
            let mut changed_file = false;
            for (o, z, ind) in spans.into_iter().rev() {
                let (s2, ch) = widen_in(&s, o, z, &ind, member);
                if let Some(did_change) = ch {
                    hit = true;
                    if did_change {
                        s = s2;
                        changed_file = true;
                        done += 1;
                    }
                }
            }
            if changed_file {
                tree.set(rel.clone(), s);
            }
        }
        if !hit {
            missing.push(spec.clone());
        }
    }

    let ivt_header = "// Port-added (port/REPAIRS.md #027): IL2CPP inlined accessors across the studio assemblies, so the recovered\n\
// code reads members of other studio assemblies directly.\n\
using System.Runtime.CompilerServices;\n\n";
    for &asm in STUDIO {
        if !tree.has_assembly(asm) {
            continue;
        }
        let mut body = ivt_header.to_string();
        for &other in STUDIO {
            if other != asm {
                body.push_str(&format!("[assembly: InternalsVisibleTo(\"{other}\")]\n"));
            }
        }
        tree.set(format!("{asm}/Port.InternalsVisibleTo.cs"), body);
    }

    let mut report = missing.join("\n");
    report.push('\n');
    write_report(ctx, "027_missing.txt", &report)?;

    Ok((
        0,
        format!(
            "027: widened {done} member declarations, not found {} (-> 027_missing.txt), IVT files written\n",
            missing.len()
        ),
    ))
}
