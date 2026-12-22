use crate::lib_helpers::block_end;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::Result;
use fancy_regex::Regex as FancyRegex;
use regex::Regex;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::LazyLock;

static DECL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?m)^(?P<attrs>(?:[ \t]*\[[^\n]*\]\n)*)(?P<ind>[ \t]*)(?P<mods>(?:(?:public|internal|private|protected|sealed|unsafe|abstract|static)\s+)*)(?P<kind>struct|class)\s+(?P<name>\w+)(?P<gen><[^>\n]*>)?\s*:\s*(?P<bases>[^\n{]+)",
    )
    .unwrap()
});
static CODEGEN: LazyLock<FancyRegex> = LazyLock::new(|| {
    crate::lib_helpers::compile_fancy(
        r"(?m)^(?<ind>[ \t]*)(?:\[[^\n]*\]\n\k<ind>)*(?:internal|public|private)(?:\s+(?:unsafe|static))+\s+void\s+__codegen__\w+\([^\n]*\)\n\k<ind>\{",
    )
    .unwrap()
});
static COMP_GEN_ATTR: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?m)^[ \t]*\[CompilerGenerated\]\n").unwrap());

fn short_type(t: &str) -> &str {
    let no_gen = t.split('<').next().unwrap_or(t);
    no_gen.rsplit('.').next().unwrap_or(no_gen)
}

fn ancestors(bases: &HashMap<String, BTreeSet<String>>, c: &str) -> HashSet<String> {
    let mut seen = HashSet::new();
    let mut todo = vec![c.to_string()];
    while let Some(cur) = todo.pop() {
        if let Some(bs) = bases.get(&cur) {
            for b in bs {
                if seen.insert(b.clone()) {
                    todo.push(b.clone());
                }
            }
        }
    }
    seen
}

fn is_system(bases: &HashMap<String, BTreeSet<String>>, name: &str, kind: &str) -> bool {
    let a = ancestors(bases, name);
    if kind == "struct" {
        a.contains("ISystem")
    } else {
        a.contains("SystemBase")
            || a.contains("ComponentSystemGroup")
            || a.contains("EntityCommandBufferSystem")
            || a.contains("ComponentSystemBase")
    }
}

pub fn run(tree: &mut SourceTree, _ctx: &NativeCtx<'_>) -> Result<(i32, String)> {
    let mut bases: HashMap<String, BTreeSet<String>> = HashMap::new();
    for (_, s) in tree.iter() {
        for m in DECL.captures_iter(s) {
            let entry = bases.entry(m["name"].to_string()).or_default();
            for b in m["bases"].split(',') {
                entry.insert(short_type(b.trim()).to_string());
            }
        }
    }

    let results = tree.par_transform_cs(|_, orig| {
        if orig.contains("REPAIRED (port/REPAIRS.md #021)") {
            return (None, (0usize, 0usize, 0usize, 0usize));
        }
        let mut s = orig.to_string();
        let mut systems = 0usize;
        let mut codegen_removed = 0usize;
        let mut oncreate_added = 0usize;
        let mut oncreate_hooked = 0usize;

        let matches: Vec<_> = DECL
            .captures_iter(orig)
            .map(|m| {
                let m0 = m.get(0).unwrap();
                (
                    m0.start(),
                    m0.end(),
                    m.name("attrs").map_or("", |x| x.as_str()).to_string(),
                    m.name("ind").map_or("", |x| x.as_str()).to_string(),
                    m.name("mods").map_or("", |x| x.as_str()).to_string(),
                    m["kind"].to_string(),
                    m["name"].to_string(),
                    m.name("gen").map_or("", |x| x.as_str()).to_string(),
                    m["bases"].to_string(),
                )
            })
            .collect();

        for (a, me, attrs_raw, m_ind, mods_raw, kind, name, gen, bases_raw) in
            matches.into_iter().rev()
        {
            if !is_system(&bases, &name, &kind) {
                continue;
            }
            let Some(rel_b) = s[me..].find('{') else {
                continue;
            };
            let open_b = me + rel_b;
            let Ok(z) = block_end(&s, open_b) else {
                continue;
            };
            systems += 1;
            let mut body = s[open_b..z].to_string();
            let ind = format!("{m_ind}\t");

            // 1) remove __codegen__* trampolines
            while let Ok(Some(c)) = CODEGEN.find(&body) {
                let Ok(mut ce) = block_end(&body, c.end() - 1) else {
                    break;
                };
                while ce < body.len() && matches!(body.as_bytes()[ce], b' ' | b'\t') {
                    ce += 1;
                }
                if body[ce..].starts_with('\n') {
                    ce += 1;
                }
                body.replace_range(c.start()..ce, "");
                codegen_removed += 1;
            }

            // 2) OnCreateForCompiler -> __PortOnCreateForCompiler, called from OnCreate
            let is_struct = kind == "struct";
            let ocfc = if is_struct {
                Regex::new(r"public void OnCreateForCompiler\(ref SystemState state\)").unwrap()
            } else {
                Regex::new(r"protected override void OnCreateForCompiler\(\)").unwrap()
            };
            if ocfc.is_match(&body) {
                let rep = if is_struct {
                    "private void __PortOnCreateForCompiler(ref SystemState state)"
                } else {
                    "private void __PortOnCreateForCompiler()"
                };
                body = ocfc.replace_all(&body, rep).into_owned();
                body = body.replace(&format!("{ind}\tbase.OnCreateForCompiler();\n"), "");
                let call = if is_struct {
                    "__PortOnCreateForCompiler(ref state);"
                } else {
                    "__PortOnCreateForCompiler();"
                };
                let note =
                    " // REPAIRED (port/REPAIRS.md #021): recovered generator set-up, was OnCreateForCompiler";
                let ei = regex::escape(&ind);
                let oc_pat = if is_struct {
                    format!(
                        r"(?m)^{ei}(?:\[[^\n]*\]\n{ei})*(?:public|private)(?: unsafe)? void OnCreate\(ref SystemState state\)\n\t*\{{"
                    )
                } else {
                    format!(
                        r"(?m)^{ei}(?:\[[^\n]*\]\n{ei})*protected(?: unsafe)? override void OnCreate\(\)\n\t*\{{"
                    )
                };
                let oc_re = Regex::new(&oc_pat).unwrap();
                if let Some(oc) = oc_re.find(&body) {
                    let ins = format!("\n{ind}\t{call}{note}");
                    body.insert_str(oc.end(), &ins);
                    oncreate_hooked += 1;
                } else {
                    let sig = if is_struct {
                        "public void OnCreate(ref SystemState state)"
                    } else {
                        "protected override void OnCreate()"
                    };
                    let ins = format!("\n{ind}{sig}\n{ind}{{\n{ind}\t{call}{note}\n{ind}}}\n");
                    body.insert_str(1, &ins);
                    oncreate_added += 1;
                }
            }

            // 3) declaration: partial, no [CompilerGenerated], no ISystemCompilerGenerated
            let attrs = COMP_GEN_ATTR.replace_all(&attrs_raw, "").into_owned();
            let bl: Vec<&str> = bases_raw
                .split(',')
                .map(str::trim)
                .filter(|b| *b != "ISystemCompilerGenerated")
                .collect();
            let mods = if mods_raw.contains("partial") {
                mods_raw
            } else {
                format!("{mods_raw}partial ")
            };
            let decl = format!("{attrs}{m_ind}{mods}{kind} {name}{gen} : {}\n", bl.join(", "));
            s = format!("{}{decl}{m_ind}{body}{}", &s[..a], &s[z..]);
        }

        let changed = (s != orig).then_some(s);
        (changed, (systems, codegen_removed, oncreate_added, oncreate_hooked))
    });

    let (mut sys_n, mut cg, mut added, mut hooked) = (0, 0, 0, 0);
    for (_, (a, b, c, d)) in results {
        sys_n += a;
        cg += b;
        added += c;
        hooked += d;
    }
    Ok((
        0,
        format!(
            "021: {{'systems': {sys_n}, 'codegen_removed': {cg}, 'oncreate_added': {added}, 'oncreate_hooked': {hooked}}}\n"
        ),
    ))
}
