use crate::lib_helpers::{replace_exact, replace_method, replace_method_anchored};
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{Context, Result};

const TAG: &str = "// REPAIRED (port/REPAIRS.md #133)";
const A: &str = "Sirenix.OdinInspector.Attributes/Sirenix/OdinInspector";
const SH: &str = "Unity.IL2CPP.Metadata.__Il2CppFullySharedGenericType";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    if !tree.has_assembly("Sirenix.Serialization") {
        return Ok((0, "133: no Sirenix in the tree".to_string()));
    }

    // ColumnGroupAttribute
    let p = format!("{A}/ColumnGroupAttribute.cs");
    let s = tree
        .get(&p)
        .with_context(|| format!("133: missing {p}"))?
        .to_string();
    let s = replace_exact(
        &s,
        "A1:79:2:0:130:3f8e3c13a76a434d:a1cbad3deaa718c50c9cfb6b:a1cbad3deaa718c50c9cfb6b",
        &format!("\t\t\tColumnSubGroupAttribute columnSubGroupAttribute = new ColumnSubGroupAttribute(this, groupId, 0f); {TAG}: the inlined ctor"),
        1,
        "133: GetSubGroupAttributes first sub-group",
    )?;
    let s = replace_exact(
        &s,
        "A1:88:2:0:149:b16b8c408cac47bb:cb841f51cd2d0dc5b2f7f515:cb841f51cd2d0dc5b2f7f515",
        &format!("\t\t\t\t\tColumnSubGroupAttribute columnSubGroupAttribute2 = new ColumnSubGroupAttribute(column, groupId2, num); {TAG}"),
        1,
        "133: GetSubGroupAttributes other sub-groups",
    )?;
    tree.set(p, s);

    // SelfValidationResult.Add(ResultItem)
    let p = format!("{A}/SelfValidationResult.cs");
    let s = tree
        .get(&p)
        .with_context(|| format!("133: missing {p}"))?
        .to_string();
    let s = replace_method_anchored(
        &s,
        "A1:144:1:2:49:4e29d8757de82fa8:4e29d8757de82fa892d27505:165ef03387065d2ee46f31a1",
        &format!(
            "\t\tpublic ref ResultItem Add(ResultItem item) {TAG}\n\
\t\t{{\n\
\t\t\tif (items == null)\n\
\t\t\t{{\n\
\t\t\t\titems = new ResultItem[2];\n\
\t\t\t}}\n\
\t\t\tif (itemsCount + 1 >= items.Length)\n\
\t\t\t{{\n\
\t\t\t\tResultItem[] array = new ResultItem[items.Length * 2];\n\
\t\t\t\tfor (int i = 0; i < items.Length; i++)\n\
\t\t\t\t{{\n\
\t\t\t\t\tarray[i] = items[i];\n\
\t\t\t\t}}\n\
\t\t\t\titems = array;\n\
\t\t\t}}\n\
\t\t\titems[itemsCount] = item;\n\
\t\t\treturn ref items[itemsCount++];\n\
\t\t}}"
        ),
        "133: SelfValidationResult.Add",
    )?;
    tree.set(p, s);

    // ValueDropdownItem<T>
    let p = format!("{A}/ValueDropdownItem_1.cs");
    let s = tree
        .get(&p)
        .with_context(|| format!("133: missing {p}"))?
        .to_string();
    let s = replace_method_anchored(
        &s,
        "A1:9:1:2:53:43eb46b4c69e2bee:43eb46b4c69e2bee6212a300:42cefa6e380f801a8a5ac6c5",
        &format!(
            "\t\tpublic ValueDropdownItem(string text, T value) {TAG}\n\
\t\t{{\n\
\t\t\tText = text;\n\
\t\t\tValue = value;\n\
\t\t}}"
        ),
        "133: ValueDropdownItem ctor",
    )?;
    let s = replace_method(
        &s,
        r"string IValueDropdownItem\.GetText\(\)",
        &format!(
            "\t\tstring IValueDropdownItem.GetText() {TAG}\n\
\t\t{{\n\
\t\t\treturn Text;\n\
\t\t}}"
        ),
    )?;
    let s = replace_method(
        &s,
        r"object IValueDropdownItem\.GetValue\(\)",
        &format!(
            "\t\tobject IValueDropdownItem.GetValue() {TAG}\n\
\t\t{{\n\
\t\t\treturn Value;\n\
\t\t}}"
        ),
    )?;
    let s = replace_method(
        &s,
        r"public (?:unsafe )?override string ToString\(\)",
        &format!(
            "\t\tpublic override string ToString() {TAG}\n\
\t\t{{\n\
\t\t\treturn Text ?? Value?.ToString() ?? \"\";\n\
\t\t}}"
        ),
    )?;
    tree.set(p, s);

    // ValueDropdownList<T>
    let p = format!("{A}/ValueDropdownList_1.cs");
    let s = tree
        .get(&p)
        .with_context(|| format!("133: missing {p}"))?
        .to_string();
    let s = replace_method_anchored(
        &s,
        "A1:8:1:2:44:7d0350600becac37:7d0350600becac3706319f5f:bbe4aae71c3c0ff018d8e523",
        &format!(
            "\t\tpublic void Add(string text, T value) {TAG}\n\
\t\t{{\n\
\t\t\tAdd(new ValueDropdownItem<T>(text, value));\n\
\t\t}}"
        ),
        "133: ValueDropdownList.Add(text, value)",
    )?;
    let s = replace_method_anchored(
        &s,
        "A1:44:1:2:31:571f1065f680ddd3:571f1065f680ddd3ffacfd06:65428d3a1c7342554df46241",
        &format!(
            "\t\tpublic void Add(T value) {TAG}\n\
\t\t{{\n\
\t\t\tAdd(new ValueDropdownItem<T>(value.ToString(), value));\n\
\t\t}}"
        ),
        "133: ValueDropdownList.Add(value)",
    )?;
    tree.set(p, s);

    // GarbageFreeIterators (both copies)
    for (asm, ns) in [
        ("Sirenix.Utilities", "Sirenix/Utilities"),
        ("Sirenix.Serialization", "Sirenix/Serialization/Utilities"),
    ] {
        let p = format!("{asm}/{ns}/GarbageFreeIterators.cs");
        let s = tree
            .get(&p)
            .with_context(|| format!("133: missing {p}"))?
            .to_string();
        let s = replace_method(
            &s,
            r"public unsafe static ListIterator<T> GFIterator<T>\(this List<T> list\)",
            &format!(
                "\t\tpublic static ListIterator<T> GFIterator<T>(this List<T> list) {TAG}\n\
\t\t{{\n\
\t\t\treturn new ListIterator<T>(list);\n\
\t\t}}"
            ),
        )?;
        let s = replace_method(
            &s,
            r"public unsafe static DictionaryValueIterator<T1, T2> GFValueIterator<T1, T2>\(this Dictionary<T1, T2> dictionary\)",
            &format!(
                "\t\tpublic static DictionaryValueIterator<T1, T2> GFValueIterator<T1, T2>(this Dictionary<T1, T2> dictionary) {TAG}\n\
\t\t{{\n\
\t\t\treturn new DictionaryValueIterator<T1, T2>(dictionary);\n\
\t\t}}"
            ),
        )?;
        let s = replace_method(
            &s,
            r"public unsafe static HashsetIterator<T> GFIterator<T>\(this HashSet<T> hashset\)",
            &format!(
                "\t\tpublic static HashsetIterator<T> GFIterator<T>(this HashSet<T> hashset) {TAG}\n\
\t\t{{\n\
\t\t\treturn new HashsetIterator<T>(hashset);\n\
\t\t}}"
            ),
        )?;
        tree.set(p, s);
    }

    // DerivedDictionaryFormatter<TDictionary, TKey, TValue>
    let p = "Sirenix.Serialization/Sirenix/Serialization/DerivedDictionaryFormatter_3.cs";
    let s = tree
        .get(p)
        .with_context(|| format!("133: missing {p}"))?
        .to_string();
    let s = replace_exact(
        &s,
        &format!("Dictionary<{SH}, {SH}>"),
        "Dictionary<TKey, TValue>",
        3,
        "133: DerivedDictionaryFormatter Dictionary<shared>",
    )?;
    let s = replace_exact(
        &s,
        &format!("IEqualityComparer<{SH}>"),
        "IEqualityComparer<TKey>",
        1,
        "133: DerivedDictionaryFormatter comparer<shared>",
    )?;
    tree.set(p, s);

    Ok((
        0,
        "133: Sirenix compile errors repaired (Attributes x4 files, iterators x2, DerivedDictionaryFormatter)".to_string(),
    ))
}
