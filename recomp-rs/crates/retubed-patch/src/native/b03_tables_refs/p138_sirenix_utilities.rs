use crate::lib_helpers::{build_table_path, read_text_lf, replace_method};
use crate::native::NativeCtx;
use crate::sirenix_tables;
use crate::vfs::SourceTree;
use anyhow::{bail, Context, Result};

const TAG: &str = "// REPAIRED (port/REPAIRS.md #138)";
const U: &str = "Sirenix.Utilities/Sirenix/Utilities";

fn sub(s: String, old: &str, new: &str, what: &str, count: usize) -> Result<String> {
    let found = s.matches(old).count();
    if found != count {
        bail!("138: {what} x{found}");
    }
    Ok(s.replace(old, new))
}

fn replace_config_attribute(s: &str) -> Result<String> {
    let needle = "public static GlobalConfigAttribute ConfigAttribute\n";
    let mut offset = 0usize;
    while let Some(pos) = s[offset..].find(needle) {
        let abs = offset + pos;
        let line_start = s[..abs].rfind('\n').map_or(0, |i| i + 1);
        let indent = &s[line_start..abs];
        if indent.bytes().all(|b| b == b' ' || b == b'\t') {
            let after_header = abs + needle.len();
            let open_pat = format!("{indent}{{\n");
            if s[after_header..].starts_with(&open_pat) {
                let close_pat = format!("\n{indent}}}\n");
                let search_from = after_header + open_pat.len();
                if let Some(close_rel) = s[search_from..].find(&close_pat) {
                    let end = search_from + close_rel + close_pat.len();
                    let replacement = format!(
                        "{indent}public static GlobalConfigAttribute ConfigAttribute {TAG}\n\
                         {indent}{{\n\
                         {indent}\tget\n\
                         {indent}\t{{\n\
                         {indent}\t\tif (configAttribute == null)\n\
                         {indent}\t\t{{\n\
                         {indent}\t\t\tconfigAttribute = typeof(T).GetCustomAttribute<GlobalConfigAttribute>();\n\
                         {indent}\t\t\tif (configAttribute == null)\n\
                         {indent}\t\t\t{{\n\
                         {indent}\t\t\t\tconfigAttribute = new GlobalConfigAttribute(typeof(T).GetNiceName());\n\
                         {indent}\t\t\t}}\n\
                         {indent}\t\t}}\n\
                         {indent}\t\treturn configAttribute;\n\
                         {indent}\t}}\n\
                         {indent}}}\n"
                    );
                    return Ok(format!("{}{replacement}{}", &s[..line_start], &s[end..]));
                }
            }
        }
        offset = abs + needle.len();
    }
    bail!("138: GlobalConfig.ConfigAttribute not found")
}

fn build_linq_iter_table() -> String {
    let mut items: Vec<(String, String)> = Vec::new();
    items.push((
        "public static IEnumerable<T> Examine<T>(this IEnumerable<T> source, Action<T> action)".into(),
        "foreach (T item in source)\n{\n\taction(item);\n\tyield return item;\n}".into(),
    ));
    items.push((
        "public static IEnumerable<T> Convert<T>(this IEnumerable source, Func<object, T> converter)".into(),
        "foreach (object item in source)\n{\n\tyield return converter(item);\n}".into(),
    ));
    items.push((
        "public static IEnumerable<T> FilterCast<T>(this IEnumerable source)".into(),
        "foreach (object obj in source)\n{\n\tif (obj is T)\n\t{\n\t\tyield return (T)obj;\n\t}\n}".into(),
    ));

    let srcloop = "foreach (T item in source)\n{\n\tyield return item;\n}";
    for (kind, val) in [("Func<T>", "prepend()"), ("T", "prepend")] {
        items.push((
            format!("public static IEnumerable<T> PrependWith<T>(this IEnumerable<T> source, {kind} prepend)"),
            format!("yield return {val};\n{srcloop}"),
        ));
    }
    items.push((
        "public static IEnumerable<T> PrependWith<T>(this IEnumerable<T> source, IEnumerable<T> prepend)".into(),
        format!("foreach (T item in prepend)\n{{\n\tyield return item;\n}}\n{srcloop}"),
    ));

    for (ctype, cval) in [
        ("bool", "condition"),
        ("Func<bool>", "condition()"),
        ("Func<IEnumerable<T>, bool>", "condition(source)"),
    ] {
        for (kind, val) in [("Func<T>", "prepend()"), ("T", "prepend")] {
            items.push((
                format!("public static IEnumerable<T> PrependIf<T>(this IEnumerable<T> source, {ctype} condition, {kind} prepend)"),
                format!("if ({cval})\n{{\n\tyield return {val};\n}}\n{srcloop}"),
            ));
        }
        items.push((
            format!("public static IEnumerable<T> PrependIf<T>(this IEnumerable<T> source, {ctype} condition, IEnumerable<T> prepend)"),
            format!("if ({cval})\n{{\n\tforeach (T item in prepend)\n\t{{\n\t\tyield return item;\n\t}}\n}}\n{srcloop}"),
        ));
    }

    for (kind, val) in [("Func<T>", "append()"), ("T", "append")] {
        items.push((
            format!("public static IEnumerable<T> AppendWith<T>(this IEnumerable<T> source, {kind} append)"),
            format!("{srcloop}\nyield return {val};"),
        ));
    }
    items.push((
        "public static IEnumerable<T> AppendWith<T>(this IEnumerable<T> source, IEnumerable<T> append)".into(),
        format!("{srcloop}\nforeach (T item in append)\n{{\n\tyield return item;\n}}"),
    ));

    for (ctype, cval) in [("bool", "condition"), ("Func<bool>", "condition()")] {
        for (kind, val) in [("Func<T>", "append()"), ("T", "append")] {
            items.push((
                format!("public static IEnumerable<T> AppendIf<T>(this IEnumerable<T> source, {ctype} condition, {kind} append)"),
                format!("{srcloop}\nif ({cval})\n{{\n\tyield return {val};\n}}"),
            ));
        }
        items.push((
            format!("public static IEnumerable<T> AppendIf<T>(this IEnumerable<T> source, {ctype} condition, IEnumerable<T> append)"),
            format!("{srcloop}\nif ({cval})\n{{\n\tforeach (T item in append)\n\t{{\n\t\tyield return item;\n\t}}\n}}"),
        ));
    }

    let mut table = String::new();
    for (sig, body) in items {
        let rx = format!(r"(?m)^[ \t]*{}[ \t]*$", regex::escape(&sig));
        let ind = body
            .split('\n')
            .map(|l| {
                if l.is_empty() {
                    String::new()
                } else {
                    format!("\t\t\t{l}")
                }
            })
            .collect::<Vec<_>>()
            .join("\n");
        table.push_str(&format!(
            "//== FILE {U}/LinqExtensions.cs\n//== METHOD {rx}\n\t\t{sig}\n\t\t{{\n{ind}\n\t\t}}\n"
        ));
    }
    table
}

pub fn run(tree: &mut SourceTree, ctx: &NativeCtx<'_>) -> Result<(i32, String)> {
    if !tree.has_assembly("Sirenix.Utilities") {
        return Ok((0, "138: no Sirenix in the tree".to_string()));
    }

    let table_path = build_table_path(ctx, "138_sirenix_utilities_bodies", "cs.txt")?;
    let text = read_text_lf(&table_path)?;
    let tag_bodies = format!(
        "{TAG}: Odin Serializer source (its copy of this utility class), checked against the game build"
    );
    let (n, nf, removed) = sirenix_tables::apply_table(tree, &text, &tag_bodies, "138")?;

    // GlobalConfig<T>.ConfigAttribute
    let gc_rel = format!("{U}/GlobalConfig_1.cs");
    let gc = tree
        .get(&gc_rel)
        .with_context(|| format!("138: missing file {gc_rel}"))?;
    let gc_new = replace_config_attribute(gc)?;
    tree.set(gc_rel, gc_new);

    // GUILayoutOptions: bool -> float stores
    let gui_rel = format!("{U}/GUILayoutOptions.cs");
    let gui = tree
        .get(&gui_rel)
        .with_context(|| format!("138: missing file {gui_rel}"))?
        .to_string();
    let gui = sub(
        gui,
        "gUILayoutOptionsInstance.value = (float)expand;",
        &format!("gUILayoutOptionsInstance.value = expand ? 1f : 0f; {TAG}"),
        "ExpandX",
        2,
    )?;
    let gui = sub(
        gui,
        "this.value = (float)value;",
        &format!("this.value = value ? 1f : 0f; {TAG}"),
        "SetValue(bool)",
        1,
    )?;
    tree.set(gui_rel, gui);

    // ArrayUtilities.CreateNewArrayWithAddedElement
    let arr_rel = format!("{U}/ArrayUtilities.cs");
    let arr = tree
        .get(&arr_rel)
        .with_context(|| format!("138: missing file {arr_rel}"))?
        .to_string();
    let arr_body = format!(
        "\t\tpublic static T[] CreateNewArrayWithAddedElement<T>(T[] array, T value) {TAG}\n\
         \t\t{{\n\
         \t\t\tif (array == null)\n\
         \t\t\t{{\n\
         \t\t\t\treturn new T[1] {{ value }};\n\
         \t\t\t}}\n\
         \t\t\tT[] newArray = new T[array.Length + 1];\n\
         \t\t\tfor (int i = 0; i < array.Length; i++)\n\
         \t\t\t{{\n\
         \t\t\t\tnewArray[i] = array[i];\n\
         \t\t\t}}\n\
         \t\t\tnewArray[newArray.Length - 1] = value;\n\
         \t\t\treturn newArray;\n\
         \t\t}}"
    );
    let arr = replace_method(
        &arr,
        r"public unsafe static T\[\] CreateNewArrayWithAddedElement<T>\(T\[\] array, T value\)",
        &arr_body,
    )?;
    tree.set(arr_rel, arr);

    // LinqExtensions iterators
    let iter_table = build_linq_iter_table();
    let (k, _, removed2) =
        sirenix_tables::apply_table(tree, &iter_table, &format!("{TAG}: the iterator"), "138")?;

    Ok((
        0,
        format!(
            "138: {n} table bodies in {nf} files ({removed} compiler-generated types dropped); GlobalConfig.ConfigAttribute, GUILayoutOptions x3, {k} LinqExtensions iterators ({removed2} state machines dropped)"
        ),
    ))
}
