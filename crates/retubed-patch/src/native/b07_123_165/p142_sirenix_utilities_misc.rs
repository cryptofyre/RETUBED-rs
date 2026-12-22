use crate::lib_helpers::{remove_type, replace_method};
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{Context, Result};

const TAG: &str = "// REPAIRED (port/REPAIRS.md #142)";
const U: &str = "Sirenix.Utilities/Sirenix/Utilities";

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
        return Ok((0, "142: no Sirenix in the tree".to_string()));
    }

    let p = format!("{U}/ImmutableHashSet_1.cs");
    let s = tree
        .get(&p)
        .with_context(|| format!("142: missing {p}"))?
        .to_string();
    if !s.contains(TAG) {
        let s = replace_method(
            &s,
            r"public bool Contains\(T item\)",
            &format!(
                "\t\tpublic bool Contains(T item) {TAG}\n\
\t\t{{\n\
\t\t\treturn hashSet.Contains(item);\n\
\t\t}}"
            ),
        )?;
        let s = replace_method(
            &s,
            r"public IEnumerator<T> GetEnumerator\(\)",
            &format!(
                "\t\tpublic IEnumerator<T> GetEnumerator() {TAG}\n\
\t\t{{\n\
\t\t\treturn hashSet.GetEnumerator();\n\
\t\t}}"
            ),
        )?;
        let s = replace_method(
            &s,
            r"IEnumerator IEnumerable\.GetEnumerator\(\)",
            &format!(
                "\t\tIEnumerator IEnumerable.GetEnumerator() {TAG}\n\
\t\t{{\n\
\t\t\treturn hashSet.GetEnumerator();\n\
\t\t}}"
            ),
        )?;
        tree.set(p, s);
    }

    let p = format!("{U}/StringExtensions.cs");
    let s = tree
        .get(&p)
        .with_context(|| format!("142: missing {p}"))?
        .to_string();
    if !s.contains(TAG) {
        let s = replace_method(
            &s,
            r"public static int CalculateLevenshteinDistance\(string source1, string source2\)",
            &format!(
                "\t\tpublic static int CalculateLevenshteinDistance(string source1, string source2) {TAG}\n\
\t\t{{\n\
\t\t\tint length1 = source1.Length;\n\
\t\t\tint length2 = source2.Length;\n\
\t\t\tint[,] matrix = new int[length1 + 1, length2 + 1];\n\
\t\t\tif (length1 == 0)\n\
\t\t\t{{\n\
\t\t\t\treturn length2;\n\
\t\t\t}}\n\
\t\t\tif (length2 == 0)\n\
\t\t\t{{\n\
\t\t\t\treturn length1;\n\
\t\t\t}}\n\
\t\t\tfor (int i = 0; i <= length1; i++)\n\
\t\t\t{{\n\
\t\t\t\tmatrix[i, 0] = i;\n\
\t\t\t}}\n\
\t\t\tfor (int j = 0; j <= length2; j++)\n\
\t\t\t{{\n\
\t\t\t\tmatrix[0, j] = j;\n\
\t\t\t}}\n\
\t\t\tfor (int i = 1; i <= length1; i++)\n\
\t\t\t{{\n\
\t\t\t\tfor (int j = 1; j <= length2; j++)\n\
\t\t\t\t{{\n\
\t\t\t\t\tint cost = (source2[j - 1] == source1[i - 1]) ? 0 : 1;\n\
\t\t\t\t\tmatrix[i, j] = Math.Min(Math.Min(matrix[i - 1, j] + 1, matrix[i, j - 1] + 1), matrix[i - 1, j - 1] + cost);\n\
\t\t\t\t}}\n\
\t\t\t}}\n\
\t\t\treturn matrix[length1, length2];\n\
\t\t}}"
            ),
        )?;
        tree.set(p, s);
    }

    let p = format!("{U}/DelegateExtensions.cs");
    let s = tree
        .get(&p)
        .with_context(|| format!("142: missing {p}"))?
        .to_string();
    if !s.contains(TAG) {
        let s = replace_method(
            &s,
            r"public static Func<TResult> Memoize<TResult>\(this Func<TResult> getValue\)",
            &format!(
                "\t\tpublic static Func<TResult> Memoize<TResult>(this Func<TResult> getValue) {TAG}\n\
\t\t{{\n\
\t\t\tbool hasValue = false;\n\
\t\t\tTResult value = default(TResult);\n\
\t\t\treturn () =>\n\
\t\t\t{{\n\
\t\t\t\tif (!hasValue)\n\
\t\t\t\t{{\n\
\t\t\t\t\thasValue = true;\n\
\t\t\t\t\tvalue = getValue();\n\
\t\t\t\t}}\n\
\t\t\t\treturn value;\n\
\t\t\t}};\n\
\t\t}}"
            ),
        )?;
        let mut s = replace_method(
            &s,
            r"public static Func<T, TResult> Memoize<T, TResult>\(this Func<T, TResult> func\)",
            &format!(
                "\t\tpublic static Func<T, TResult> Memoize<T, TResult>(this Func<T, TResult> func) {TAG}\n\
\t\t{{\n\
\t\t\tDictionary<T, TResult> dic = new Dictionary<T, TResult>();\n\
\t\t\treturn (T n) =>\n\
\t\t\t{{\n\
\t\t\t\tTResult result;\n\
\t\t\t\tif (!dic.TryGetValue(n, out result))\n\
\t\t\t\t{{\n\
\t\t\t\t\tresult = func(n);\n\
\t\t\t\t\tdic.Add(n, result);\n\
\t\t\t\t}}\n\
\t\t\t\treturn result;\n\
\t\t\t}};\n\
\t\t}}"
            ),
        )?;
        for cg in [
            "private sealed class CG__c__DisplayClass0_0<TResult>",
            "private sealed class CG__c__DisplayClass1_0<T, TResult>",
        ] {
            s = remove_type(&s, cg)?;
        }
        tree.set(p, s);
    }

    Ok((
        0,
        "142: ImmutableHashSet<T> x3, StringExtensions.CalculateLevenshteinDistance, DelegateExtensions.Memoize x2".to_string(),
    ))
}
