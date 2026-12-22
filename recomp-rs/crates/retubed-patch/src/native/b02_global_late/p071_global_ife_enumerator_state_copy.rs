use super::end_chars_after;
use crate::lib_helpers::resolve_spec;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Context, Result};
use fancy_regex::Regex as FancyRegex;
use regex::Regex;
use std::sync::LazyLock;

const NOTE: &str = "// REPAIRED (port/REPAIRS.md #071): the inlined MoveNext's locals, copied from the enumerator (was a Memcpy placeholder)";
const GATHER_PATH: &str = "Footlong.Ballistics/Footlong/Ballistics/GatherAllNewEvents.cs";
const BAD_ANCHOR: &str =
    "A1:280:1:112:73:19c2f7a7f37aaa77:19c2f7a7f37aaa77aa33cfef:0cfa7dfdb7f71e2856742947";
const ANC2: &str =
    "A1:275:2:0:43:4139ab36e4da7983:aa1b6028042c44f231283f92:be5987fbd0874fb93bf2bda7";
const ANC3: &str =
    "A1:249:2:0:52:114d5c2fee49bb7f:a180929cea2d00e536727a13:83f9f4cdb22a5bbd31c88c88";

static SITE: LazyLock<FancyRegex> = LazyLock::new(|| {
    crate::lib_helpers::compile_fancy(
        r#"(?m)^(?<i>[ \t]*)(?:(?<decl>IFE_\w+\.Enumerator) (?<var>\w+) = )?new (?<ife>IFE_\w+)\.Enumerator\((?<args>[^;]*)\);\n\k<i>__Rewind\.Effect\("__Memcpy\(__frame\(\), __frame\(\), \d+L\)"\);\n"#,
    )
    .unwrap()
});
static RE_E: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(\w+)\.MoveNextEntityRange\(").unwrap());
static RE_T: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(\w+)\.Resolve\(").unwrap());
static RE_R: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(\w+) = \w+\.Resolve\(").unwrap());
static RE_I: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"int \w+ = (\w+) \+ 1;").unwrap());
static RE_N2: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(\w+) = entityEndIndex\w*;").unwrap());

pub fn run(tree: &mut SourceTree, _ctx: &NativeCtx<'_>) -> Result<(i32, String)> {
    let paths = tree.cs_paths();
    let mut sites = 0usize;
    let mut files = 0usize;

    for rel in paths {
        let orig = tree.get(&rel).unwrap().to_string();
        if !orig.contains("__Memcpy(__frame(), __frame()") || !orig.contains(".Enumerator(") {
            continue;
        }
        let mut s = orig.clone();
        let mut k = 0usize;
        loop {
            let Some(m) = SITE.captures(&s)? else {
                break;
            };
            let full = m.get(0).unwrap();
            let tail_end = end_chars_after(&s, full.end(), 8000);
            let tail = &s[full.end()..tail_end];
            let e = RE_E.captures(tail);
            let t = RE_T.captures(tail);
            let r = RE_R.captures(tail);
            let i = RE_I.captures(tail);
            let n2 = RE_N2.captures(tail);
            let (Some(e), Some(t), Some(i), Some(n2)) = (e, t, i, n2) else {
                bail!(
                    "071: loop locals not found after {} in {rel}",
                    m.name("ife").unwrap().as_str()
                );
            };
            let ind = m.name("i").unwrap().as_str();
            let ife = m.name("ife").unwrap().as_str();
            let var = m
                .name("var")
                .map(|x| x.as_str().to_string())
                .unwrap_or_else(|| format!("__enumerator{k}"));
            let args = m.name("args").unwrap().as_str();
            let mut lines = vec![
                format!("{ind}{ife}.Enumerator {var} = new {ife}.Enumerator({args}); {NOTE}"),
                format!("{ind}{} = {var}._entityQueryEnumerator;", &e[1]),
                format!("{ind}{} = {var}._typeHandle;", &t[1]),
                format!("{ind}{} = {var}._currentEntityIndex;", &i[1]),
                format!("{ind}{} = {var}._endEntityIndex;", &n2[1]),
            ];
            if let Some(rm) = r {
                lines.push(format!("{ind}{} = {var}._resolvedChunk;", &rm[1]));
            }
            let rep = format!("{}\n", lines.join("\n"));
            s.replace_range(full.start()..full.end(), &rep);
            k += 1;
            sites += 1;
        }
        if s != orig {
            for fld in [
                "InternalEntityQueryEnumerator _entityQueryEnumerator;",
                "TypeHandle _typeHandle;",
                "int _endEntityIndex;",
            ] {
                s = s.replace(&format!("private {fld}"), &format!("internal {fld}"));
            }
            tree.set(rel, s);
            files += 1;
        }
    }

    let mut s = tree
        .get(GATHER_PATH)
        .with_context(|| format!("071: missing file {GATHER_PATH}"))?
        .to_string();
    if let Some(bad) = resolve_spec(&s, BAD_ANCHOR)? {
        if s.contains(&bad) {
            let note_cur = NOTE.replace(
                "copied from the enumerator (was a Memcpy placeholder)",
                "Current read through the local's address",
            );
            s = s.replace(&bad, &format!("resolvedChunk.Get(num); {note_cur}"));
            if let Some(a2) = resolve_spec(&s, ANC2)? {
                s = s.replacen(
                    &a2,
                    "\t\t\t\t\t\t\tresolvedChunk = typeHandle.Resolve(archetypeChunk);\n",
                    1,
                );
            }
            if let Some(a3) = resolve_spec(&s, ANC3)? {
                s = s.replacen(
                    &a3,
                    "\t\t\tIFE_703050514_0.TypeHandle typeHandle = default;\n\t\t\tIFE_703050514_0.ResolvedChunk resolvedChunk = default;\n",
                    1,
                );
            }
            tree.set(GATHER_PATH.to_string(), s);
        }
    }

    Ok((
        0,
        format!("071: SystemAPI.Query enumerator state restored at {sites} loops in {files} files\n"),
    ))
}
