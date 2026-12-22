use crate::lib_helpers::resolve_spec;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::Result;
use regex::Regex;
use std::collections::BTreeSet;
use std::sync::LazyLock;

const BURST_ANCHOR: &str =
    "A1:1:1:0:18:0e6e70b675e659dc:0e6e70b675e659dc6c7a0923:0e6e70b675e659dc6c7a0923";

static RGCTX_IF: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r#"[ \t]*if \((?:__Rewind\.Opaque<long>\("__rgctx\(\)"\) [!=]= 0L(?: \|\| | && )?)+\)\s*\{\s*\}[ \t]*\n"#,
    )
    .unwrap()
});
static LEN: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"__Rewind\.Opaque<int>\("__load4\(\(__struct_bits\(this\.(\w+)\) \+ 8L\)\)"\)"#)
        .unwrap()
});

const BURST_REWIND: &str = "using System;\n\n\
internal static class __Rewind\n\
{\n\
\tinternal static class Unset<T>\n\
\t{\n\
\t\tinternal static T Value;\n\
\t}\n\n\
\tinternal static Action<string> Handler;\n\n\
\t// Port (port/REPAIRS.md #046): reporting lives in a [BurstDiscard] method, so Burst-compiled callers compile\n\
\t// (and get default(T)); managed callers still throw at an unrecovered site unless a Handler is installed.\n\
\tinternal static T Opaque<T>(string what)\n\
\t{\n\
\t\tFail(what);\n\
\t\treturn default;\n\
\t}\n\n\
\tinternal static void Effect(string what)\n\
\t{\n\
\t\tFail(what);\n\
\t}\n\n\
\tinternal static void Note(string what)\n\
\t{\n\
\t}\n\n\
\tinternal static T Reference<T>(long bits)\n\
\t{\n\
\t\tFail(\"a number used as an object: what object it was is not known\");\n\
\t\treturn default;\n\
\t}\n\n\
\t[Unity.Burst.BurstDiscard]\n\
\tprivate static void Fail(string what)\n\
\t{\n\
\t\tif (Handler != null)\n\
\t\t{\n\
\t\t\tHandler(what);\n\
\t\t\treturn;\n\
\t\t}\n\
\t\tthrow new NotSupportedException(what);\n\
\t}\n\
}\n";

pub fn run(tree: &mut SourceTree, _ctx: &NativeCtx<'_>) -> Result<(i32, String)> {
    let results = tree.par_transform_cs(|rel, orig| {
        let asm = rel.split('/').next().unwrap_or("").to_string();
        let uses_burst = resolve_spec(orig, BURST_ANCHOR)
            .ok()
            .flatten()
            .is_some_and(|needle| orig.contains(&needle));

        let mut n_rgctx = 0usize;
        let mut s = RGCTX_IF
            .replace_all(orig, |_: &regex::Captures| {
                n_rgctx += 1;
                ""
            })
            .into_owned();

        let mut n_len = 0usize;
        if s.contains("__struct_bits(this.") {
            let s_snapshot = s.clone();
            s = LEN
                .replace_all(&s_snapshot, |c: &regex::Captures| {
                    let field = &c[1];
                    let decl_re = Regex::new(&format!(
                        r"\bNativeList<[^;\n]*>\s+{}\s*[;=]",
                        regex::escape(field)
                    ))
                    .unwrap();
                    if decl_re.is_match(&s_snapshot) {
                        n_len += 1;
                        format!("{field}.Length")
                    } else {
                        c[0].to_string()
                    }
                })
                .into_owned();
        }

        let changed = (s != orig).then_some(s);
        (changed, (asm, uses_burst, n_rgctx, n_len))
    });

    let mut burst_asms = BTreeSet::new();
    let (mut rgctx_ifs, mut list_length, mut rewind_burst) = (0usize, 0usize, 0usize);
    for (_, (asm, ub, nr, nl)) in results {
        if ub && !asm.is_empty() {
            burst_asms.insert(asm);
        }
        rgctx_ifs += nr;
        list_length += nl;
    }

    for asm in burst_asms {
        let rw_path = format!("{asm}/__Rewind.cs");
        if let Some(cur) = tree.get(&rw_path) {
            if !cur.contains("BurstDiscard") {
                tree.set(rw_path, BURST_REWIND.to_string());
                rewind_burst += 1;
            }
        }
    }

    Ok((
        0,
        format!(
            "046: {{'rgctx_ifs': {rgctx_ifs}, 'list_length': {list_length}, 'rewind_burst': {rewind_burst}}}\n"
        ),
    ))
}
