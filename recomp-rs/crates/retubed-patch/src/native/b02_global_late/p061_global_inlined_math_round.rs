use super::fancy_subn;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::Result;
use fancy_regex::Regex as FancyRegex;
use regex::Regex;
use std::sync::LazyLock;

static PAT: LazyLock<FancyRegex> = LazyLock::new(|| {
    crate::lib_helpers::compile_fancy(
        r"(?<i>[ \t]*)double (?<a>num\d+) = (?<x0>[\w.]+);\n(?<mid>(?:[ \t]*[^\n;]*;\n)??)(?:\k<i>double (?<a2>num\d+) = \k<a>;\n)?\k<i>double (?<c>num\d+) = System\.Math\.Truncate\((?<t>num\d+)\);\n\k<i>(?<decl>[\w.<>\[\], ]+ )?(?<slot>[\w.]+) = \((?<T>[^()\n]+)\)\k<c>;\n\k<i>double (?<d>num\d+) = \(\(!double\.IsInfinity\(\k<t>\)\) \? \(\k<t> - \k<c>\) : \(0\.0 / \k<t>\)\);\n(?<decls>(?:\k<i>[\w.<>\[\], ]+ num\d+;\n|\k<i>[\w.<>\[\], ]+ \w+;\n)*)\k<i>if \(!\(0f? <= (?<x>[\w.]+)\)\)\n\k<i>\{\n\k<i>\tif \(\k<d> == -0\.5\)\n\k<i>\t\{\n(?:\k<i>\t\t[^\n]*\n)*?\k<i>\t\tgoto (?<lbl>IL_\w+);\n\k<i>\t\}\n\k<i>\t(?<r>num\d+) = (?<cast>\(float\))?System\.Math\.Ceiling\([^\n]*\);\n\k<i>\}\n\k<i>else\n\k<i>\{\n\k<i>\tif \(\k<d> == 0\.5\)\n\k<i>\t\{\n(?:\k<i>\t\t[^\n]*\n)*?\k<i>\t\tgoto \k<lbl>;\n\k<i>\t\}\n\k<i>\t\k<r> = (?:\(float\))?System\.Math\.Floor\([^\n]*\);\n\k<i>\}\n",
    )
    .unwrap()
});
static TIE: LazyLock<FancyRegex> = LazyLock::new(|| {
    crate::lib_helpers::compile_fancy(
        r"(?m)^(?<i>[ \t]*)(?<lbl>IL_\w+):\n(?<body>(?:\k<i>(?!IL_\w+:|goto |return)[^\n]*\n){1,6}?)\k<i>goto IL_\w+;\n",
    )
    .unwrap()
});
static DECL: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[ \t]*[\w.<>\[\], ]+ [\w@]+;$").unwrap());
static DECLINIT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(?P<i>[ \t]*)(?P<t>(?:float|double|int|long|uint|ulong)) (?P<v>[\w@]+) = ")
        .unwrap()
});

fn drop_ties(s: &str) -> (String, usize) {
    fancy_subn(&TIE, s, |m| {
        let body = m.name("body").unwrap().as_str();
        let lbl = m.name("lbl").unwrap().as_str();
        if !body.contains("BitConverter.Int64BitsToDouble((long)")
            || s.contains(&format!("goto {lbl};"))
        {
            return m.get(0).unwrap().as_str().to_string();
        }
        let mut keep = String::new();
        for l in body.split('\n') {
            if DECL.is_match(l) {
                keep.push_str(l);
                keep.push('\n');
            } else if let Some(d) = DECLINIT.captures(l) {
                keep.push_str(&format!("{}{} {};\n", &d["i"], &d["t"], &d["v"]));
            }
        }
        keep
    })
}

pub fn run(tree: &mut SourceTree, _ctx: &NativeCtx<'_>) -> Result<(i32, String)> {
    let results = tree.par_transform_cs(|_rel, s| {
        if !s.contains("System.Math.Truncate(") && !s.contains("Math.Round inlined") {
            return (None, (0usize, 0usize, 0usize));
        }
        let (mut t, k) = fancy_subn(&PAT, s, |m| {
            let ind = m.name("i").unwrap().as_str();
            let mut out = m.name("mid").map(|x| x.as_str()).unwrap_or("").to_string();
            if let Some(decl) = m.name("decl") {
                out.push_str(&format!(
                    "{ind}{}{} = default;\n",
                    decl.as_str(),
                    m.name("slot").unwrap().as_str()
                ));
            }
            out.push_str(m.name("decls").unwrap().as_str());
            let cast = m.name("cast").map(|x| x.as_str()).unwrap_or("");
            out.push_str(&format!(
                "{ind}{} = {cast}System.Math.Round((double){}); // REPAIRED (port/REPAIRS.md #061): Math.Round inlined (round half to even; the truncated value sat in a reused slot)\n",
                m.name("r").unwrap().as_str(),
                m.name("x0").unwrap().as_str()
            ));
            out
        });
        let mut k2 = 0usize;
        if t.contains("Math.Round inlined") {
            let (t2, c) = drop_ties(&t);
            t = t2;
            k2 = c;
        }
        if t != s {
            (Some(t), (k, 1usize, k2))
        } else {
            (None, (0usize, 0usize, 0usize))
        }
    });

    let mut n = 0usize;
    let mut files = 0usize;
    let mut ties = 0usize;
    for (_, (k, f, k2)) in results {
        n += k;
        files += f;
        ties += k2;
    }

    Ok((
        0,
        format!("061: inlined Math.Round -> call: {n} sites in {files} files; orphaned tie blocks visited: {ties}\n"),
    ))
}
