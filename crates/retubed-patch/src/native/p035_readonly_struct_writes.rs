use super::{diag_rel_path, NativeCtx};
use crate::lib_helpers::block_end;
use crate::vfs::SourceTree;
use anyhow::Result;
use regex::Regex;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::LazyLock;

const TAG: &str = "REPAIRED (port/REPAIRS.md #035)";
const CODES: &[&str] = &["CS0191", "CS1648", "CS192"];

static RO_DECL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\breadonly struct (\w+)").unwrap());
static RO_FIELD: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?m)^\t+(?:public|internal|private) readonly ([\w.<>\[\]]+) (\w+);").unwrap());
static ASSIGN_STMT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(?:this\.)?(\w+) = (\w+);$").unwrap());
static STORE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(?P<ind>[ \t]*)(?:(?P<raw>global::Footlong\.PortCompat\.PortRaw_\w+)\.Of\(ref (?P<v1>[\w@]+)\.(?P<f1>\w+)\)\.(?P<s1>\w+)|(?P<v>[\w@]+)\.(?P<f>\w+)(?:\.(?P<s>\w+))?) = (?P<e>.+);\s*(?://.*)?$").unwrap()
});

fn norm(n: &str) -> String {
    n.to_lowercase().replace('_', "")
}

struct StructInfo {
    order: Vec<String>,
    types: HashMap<String, String>,
}

fn readonly_structs(tree: &SourceTree) -> HashMap<String, StructInfo> {
    let mut out = HashMap::new();
    for rel in tree.cs_paths() {
        let Some(s) = tree.get(&rel) else { continue };
        if !s.contains("readonly struct ") {
            continue;
        }
        for m in RO_DECL.captures_iter(s) {
            let name = &m[1];
            let m0 = m.get(0).unwrap();
            let Some(rel_b) = s[m0.end()..].find('{') else {
                continue;
            };
            let o = m0.end() + rel_b;
            let Ok(z) = block_end(s, o) else {
                continue;
            };
            let body = &s[o..z];
            let fields: Vec<(String, String)> = RO_FIELD
                .captures_iter(body)
                .map(|c| (c[1].to_string(), c[2].to_string()))
                .collect();
            if fields.is_empty() {
                continue;
            }
            let fnames: BTreeSet<&str> = fields.iter().map(|(_, n)| n.as_str()).collect();
            let ctor_re = Regex::new(&format!(r"public {}\(([^)]*)\)\s*\{{", regex::escape(name))).unwrap();
            let mut best: Option<Vec<String>> = None;
            for cm in ctor_re.captures_iter(body) {
                let params: Vec<String> = cm[1]
                    .split(',')
                    .map(str::trim)
                    .filter(|p| !p.is_empty())
                    .filter_map(|p| p.split_whitespace().last().map(str::to_string))
                    .collect();
                if params.len() != fnames.len() {
                    continue;
                }
                let cm0 = cm.get(0).unwrap();
                let Ok(cz) = block_end(body, cm0.end() - 1) else {
                    continue;
                };
                let cb = &body[cm0.end()..cz - 1];
                let stmts: Vec<&str> = cb.split('\n').map(str::trim).filter(|l| !l.is_empty()).collect();
                let mut pairs: HashMap<String, String> = HashMap::new();
                let mut ok = true;
                for st in stmts {
                    let Some(mm) = ASSIGN_STMT.captures(st) else {
                        ok = false;
                        break;
                    };
                    let lhs = &mm[1];
                    let rhs = &mm[2];
                    if !fnames.contains(lhs) || !params.iter().any(|p| p == rhs) {
                        ok = false;
                        break;
                    }
                    pairs.insert(lhs.to_string(), rhs.to_string());
                }
                if ok
                    && pairs.len() == fnames.len()
                    && pairs.iter().all(|(f, p)| norm(f) == norm(p))
                {
                    best = Some(
                        params
                            .iter()
                            .filter_map(|prm| {
                                pairs
                                    .iter()
                                    .find(|(_, p)| *p == prm)
                                    .map(|(f, _)| f.clone())
                            })
                            .collect(),
                    );
                }
            }
            if let Some(order) = best {
                let types = fields.into_iter().map(|(t, n)| (n, t)).collect();
                out.insert(name.to_string(), StructInfo { order, types });
            }
        }
    }
    out
}

pub fn run(tree: &mut SourceTree, ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let Some(gate) = ctx.gate.as_deref_mut() else {
        return Ok((0, "035: SKIPPED - needs unity/PortT3\n".into()));
    };
    let types = readonly_structs(tree);
    let mut total = 0usize;
    let mut log = String::new();

    for rnd in 0..3 {
        let mut by_file: BTreeMap<String, BTreeSet<usize>> = BTreeMap::new();
        for (_asm, _rc, errs, _fb) in gate.run_pass(tree, "port035_gate")? {
            for (fnm, ln, _col, code, _msg) in errs {
                if code == "CS0191" || code == "CS1648" || code == "CS0192" {
                    if let Some(rel) = diag_rel_path(tree, &fnm) {
                        by_file.entry(rel).or_default().insert(ln);
                    }
                }
            }
        }
        let _ = CODES;
        let mut changed = 0usize;
        for (rel, lns) in by_file {
            let Some(orig) = tree.get(&rel).map(str::to_string) else {
                continue;
            };
            let mut lines: Vec<String> = orig.split('\n').map(str::to_string).collect();
            let mut done_runs: BTreeSet<(usize, usize)> = BTreeSet::new();
            let mut sorted_lns: Vec<usize> = lns.into_iter().collect();
            sorted_lns.sort_by(|a, b| b.cmp(a));
            for ln in sorted_lns {
                if ln == 0 {
                    continue;
                }
                let i = ln - 1;
                if i >= lines.len() {
                    continue;
                }
                let Some(m) = STORE.captures(&lines[i]) else {
                    continue;
                };
                let var = m
                    .name("v")
                    .or_else(|| m.name("v1"))
                    .unwrap()
                    .as_str()
                    .to_string();
                let mut a = i;
                while a > 0 {
                    let prev_var = STORE
                        .captures(&lines[a - 1])
                        .and_then(|c| c.name("v").or_else(|| c.name("v1")).map(|x| x.as_str()));
                    if prev_var == Some(var.as_str()) {
                        a -= 1;
                    } else {
                        break;
                    }
                }
                let mut z = i;
                while z + 1 < lines.len() {
                    let next_var = STORE
                        .captures(&lines[z + 1])
                        .and_then(|c| c.name("v").or_else(|| c.name("v1")).map(|x| x.as_str()));
                    if next_var == Some(var.as_str()) {
                        z += 1;
                    } else {
                        break;
                    }
                }
                if !done_runs.insert((a, z)) {
                    continue;
                }
                let stores: Vec<_> = (a..=z).filter_map(|k| STORE.captures(&lines[k])).collect();
                let store_fields: BTreeSet<String> = stores
                    .iter()
                    .map(|x| {
                        x.name("f")
                            .or_else(|| x.name("f1"))
                            .unwrap()
                            .as_str()
                            .to_string()
                    })
                    .collect();
                let cands: Vec<(&String, &StructInfo)> = types
                    .iter()
                    .filter(|(_, d)| {
                        let ds: BTreeSet<&String> = d.order.iter().collect();
                        store_fields.iter().all(|f| ds.contains(f))
                    })
                    .collect();
                if cands.len() != 1 {
                    continue;
                }
                let (tname, tinfo) = cands[0];
                let ind = stores[0].name("ind").unwrap().as_str();
                let mut pre: Vec<String> = Vec::new();
                let mut args: HashMap<String, String> = HashMap::new();
                let mut temps: HashMap<String, String> = HashMap::new();
                for x in &stores {
                    let f = x
                        .name("f")
                        .or_else(|| x.name("f1"))
                        .unwrap()
                        .as_str()
                        .to_string();
                    let sub = x.name("s").or_else(|| x.name("s1")).map(|m| m.as_str());
                    let e = x.name("e").unwrap().as_str().to_string();
                    if let Some(sb) = sub {
                        let t = temps
                            .entry(f.clone())
                            .or_insert_with(|| format!("{var}__{f}"))
                            .clone();
                        let ft = &tinfo.types[&f];
                        let already = pre.iter().any(|p| {
                            p.starts_with(&format!("{ft} ")) && p.split(' ').nth(1) == Some(&t)
                        });
                        if !already {
                            pre.push(format!("{ft} {t} = {var}.{f};"));
                        }
                        if let Some(raw) = x.name("raw") {
                            pre.push(format!("{}.Of(ref {t}).{sb} = {e};", raw.as_str()));
                        } else {
                            pre.push(format!("{t}.{sb} = {e};"));
                        }
                    } else {
                        args.insert(f, e);
                    }
                }
                for (f, t) in &temps {
                    args.insert(f.clone(), t.clone());
                }
                let call_args: Vec<String> = tinfo
                    .order
                    .iter()
                    .map(|f| {
                        args.get(f)
                            .cloned()
                            .unwrap_or_else(|| format!("{var}.{f}"))
                    })
                    .collect();
                let call = format!(
                    "{var} = new {tname}({}); // {TAG}: inlined constructor",
                    call_args.join(", ")
                );
                let mut replacement: Vec<String> =
                    pre.into_iter().map(|p| format!("{ind}{p}")).collect();
                replacement.push(format!("{ind}{call}"));
                lines.splice(a..=z, replacement);
                changed += 1;
            }
            tree.set(rel, lines.join("\n"));
        }
        total += changed;
        log.push_str(&format!("035: round {}: {changed}\n", rnd + 1));
        if changed == 0 {
            break;
        }
    }
    log.push_str(&format!(
        "035: readonly struct field-wise stores folded into constructors {total}\n"
    ));
    Ok((0, log))
}
