use crate::lib_helpers::{block_end, compile_fancy};
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::Result;
use fancy_regex::Regex as FancyRegex;
use regex::Regex;
use std::collections::HashSet;
use std::sync::LazyLock;

const WRAPPERS: &[&str] = &[
    "Awaitable",
    "ContentLoadRequestAwaiter",
    "IContentLoadRequest",
    "AsyncInstantiateOperation",
];

static SIG: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?m)^(?<ind>\t+)(?:\[[^\n]*\][ \t]*)*(?:(?:public|private|protected|internal|static|override|virtual|abstract|sealed|unsafe|extern|async|new)\s+)+[\w<>\[\],.? ]+?\s+\w+\s*(?:<[^<>\n]+>)?\s*\([^\n]*\)\s*(?:where [^\n]*)?\n(?<ind2>\t+)\{",
    )
    .unwrap()
});
static ID_CAST: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\((Awaitable<[\w.]+>|IContentLoadRequest<[\w.]+>)\)\(object\)").unwrap());
static COPY_SINGLE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?m)^(?P<i>[ \t]*)(?P<a>[\w@]+)\.(?:_coroutine|_loadRequest) = (?:\([^()\n]+\))?(?P<b>[\w@]+)\.(?:_coroutine|_loadRequest);",
    )
    .unwrap()
});
static COPY_PAIR: LazyLock<FancyRegex> = LazyLock::new(|| {
    compile_fancy(
        r"(?m)^(?<i>[ \t]*)(?<a>[\w@]+)\._awaitable = (?<b>[\w@]+)\._awaitable;\n[ \t]*\k<a>\._op = \k<b>\._op;",
    )
    .unwrap()
});
static REF_CAST: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"ref \*\([\w.<>, ]+\*\)\(&([\w@]+)\)").unwrap());
static MOVE_TMP: LazyLock<FancyRegex> = LazyLock::new(|| {
    compile_fancy(
        r"(?m)^(?<i>[ \t]*)[\w.<>]+ (?<t1>\w+) = (?<A>[\w@]+)\._awaitable;\n[ \t]*[\w.<>]+ (?<t2>\w+) = \k<A>\._op;\n(?<mid>(?:[ \t]*[^\n]*\n){0,3}?)[ \t]*(?<B>[\w@]+)\._awaitable = \k<t1>;\n[ \t]*\k<B>\._op = \k<t2>;\n",
    )
    .unwrap()
});
static PTR_CALL: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\(\((?P<T>[\w.<>, ]+)\*\)\(&(?P<v>[\w@]+)\)\)->").unwrap());
static GEN_ARG: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"<[\w.]+>").unwrap());

pub fn run(tree: &mut SourceTree, _ctx: &NativeCtx<'_>) -> Result<(i32, String)> {
    let results = tree.par_transform_cs(|_, orig| {
        if !WRAPPERS
            .iter()
            .any(|w| orig.contains(&format!("{w}<object>")))
            && !orig.contains("._coroutine")
            && !orig.contains("._awaitable")
            && !orig.contains("._loadRequest")
        {
            return (None, (0usize, 0usize, 0usize));
        }

        let mut s = orig.to_string();
        let mut unified = 0usize;
        let mut copies = 0usize;
        let mut refcasts = 0usize;

        let opens: Vec<usize> = SIG
            .captures_iter(orig)
            .filter(|c| &c["ind"] == &c["ind2"])
            .map(|c| c.get(0).unwrap().end() - 1)
            .collect();

        for o in opens.into_iter().rev() {
            let Ok(z) = block_end(&s, o) else {
                continue;
            };
            let mut body = s[o..z].to_string();
            let b0 = body.clone();

            for &w in WRAPPERS {
                let needle = format!("{w}<object>");
                if !body.contains(&needle) {
                    continue;
                }
                let wre = Regex::new(&format!(r"\b{w}<([\w.]+)>")).unwrap();
                let xs: HashSet<String> = wre
                    .captures_iter(&body)
                    .map(|c| c[1].to_string())
                    .filter(|x| x != "object")
                    .collect();
                if xs.len() == 1 {
                    let x = xs.into_iter().next().unwrap();
                    unified += body.matches(&needle).count();
                    let wobj = Regex::new(&format!(r"\b{w}<object>")).unwrap();
                    body = wobj.replace_all(&body, format!("{w}<{x}>")).into_owned();
                }
            }

            body = ID_CAST.replace_all(&body, "").into_owned();

            body = COPY_SINGLE
                .replace_all(&body, |c: &regex::Captures| {
                    copies += 1;
                    format!("{}{} = {};", &c["i"], &c["a"], &c["b"])
                })
                .into_owned();

            if body.contains("._awaitable") {
                body = COPY_PAIR
                    .replace_all(&body, |c: &fancy_regex::Captures| {
                        copies += 1;
                        format!(
                            "{}{} = {};",
                            c.name("i").unwrap().as_str(),
                            c.name("a").unwrap().as_str(),
                            c.name("b").unwrap().as_str()
                        )
                    })
                    .into_owned();
            }

            body = REF_CAST
                .replace_all(&body, |c: &regex::Captures| {
                    refcasts += 1;
                    format!("ref {}", &c[1])
                })
                .into_owned();

            if body.contains("._awaitable") {
                body = MOVE_TMP
                    .replace_all(&body, |c: &fancy_regex::Captures| {
                        copies += 1;
                        format!(
                            "{}{} = {};\n{}",
                            c.name("i").unwrap().as_str(),
                            c.name("B").unwrap().as_str(),
                            c.name("A").unwrap().as_str(),
                            c.name("mid").unwrap().as_str()
                        )
                    })
                    .into_owned();
            }

            let pms: Vec<(String, String, String)> = PTR_CALL
                .captures_iter(&body)
                .map(|pm| (pm[0].to_string(), pm["T"].to_string(), pm["v"].to_string()))
                .collect();
            for (full, t_ty, v) in pms {
                let shared = GEN_ARG.replace(&t_ty, "<object>").into_owned();
                let decl_re = Regex::new(&format!(
                    r"\b{}(\s+{}\b)",
                    regex::escape(&shared),
                    regex::escape(&v)
                ))
                .unwrap();
                body = decl_re
                    .replace_all(&body, format!("{t_ty}$1"))
                    .into_owned();
                body = body.replace(&full, &format!("{v}."));
                refcasts += 1;
            }

            if body != b0 {
                s.replace_range(o..z, &body);
            }
        }

        let changed = (s != orig).then_some(s);
        (changed, (unified, copies, refcasts))
    });

    let (mut u, mut c, mut r) = (0, 0, 0);
    for (_, (ui, ci, ri)) in results {
        u += ui;
        c += ci;
        r += ri;
    }
    Ok((
        0,
        format!("039: {{'unified': {u}, 'copies': {c}, 'refcasts': {r}}}\n"),
    ))
}
