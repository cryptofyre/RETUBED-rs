use super::regex_subn;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Result};
use fancy_regex::Regex as FancyRegex;
use regex::Regex;
use std::sync::LazyLock;

const MARK: &str = "ListView<T>";

static OLD_CLASS: LazyLock<FancyRegex> = LazyLock::new(|| {
    crate::lib_helpers::compile_fancy(
        r"(?ms)^(?<i>[ \t]*)// BCL collections \(Unity's Mono corlib field lists.*?\n\k<i>public sealed class ListRaw<T>\n\k<i>\{\n(?:\k<i>\t[^\n]*\n)*?\k<i>\}\n",
    )
    .unwrap()
});
static OLD_OF: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?m)^(?P<i>[ \t]*)public static ListRaw<T> Of<T>\(System\.Collections\.Generic\.List<T> x\) => Unsafe\.As<ListRaw<T>>\(x\);\n",
    )
    .unwrap()
});

fn new_class(i: &str) -> String {
    format!(
        "{i}// BCL collections (Unity's Mono corlib field lists, read from MonoBleedingEdge/lib/mono/4.5). The STRUCT mirrors\n\
{i}// below match (sequential on both sides). List<T> is a class and Mono lays it out its own way (references first), so\n\
{i}// it is NOT mirrored by a lookalike class (port/REPAIRS.md #070: that wrote _size/_version over _syncRoot): ListView\n\
{i}// gives refs at the offsets the runtime uses.\n\
{i}public readonly struct ListView<T>\n\
{i}{{\n\
{i}\tprivate readonly System.Collections.Generic.List<T> _list;\n\
{i}\tpublic ListView(System.Collections.Generic.List<T> list) {{ _list = list; }}\n\
{i}\tpublic ref T[] _items => ref FieldRef<T[]>(_list, ListOffsets<T>.Items);\n\
{i}\tpublic ref int _size => ref FieldRef<int>(_list, ListOffsets<T>.Size);\n\
{i}\tpublic ref int _version => ref FieldRef<int>(_list, ListOffsets<T>.Version);\n\
{i}}}\n\
\n\
{i}private static class ListOffsets<T>\n\
{i}{{\n\
{i}\tpublic static readonly int Items = Offset(\"_items\"), Size = Offset(\"_size\"), Version = Offset(\"_version\");\n\
{i}\tprivate static int Offset(string name)\n\
{i}\t{{\n\
{i}\t\tvar f = typeof(System.Collections.Generic.List<T>).GetField(name, System.Reflection.BindingFlags.Instance | System.Reflection.BindingFlags.NonPublic);\n\
{i}\t\tif (f == null) throw new System.MissingFieldException(\"List`1\", name);\n\
{i}\t\treturn UnsafeUtility.GetFieldOffset(f) - ProbeOffset;\n\
{i}\t}}\n\
{i}}}\n\
\n\
{i}// The first field of a class sits right after the object header: offsets are taken relative to it.\n\
{i}private sealed class Probe {{ public byte first; }}\n\
\n\
{i}private static readonly int ProbeOffset = UnsafeUtility.GetFieldOffset(typeof(Probe).GetField(\"first\"));\n\
\n\
{i}private static ref TField FieldRef<TField>(object o, int offsetFromFirstField)\n\
{i}{{\n\
{i}\treturn ref Unsafe.As<byte, TField>(ref Unsafe.AddByteOffset(ref Unsafe.As<Probe>(o).first, (System.IntPtr)offsetFromFirstField));\n\
{i}}}\n"
    )
}

pub fn run(tree: &mut SourceTree, _ctx: &NativeCtx<'_>) -> Result<(i32, String)> {
    let paths: Vec<String> = tree
        .cs_paths()
        .into_iter()
        .filter(|p| p == "PortCompat/PortRaw.cs" || p.ends_with("/PortCompat/PortRaw.cs"))
        .collect();

    let mut n = 0usize;
    for rel in paths {
        let s = tree.get(&rel).unwrap().to_string();
        if s.contains(MARK) {
            continue;
        }
        let Some(caps) = OLD_CLASS.captures(&s)? else {
            bail!("070: ListRaw class not found in {rel}");
        };
        let m = caps.get(0).unwrap();
        let ind = caps.name("i").unwrap().as_str();
        let mut out = String::with_capacity(s.len() + 1024);
        out.push_str(&s[..m.start()]);
        out.push_str(&new_class(ind));
        out.push_str(&s[m.end()..]);

        let (out2, k) = regex_subn(&OLD_OF, &out, |cm| {
            format!(
                "{}public static ListView<T> Of<T>(System.Collections.Generic.List<T> x) => new ListView<T>(x);\n",
                &cm["i"]
            )
        });
        if k != 1 {
            bail!("070: Of(List<T>) not found in {rel}");
        }
        tree.set(rel, out2);
        n += 1;
    }

    Ok((
        0,
        format!("070: List<T> view at runtime offsets in {n} PortRaw.cs files\n"),
    ))
}
