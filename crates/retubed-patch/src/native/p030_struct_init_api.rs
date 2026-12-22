use super::{col_idx, diag_rel_path, NativeCtx};
use crate::vfs::SourceTree;
use anyhow::Result;
use fancy_regex::Regex as FancyRegex;
use regex::Regex;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;

static INIT: LazyLock<FancyRegex> = LazyLock::new(|| {
    crate::lib_helpers::compile_fancy(
        r"(?m)^(?P<ind>[ \t]*)this = new [\w.<>, ]+\n(?P=ind)\{\n(?P<body>(?:(?P=ind)\t[^\n]*\n)+?)(?P=ind)\};\n",
    )
    .unwrap()
});
static PAIR: LazyLock<FancyRegex> = LazyLock::new(|| {
    crate::lib_helpers::compile_fancy(
        r"(?m)^(?P<ind>[ \t]*)(?P<r>[\w.@]+)\.Item1 = (?P<q>[\w.@]+)\.Item1;[^\n]*\n(?P=ind)(?P=r)\.Item2 = (?P=q)\.Item2;[^\n]*\n",
    )
    .unwrap()
});
static ASSIGN_ITEM: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\w+ = .+$").unwrap());
static PHYS_SCENE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\.CG_physicsScene_k__BackingField\b").unwrap());
static TIME_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\.Time\b").unwrap());

pub fn run(tree: &mut SourceTree, ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let results = tree.par_transform_cs(|_rel, orig| {
        if !orig.contains("this = new ")
            && !orig.contains(".Item1 = ")
            && !orig.contains("CG_physicsScene_k__BackingField")
        {
            return (None, (0usize, 0usize, 0usize));
        }
        let mut s = orig.to_string();
        let mut ctor_init = 0usize;
        let mut item_pairs = 0usize;
        let mut phys = 0usize;

        if s.contains("this = new ") {
            let mut out = String::new();
            let mut last = 0usize;
            let mut pos = 0usize;
            while let Ok(Some(c)) = INIT.captures_from_pos(&s, pos) {
                let m = c.get(0).unwrap();
                let ind = c.name("ind").unwrap().as_str();
                let body = c.name("body").unwrap().as_str();
                let mut items = Vec::new();
                for line in body.split('\n') {
                    let t = line.trim().trim_end_matches(',');
                    if !t.is_empty() {
                        items.push(t);
                    }
                }
                if items.iter().all(|t| ASSIGN_ITEM.is_match(t)) {
                    out.push_str(&s[last..m.start()]);
                    for t in items {
                        out.push_str(&format!("{ind}this.{t};\n"));
                    }
                    last = m.end();
                    ctor_init += 1;
                }
                pos = m.end().max(pos + 1);
            }
            if ctor_init > 0 {
                out.push_str(&s[last..]);
                s = out;
            }
        }

        if s.contains(".Item1 = ") {
            let mut out = String::new();
            let mut last = 0usize;
            let mut pos = 0usize;
            while let Ok(Some(c)) = PAIR.captures_from_pos(&s, pos) {
                let m = c.get(0).unwrap();
                let ind = c.name("ind").unwrap().as_str();
                let r = c.name("r").unwrap().as_str();
                let q = c.name("q").unwrap().as_str();
                out.push_str(&s[last..m.start()]);
                out.push_str(&format!("{ind}{r} = {q};\n"));
                last = m.end();
                pos = m.end().max(pos + 1);
                item_pairs += 1;
            }
            if item_pairs > 0 {
                out.push_str(&s[last..]);
                s = out;
            }
        }

        if s.contains("CG_physicsScene_k__BackingField") {
            let next = PHYS_SCENE
                .replace_all(&s, |_: &regex::Captures<'_>| {
                    phys += 1;
                    ".physicsScene"
                })
                .into_owned();
            s = next;
        }

        if s != orig {
            (Some(s), (ctor_init, item_pairs, phys))
        } else {
            (None, (ctor_init, item_pairs, phys))
        }
    });

    let mut ctor_init = 0usize;
    let mut item_pairs = 0usize;
    let mut phys = 0usize;
    for (_, (a, b, c)) in results {
        ctor_init += a;
        item_pairs += b;
        phys += c;
    }

    let mut time_cnt = 0usize;
    if let Some(gate) = ctx.gate.as_deref_mut() {
        let mut sites: BTreeMap<String, BTreeSet<(usize, usize)>> = BTreeMap::new();
        for (_asm, _rc, errs, _fb) in gate.run_pass(tree, "port030_gate")? {
            for (fnm, ln, col, code, msg) in errs {
                if (code == "CS0619" || code == "CS8329") && msg.contains("'SystemState.Time'") {
                    if let Some(rel) = diag_rel_path(tree, &fnm) {
                        sites.entry(rel).or_default().insert((ln, col));
                    }
                }
            }
        }
        for (rel, pos_set) in sites {
            let Some(orig) = tree.get(&rel).map(str::to_string) else {
                continue;
            };
            let mut lines: Vec<String> = orig.split('\n').map(str::to_string).collect();
            let mut sorted: Vec<_> = pos_set.into_iter().collect();
            sorted.sort_by(|a, b| b.cmp(a));
            for (ln, col) in sorted {
                if ln == 0 || ln > lines.len() {
                    continue;
                }
                let line = &mut lines[ln - 1];
                let Some(start) = col_idx(line, col) else {
                    continue;
                };
                if let Some(m) = TIME_RE.find(&line[start..]) {
                    let ms = start + m.start();
                    let me = start + m.end();
                    let prev_start = ms.saturating_sub(15);
                    if &line[prev_start..ms] != ".WorldUnmanaged" {
                        line.replace_range(ms..me, ".WorldUnmanaged.Time");
                        time_cnt += 1;
                    }
                }
            }
            tree.set(rel, lines.join("\n"));
        }
    }

    Ok((
        0,
        format!(
            "030: {{'ctor_init': {ctor_init}, 'item_pairs': {item_pairs}, 'physicsScene': {phys}, 'time': {time_cnt}}}\n"
        ),
    ))
}
