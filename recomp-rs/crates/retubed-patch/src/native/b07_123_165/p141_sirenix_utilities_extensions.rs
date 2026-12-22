use crate::lib_helpers::replace_method;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{Context, Result};

const TAG: &str = "// REPAIRED (port/REPAIRS.md #141)";
const U: &str = "Sirenix.Utilities/Sirenix/Utilities";
const NEG: &str = "Length must be larger than or equal to 0.";
const ARR: &str = "Cannot use the SetLength extension method on an array. Use Array.Resize or the ListUtilities.SetLength(ref IList<T> list, int length) overload.";

fn indent_body(body: &str) -> String {
    body.split('\n')
        .map(|l| format!("\t\t\t{l}"))
        .collect::<Vec<_>>()
        .join("\n")
}

fn setlength(
    s: &str,
    sig_rx: &str,
    sig: &str,
    is_ref: bool,
    new_element: bool,
) -> Result<String> {
    let mut checks = vec![
        "if (list == null)\n{\n\tthrow new ArgumentNullException(\"list\");\n}".to_string(),
        format!("if (length < 0)\n{{\n\tthrow new ArgumentException(\"{NEG}\");\n}}"),
    ];
    if new_element {
        checks.push(
            "if (newElement == null)\n{\n\tthrow new ArgumentNullException(\"newElement\");\n}"
                .to_string(),
        );
    }
    let add = if new_element {
        "newElement()"
    } else {
        "default(T)"
    };
    let arr = if is_ref {
        "if (list.GetType().IsArray)\n{\n\tif (list.Count == length)\n\t{\n\t\treturn;\n\t}\n\tT[] array = (T[])list;\n\tArray.Resize(ref array, length);\n\tlist = array;\n\treturn;\n}".to_string()
    } else {
        format!("if (list.GetType().IsArray)\n{{\n\tthrow new ArgumentException(\"{ARR}\");\n}}")
    };
    checks.push(arr);
    checks.push(format!(
        "while (list.Count < length)\n{{\n\tlist.Add({add});\n}}"
    ));
    checks.push("while (list.Count > length)\n{\n\tlist.RemoveAt(list.Count - 1);\n}".to_string());
    let body = checks.join("\n");
    let ind = indent_body(&body);
    replace_method(s, sig_rx, &format!("\t\t{sig} {TAG}\n\t\t{{\n{ind}\n\t\t}}"))
}

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let prefix = format!("{U}/");
    let has_dir = tree.iter().any(|(k, _)| k.starts_with(&prefix))
        || tree
            .root
            .join("Sirenix.Utilities")
            .join("Sirenix")
            .join("Utilities")
            .is_dir();
    if !has_dir {
        return Ok((0, "141: no Sirenix in the tree".to_string()));
    }

    let p = format!("{U}/ListExtensions.cs");
    let s = tree
        .get(&p)
        .with_context(|| format!("141: missing {p}"))?
        .to_string();
    let s = setlength(
        &s,
        r"public static void SetLength<T>\(ref IList<T> list, int length\)",
        "public static void SetLength<T>(ref IList<T> list, int length)",
        true,
        false,
    )?;
    let s = setlength(
        &s,
        r"public static void SetLength<T>\(ref IList<T> list, int length, Func<T> newElement\)",
        "public static void SetLength<T>(ref IList<T> list, int length, Func<T> newElement)",
        true,
        true,
    )?;
    let s = setlength(
        &s,
        r"public static void SetLength<T>\(this IList<T> list, int length\)",
        "public static void SetLength<T>(this IList<T> list, int length)",
        false,
        false,
    )?;
    let s = setlength(
        &s,
        r"public static void SetLength<T>\(this IList<T> list, int length, Func<T> newElement\)",
        "public static void SetLength<T>(this IList<T> list, int length, Func<T> newElement)",
        false,
        true,
    )?;
    tree.set(p, s);

    // LinqExtensions helpers
    let p = format!("{U}/LinqExtensions.cs");
    let mut s = tree
        .get(&p)
        .with_context(|| format!("141: missing {p}"))?
        .to_string();
    let lx: [(&str, &str, &str); 7] = [
        (
            r"public static ImmutableList<T> ToImmutableList<T>\(this IEnumerable<T> source\)",
            "public static ImmutableList<T> ToImmutableList<T>(this IEnumerable<T> source)",
            "T[] innerList = source as T[];\nif (innerList == null)\n{\n\tinnerList = source.ToArray();\n}\nreturn new ImmutableList<T>(innerList);",
        ),
        (
            r"public static bool IsNullOrEmpty<T>\(this IList<T> list\)",
            "public static bool IsNullOrEmpty<T>(this IList<T> list)",
            "return list == null || list.Count == 0;",
        ),
        (
            r"public unsafe static void Populate<T>\(this IList<T> list, T item\)",
            "public static void Populate<T>(this IList<T> list, T item)",
            "int count = list.Count;\nfor (int i = 0; i < count; i++)\n{\n\tlist[i] = item;\n}",
        ),
        (
            r"public unsafe static void AddRange<T>\(this HashSet<T> hashSet, IEnumerable<T> range\)",
            "public static void AddRange<T>(this HashSet<T> hashSet, IEnumerable<T> range)",
            "foreach (T item in range)\n{\n\thashSet.Add(item);\n}",
        ),
        (
            r"public static void AddRange<T>\(this IList<T> list, IEnumerable<T> collection\)",
            "public static void AddRange<T>(this IList<T> list, IEnumerable<T> collection)",
            "if (list is List<T>)\n{\n\t((List<T>)list).AddRange(collection);\n\treturn;\n}\nforeach (T item in collection)\n{\n\tlist.Add(item);\n}",
        ),
        (
            r"public static void Sort<T>\(this IList<T> list, Comparison<T> comparison\)",
            "public static void Sort<T>(this IList<T> list, Comparison<T> comparison)",
            "if (list is List<T>)\n{\n\t((List<T>)list).Sort(comparison);\n\treturn;\n}\nList<T> sorted = new List<T>(list);\nsorted.Sort(comparison);\nfor (int i = 0; i < list.Count; i++)\n{\n\tlist[i] = sorted[i];\n}",
        ),
        (
            r"public static void Sort<T>\(this IList<T> list\)",
            "public static void Sort<T>(this IList<T> list)",
            "if (list is List<T>)\n{\n\t((List<T>)list).Sort();\n\treturn;\n}\nList<T> sorted = new List<T>(list);\nsorted.Sort();\nfor (int i = 0; i < list.Count; i++)\n{\n\tlist[i] = sorted[i];\n}",
        ),
    ];
    for (rx, sig, body) in lx {
        let ind = indent_body(body);
        s = replace_method(&s, rx, &format!("\t\t{sig} {TAG}\n\t\t{{\n{ind}\n\t\t}}"))?;
    }
    tree.set(p, s);

    Ok((
        0,
        format!("141: ListExtensions.SetLength x4, LinqExtensions x{}", lx.len()),
    ))
}
