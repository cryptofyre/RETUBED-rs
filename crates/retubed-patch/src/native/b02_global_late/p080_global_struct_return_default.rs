use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::Result;
use fancy_regex::Regex as FancyRegex;
use regex::Regex;
use std::sync::LazyLock;

static PAT: LazyLock<FancyRegex> = LazyLock::new(|| {
    crate::lib_helpers::compile_fancy(
        r"(?m)^(?<ind>\t+)(?<type>\([^;\n=]*\)|[A-Za-z_][\w.]*(?:<[^;\n=]*>)?) (?<var>\w+) = (?<expr>[^;\n]*);\n\k<ind>return default;",
    )
    .unwrap()
});
static PAT2: LazyLock<FancyRegex> = LazyLock::new(|| {
    crate::lib_helpers::compile_fancy(r"(?m)^(?<ind>\t+)(?<var>\w+) = (?<expr>[^;\n]*);\n\k<ind>return default;")
        .unwrap()
});
static HDR: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?m)^\t+(?:(?:public|private|protected|internal|static|readonly|unsafe|override|virtual|new|extern|implicit|explicit)\s+)*(?:operator\s+(?P<opret>[\w.]+(?:<[^()]*>)?)|(?P<ret>\([^()\n]*\)|[\w.<>,\[\] ]+?)\s+(?:\w+|operator\s*\S+)(?:<[^>()]*>)?)\([^)]*\)\s*$",
    )
    .unwrap()
});
static PROP: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?m)^\t+(?:(?:public|private|protected|internal|static|readonly|unsafe|override|virtual|new)\s+)*(?P<ret>[\w.<>,\[\] ]+?)\s+\w+\s*\n\t+\{\n\t+get\s*\n",
    )
    .unwrap()
});
static LAMBDA: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?m)=>\s*\n\t+\{\n").unwrap());

fn ret_type(s: &str, pos: usize) -> Option<String> {
    let prefix = &s[..pos];
    let mut best_start: Option<usize> = None;
    let mut best_ret: Option<String> = None;

    for m in HDR.captures_iter(prefix) {
        let st = m.get(0).unwrap().start();
        if best_start.map_or(true, |b| st > b) {
            best_start = Some(st);
            let r = m
                .name("opret")
                .or_else(|| m.name("ret"))
                .map(|g| g.as_str().trim().to_string());
            best_ret = r;
        }
    }
    for m in PROP.captures_iter(prefix) {
        let st = m.get(0).unwrap().start();
        if best_start.map_or(true, |b| st > b) {
            best_start = Some(st);
            best_ret = Some(m["ret"].trim().to_string());
        }
    }
    for m in LAMBDA.find_iter(prefix) {
        let st = m.start();
        if best_start.map_or(true, |b| st > b) {
            best_start = Some(st);
            best_ret = Some("*".to_string());
        }
    }
    best_ret
}

pub fn run(tree: &mut SourceTree, _ctx: &NativeCtx<'_>) -> Result<(i32, String)> {
    let results = tree.par_transform_cs(|rel, s| {
        if !s.contains("return default;") {
            return (None, (0usize, 0usize, Vec::new()));
        }
        let mut out = String::new();
        let mut last = 0usize;
        let mut pos = 0usize;
        let mut k = 0usize;
        let mut skipped = Vec::new();

        while let Ok(Some(m)) = PAT.captures_from_pos(s, pos) {
            let full = m.get(0).unwrap();
            let ty = m.name("type").unwrap().as_str();
            let rt = ret_type(s, full.start());
            let matches_rt = rt
                .as_deref()
                .is_some_and(|r| r == "*" || r.replace(' ', "") == ty.replace(' ', ""));
            if !matches_rt {
                let ty_short: String = ty.chars().take(40).collect();
                let rt_disp = rt.as_deref().unwrap_or("None");
                skipped.push(format!("{rel}: {ty_short} vs {rt_disp}"));
            } else {
                let ind = m.name("ind").unwrap().as_str();
                let var = m.name("var").unwrap().as_str();
                let expr = m.name("expr").unwrap().as_str();
                out.push_str(&s[last..full.start()]);
                out.push_str(&format!(
                    "{ind}{ty} {var} = {expr};\n{ind}return {var}; // REPAIRED (port/REPAIRS.md #080): the struct result (was return default)"
                ));
                last = full.end();
                k += 1;
            }
            pos = full.end();
        }
        let s1 = if k > 0 {
            out.push_str(&s[last..]);
            out
        } else {
            s.to_string()
        };

        let mut out2 = String::new();
        let mut last2 = 0usize;
        let mut pos2 = 0usize;
        let mut k2 = 0usize;
        while let Ok(Some(m)) = PAT2.captures_from_pos(&s1, pos2) {
            let full = m.get(0).unwrap();
            let var = m.name("var").unwrap().as_str();
            let rt = ret_type(&s1, full.start());
            let hdr_start = s1[..full.start()].rfind("\n\t\t{\n").unwrap_or(0);
            let decl_re = Regex::new(&format!(
                r"(?P<type>\([^;\n=]*\)|[A-Za-z_][\w.]*(?:<[^;\n=]*>)?) {} = ",
                regex::escape(var)
            ))
            .unwrap();
            let decl = decl_re.captures(&s1[hdr_start..full.start()]);
            let ok = match (rt.as_deref(), decl) {
                (Some(r), Some(dc)) if r != "*" => {
                    dc["type"].replace(' ', "") == r.replace(' ', "")
                }
                _ => false,
            };
            if ok {
                let ind = m.name("ind").unwrap().as_str();
                let expr = m.name("expr").unwrap().as_str();
                out2.push_str(&s1[last2..full.start()]);
                out2.push_str(&format!(
                    "{ind}{var} = {expr};\n{ind}return {var}; // REPAIRED (port/REPAIRS.md #080): the struct result (was return default)"
                ));
                last2 = full.end();
                k2 += 1;
            }
            pos2 = full.end();
        }
        let final_s = if k2 > 0 {
            out2.push_str(&s1[last2..]);
            out2
        } else {
            s1
        };

        let tot_k = k + k2;
        if tot_k > 0 {
            (Some(final_s), (tot_k, 1usize, skipped))
        } else {
            (None, (0usize, 0usize, skipped))
        }
    });

    let mut n = 0usize;
    let mut files = 0usize;
    let mut skipped = Vec::new();
    for (_, (k, f, sk)) in results {
        n += k;
        files += f;
        skipped.extend(sk);
    }

    let extra = if skipped.is_empty() {
        String::new()
    } else {
        format!("; skipped {}: {}", skipped.len(), skipped.join("; "))
    };
    Ok((
        0,
        format!("080: struct results returned {n} in {files} files{extra}\n"),
    ))
}
