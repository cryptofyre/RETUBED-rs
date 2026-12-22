use super::regex_subn;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::Result;
use fancy_regex::Regex as FancyRegex;
use regex::Regex;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;

static SITE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r#"__Rewind\.Opaque<(long|ulong|int|uint|short|ushort|byte|sbyte|float)>\("__struct_bits\(([^"]*)\)"\)"#,
    )
    .unwrap()
});
static NAME: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\*?(?:this\.)?[A-Za-z_]\w*(?:\.[A-Za-z_]\w*)*$").unwrap());
static TEMP: LazyLock<FancyRegex> =
    LazyLock::new(|| crate::lib_helpers::compile_fancy(r"(?<![\w.])(?:t|m|e|local)\d+(?![\w])").unwrap());
static NON_WORD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\W").unwrap());

fn helper(tag: &str) -> String {
    format!(
        "// Port-added (port/REPAIRS.md #105) - NOT recovered code: a struct's bits as IL2CPP kept it in a 64-bit register.\n\
using Unity.Collections.LowLevel.Unsafe;\n\
\n\
namespace Footlong.PortCompat\n\
{{\n\
\tinternal static unsafe class PortBits_{tag}\n\
\t{{\n\
\t\tpublic static long Of<T>(T value) where T : struct\n\
\t\t{{\n\
\t\t\tlong result = 0L;\n\
\t\t\tint size = UnsafeUtility.SizeOf<T>();\n\
\t\t\tUnsafeUtility.MemCpy(&result, UnsafeUtility.AddressOf(ref value), (size < 8) ? size : 8);\n\
\t\t\treturn result;\n\
\t\t}}\n\
\t}}\n\
}}\n"
    )
}

fn format_cast(typ: &str, expr: &str) -> String {
    match typ {
        "long" => format!("({expr})"),
        "ulong" => format!("((ulong){expr})"),
        "int" => format!("((int){expr})"),
        "uint" => format!("((uint){expr})"),
        "short" => format!("((short){expr})"),
        "ushort" => format!("((ushort){expr})"),
        "byte" => format!("((byte){expr})"),
        "sbyte" => format!("((sbyte){expr})"),
        "float" => format!("(System.BitConverter.Int32BitsToSingle((int){expr}))"),
        _ => format!("({expr})"),
    }
}

pub fn run(tree: &mut SourceTree, _ctx: &NativeCtx<'_>) -> Result<(i32, String)> {
    let mut asms = BTreeSet::new();
    for rel in tree.cs_paths() {
        if let Some((asm, _)) = rel.split_once('/') {
            asms.insert(asm.to_string());
        }
    }

    let mut stats: BTreeMap<String, usize> = BTreeMap::new();
    let mut left_total = 0usize;
    let mut left_files = BTreeSet::new();
    let mut files = 0usize;
    let mut helpers_to_add: Vec<(String, String)> = Vec::new();

    for asm in asms {
        let tag = NON_WORD.replace_all(&asm, "_").into_owned();
        let mut used = false;
        for rel in tree.assembly_paths(&asm) {
            let s = tree.get(&rel).unwrap().to_string();
            if !s.contains("__struct_bits(") {
                continue;
            }
            let (t, _) = regex_subn(&SITE, &s, |m| {
                let typ = &m[1];
                let operand = m[2].trim();
                if !NAME.is_match(operand) || TEMP.is_match(operand).unwrap_or(false) {
                    left_total += 1;
                    left_files.insert(rel.clone());
                    return m[0].to_string();
                }
                used = true;
                *stats.entry(typ.to_string()).or_insert(0) += 1;
                let clean = operand.trim_start_matches('*');
                format_cast(
                    typ,
                    &format!("global::Footlong.PortCompat.PortBits_{tag}.Of({clean})"),
                )
            });
            if t != s {
                tree.set(rel, t);
                files += 1;
            }
        }
        if used {
            helpers_to_add.push((format!("{asm}/PortCompat/PortBits_{tag}.cs"), helper(&tag)));
        }
    }

    for (path, body) in helpers_to_add {
        tree.set(path, body);
    }

    Ok((
        0,
        format!(
            "105: named __struct_bits -> PortBits.Of: {stats:?} in {files} files; left (temporaries/registers/calls): {left_total} in {} files\n",
            left_files.len()
        ),
    ))
}
