use crate::lib_helpers::{replace_method, resolve_spec};
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Context, Result};
use fancy_regex::Regex as FancyRegex;
use regex::Regex;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;

const ROOT: &str = "I2.Runtime";
const LOC: &str = "I2.Runtime/I2/Loc";

static CMP_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"System\.OrdinalCaseSensitiveComparer (\w+) = \(System\.OrdinalCaseSensitiveComparer\)StringComparer\.Ordinal;",
    )
    .unwrap()
});
static CLEAR_RE: LazyLock<FancyRegex> = LazyLock::new(|| {
    crate::lib_helpers::compile_fancy(
        r"int (\w+) = (?:global::Footlong\.PortCompat\.PortRaw_\w+\.Of\((\w+)\)|(\w+))\._version;\n([ \t]*)(?:global::Footlong\.PortCompat\.PortRaw_\w+\.Of\((\w+)\)|(\w+))\._size = 0;\n[ \t]*(?:global::Footlong\.PortCompat\.PortRaw_\w+\.Of\((\w+)\)|(\w+))\._version = \1 \+ 1;\n",
    )
    .unwrap()
});
static ACLEAR_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"[ \t]*Array\.Clear\((?:global::Footlong\.PortCompat\.PortRaw_\w+\.Of\((\w+)\)|(\w+))\._items, 0, \w+\);\n",
    )
    .unwrap()
});
static CGNEW_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"new (CG_\w+_d__\d+)\(\);").unwrap());
static IENUM_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"return (System\.Collections\.Generic\.IEnumerable<[\w.]+>)\.GetEnumerator\(\);")
        .unwrap()
});

static LOC_PREFIX_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r#"MainTranslation = \(num2 == 0 \? ref TermPrefix : ref \*\(string\*\)__Rewind\.Opaque<long>\("__statics\(\)"\)\) \+ __Rewind\.Opaque<string>\("[^"]*TermPrefix\)\)"\);"#,
    )
    .unwrap()
});
static LOC_SUFFIX_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r#"MainTranslation = __Rewind\.Opaque<string>\("[^"]*TermSuffix\)\)"\) \+ \(num2 == 0 \? ref TermSuffix : ref \*\(string\*\)__Rewind\.Opaque<long>\("__statics\(\)"\)\);"#,
    )
    .unwrap()
});
static UITEXT_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\(\(LocalizeTarget_UnityUI_Text\)alignment2?\)\.InitAlignment").unwrap());
static JSON_LIST_DEL_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"\t\t\t(?:enumerator|global::Footlong\.PortCompat\.PortRaw_\w+\.Of\(ref enumerator\))\._list = null;\n",
    )
    .unwrap()
});
static JSON_LIST_READ_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"List<JSONNode> list2 = (?:enumerator|global::Footlong\.PortCompat\.PortRaw_\w+\.Of\(ref enumerator\))\._list;",
    )
    .unwrap()
});
static UNLOAD_DISPOSE_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(\n[ \t]*)__Rewind\.Effect\("__native_0x43C4968\([^\n]*\n"#).unwrap()
});

const JSONDATA_SERIALIZE: &str = "\t\tpublic override void Serialize(BinaryWriter aWriter)\n\
\t\t{\n\
\t\t\t// REPAIRED (port/REPAIRS.md #102): the BinaryWriter.Write calls Rewind left as an indirect call\n\
\t\t\tJSONData jSONData = new JSONData(\"\");\n\
\t\t\tjSONData.AsInt = AsInt;\n\
\t\t\tif (jSONData.m_Data == m_Data)\n\
\t\t\t{\n\
\t\t\t\taWriter.Write((byte)4);\n\
\t\t\t\taWriter.Write(AsInt);\n\
\t\t\t\treturn;\n\
\t\t\t}\n\
\t\t\tjSONData.AsFloat = AsFloat;\n\
\t\t\tif (jSONData.m_Data == m_Data)\n\
\t\t\t{\n\
\t\t\t\taWriter.Write((byte)7);\n\
\t\t\t\taWriter.Write(AsFloat);\n\
\t\t\t\treturn;\n\
\t\t\t}\n\
\t\t\tjSONData.AsDouble = AsDouble;\n\
\t\t\tif (jSONData.m_Data == m_Data)\n\
\t\t\t{\n\
\t\t\t\taWriter.Write((byte)5);\n\
\t\t\t\taWriter.Write(AsDouble);\n\
\t\t\t\treturn;\n\
\t\t\t}\n\
\t\t\tjSONData.AsBool = AsBool;\n\
\t\t\tif (!(jSONData.m_Data == m_Data))\n\
\t\t\t{\n\
\t\t\t\taWriter.Write((byte)3);\n\
\t\t\t\taWriter.Write(m_Data);\n\
\t\t\t\treturn;\n\
\t\t\t}\n\
\t\t\taWriter.Write((byte)6);\n\
\t\t\taWriter.Write(AsBool);\n\
\t\t}\n";

const TRANSLATE: &str = "\t\tpublic static void Translate(string text, string LanguageCodeFrom, string LanguageCodeTo, fnOnTranslated OnTranslationReady)\n\
\t\t{\n\
\t\t\t// REPAIRED (port/REPAIRS.md #102): the callback invocations Rewind left as indirect calls\n\
\t\t\tLocalizationManager.InitializeIfNeeded();\n\
\t\t\tif (!CanTranslate())\n\
\t\t\t{\n\
\t\t\t\tOnTranslationReady(null, \"WebService is not set correctly or needs to be reinstalled\");\n\
\t\t\t\treturn;\n\
\t\t\t}\n\
\t\t\tif (LanguageCodeTo == LanguageCodeFrom)\n\
\t\t\t{\n\
\t\t\t\tOnTranslationReady(text, null);\n\
\t\t\t\treturn;\n\
\t\t\t}\n\
\t\t\tDictionary<string, TranslationQuery> queries = new Dictionary<string, TranslationQuery>(StringComparer.Ordinal);\n\
\t\t\tif (string.IsNullOrEmpty(LanguageCodeTo))\n\
\t\t\t{\n\
\t\t\t\tOnTranslationReady(string.Empty, null);\n\
\t\t\t\treturn;\n\
\t\t\t}\n\
\t\t\tCreateQueries(text, LanguageCodeFrom, LanguageCodeTo, queries);\n\
\t\t\tTranslate(queries, (Dictionary<string, TranslationQuery> results, string error) =>\n\
\t\t\t{\n\
\t\t\t\tif (string.IsNullOrEmpty(error) && results.Count != 0)\n\
\t\t\t\t{\n\
\t\t\t\t\tOnTranslationReady(RebuildTranslation(text, queries, LanguageCodeTo), null);\n\
\t\t\t\t}\n\
\t\t\t\telse\n\
\t\t\t\t{\n\
\t\t\t\t\tOnTranslationReady(null, error);\n\
\t\t\t\t}\n\
\t\t\t}, usePOST: false);\n\
\t\t}\n";

const SET_PARAM: &str = "\t\tpublic void SetParameterValue(string ParamName, string ParamValue, bool localize = true)\n\
\t\t{\n\
\t\t\t// REPAIRED (port/REPAIRS.md #102): the inlined List<ParamValue>.Add\n\
\t\t\tList<ParamValue> list = _Params;\n\
\t\t\tint count = list.Count;\n\
\t\t\tbool found = false;\n\
\t\t\tfor (int num = 0; num < count; num++)\n\
\t\t\t{\n\
\t\t\t\tif (_Params[num].Name == ParamName)\n\
\t\t\t\t{\n\
\t\t\t\t\tParamValue value = default;\n\
\t\t\t\t\tvalue.Name = _Params[num].Name;\n\
\t\t\t\t\tvalue.Value = ParamValue;\n\
\t\t\t\t\t_Params[num] = value;\n\
\t\t\t\t\tfound = true;\n\
\t\t\t\t\tbreak;\n\
\t\t\t\t}\n\
\t\t\t}\n\
\t\t\tif (!found)\n\
\t\t\t{\n\
\t\t\t\tParamValue item = default;\n\
\t\t\t\titem.Name = ParamName;\n\
\t\t\t\titem.Value = ParamValue;\n\
\t\t\t\t_Params.Add(item);\n\
\t\t\t}\n\
\t\t\tif (localize)\n\
\t\t\t{\n\
\t\t\t\tOnLocalize();\n\
\t\t\t}\n\
\t\t}\n";

const FIXLINE: &str = "\t\tinternal static string FixLine(string str)\n\
\t\t{\n\
\t\t\t// PORT (port/REPAIRS.md #102): Arabic letter shaping not recovered (16 gaps) - the line is returned unshaped\n\
\t\t\treturn str;\n\
\t\t}\n";

const FALLBACK: &str = "\t\tpublic virtual string GetFallbackSpecialization(string specialization)\n\
\t\t{\n\
\t\t\t// REPAIRED (port/REPAIRS.md #102): TryGetValue's out value / the \"Any\" literal Rewind left as a frame load\n\
\t\t\tif (mSpecializationsFallbacks == null)\n\
\t\t\t{\n\
\t\t\t\tInitializeSpecializations();\n\
\t\t\t}\n\
\t\t\tstring value;\n\
\t\t\treturn mSpecializationsFallbacks.TryGetValue(specialization, out value) ? value : \"Any\";\n\
\t\t}\n";

fn bump(stats: &mut BTreeMap<&'static str, usize>, k: &'static str, n: usize) {
    *stats.entry(k).or_insert(0) += n;
}

fn sub1(
    s: &str,
    old: &str,
    new: &str,
    tag: &'static str,
    stats: &mut BTreeMap<&'static str, usize>,
) -> Result<String> {
    if !s.contains(old) {
        bail!("102: {tag}: text not found");
    }
    bump(stats, tag, 1);
    Ok(s.replacen(old, new, 1))
}

fn edit<F>(tree: &mut SourceTree, rel: &str, f: F) -> Result<()>
where
    F: FnOnce(String) -> Result<String>,
{
    let full = format!("{LOC}/{rel}");
    let orig = tree
        .get(&full)
        .with_context(|| format!("102: missing {full}"))?
        .to_string();
    let updated = f(orig.clone())?;
    if updated != orig {
        tree.set(full, updated);
    }
    Ok(())
}

pub fn run(tree: &mut SourceTree, _ctx: &NativeCtx<'_>) -> Result<(i32, String)> {
    if !tree.has_assembly(ROOT) {
        return Ok((0, "102: no I2.Runtime in the tree".to_string()));
    }

    let mut stats: BTreeMap<&'static str, usize> = BTreeMap::new();

    // Tree-wide (I2.Runtime only)
    for rel in tree.assembly_paths(ROOT) {
        let orig = tree.get(&rel).unwrap().to_string();
        let mut s = orig.clone();

        let mut cmp_n = 0usize;
        s = CMP_RE
            .replace_all(&s, |c: &regex::Captures| {
                cmp_n += 1;
                format!("StringComparer {} = StringComparer.Ordinal;", &c[1])
            })
            .into_owned();
        bump(&mut stats, "comparer", cmp_n);

        let mut cleared: BTreeSet<String> = BTreeSet::new();
        let mut clear_n = 0usize;
        s = CLEAR_RE
            .replace_all(&s, |c: &fancy_regex::Captures| {
                let lst = c
                    .get(2)
                    .or_else(|| c.get(3))
                    .map(|m| m.as_str())
                    .unwrap_or("");
                cleared.insert(lst.to_string());
                clear_n += 1;
                format!("{}{lst}.Clear();\n", &c[4])
            })
            .into_owned();
        bump(&mut stats, "list_clear", clear_n);

        s = ACLEAR_RE
            .replace_all(&s, |c: &regex::Captures| {
                let lst = c
                    .get(1)
                    .or_else(|| c.get(2))
                    .map(|m| m.as_str())
                    .unwrap_or("");
                if cleared.contains(lst) {
                    String::new()
                } else {
                    c[0].to_string()
                }
            })
            .into_owned();

        let mut cg_n = 0usize;
        s = CGNEW_RE
            .replace_all(&s, |c: &regex::Captures| {
                cg_n += 1;
                format!("new {}(0);", &c[1])
            })
            .into_owned();
        bump(&mut stats, "iterator_ctor", cg_n);

        let mut ie_n = 0usize;
        s = IENUM_RE
            .replace_all(&s, |c: &regex::Captures| {
                ie_n += 1;
                format!("return (({})this).GetEnumerator();", &c[1])
            })
            .into_owned();
        bump(&mut stats, "ienumerable_this", ie_n);

        if s != orig {
            tree.set(rel, s);
        }
    }

    // Localize.cs
    edit(tree, "Localize.cs", |s| {
        let s = LOC_PREFIX_RE
            .replace_all(
                &s,
                "MainTranslation = (num2 == 0) ? (TermPrefix + MainTranslation) : (MainTranslation + TermPrefix);",
            )
            .into_owned();
        let s = LOC_SUFFIX_RE
            .replace_all(
                &s,
                "MainTranslation = (num2 == 0) ? (MainTranslation + TermSuffix) : (TermSuffix + MainTranslation);",
            )
            .into_owned();
        sub1(
            &s,
            "return string.IsNullOrEmpty(value) ? ref mTerm : ref *(string*)__Rewind.Opaque<long>(\"__frame()\");",
            "return string.IsNullOrEmpty(value) ? mTerm : value;",
            "localize_main_targets",
            &mut stats,
        )
    })?;

    // LocalizeTarget_UnityUI_Text.cs
    edit(tree, "LocalizeTarget_UnityUI_Text.cs", |s| {
        let cnt = s.matches("((LocalizeTarget_UnityUI_Text)alignment").count();
        bump(&mut stats, "uitext_this", cnt);
        Ok(UITEXT_RE.replace_all(&s, "InitAlignment").into_owned())
    })?;

    // LanguageSourceData.cs (Import_Google)
    edit(tree, "LanguageSourceData.cs", |s| {
        sub1(
            &s,
            "{(!ForceUpdate ? ref System.Runtime.CompilerServices.Unsafe.As<string, object>(ref Google_LastUpdatedVersion) : ref *(object*)174258616L)}",
            "{(!ForceUpdate ? Google_LastUpdatedVersion : \"0\")}",
            "google_version",
            &mut stats,
        )
    })?;

    // HindiFixer.cs
    edit(tree, "HindiFixer.cs", |s| {
        sub1(
            &s,
            "ref char reference3 = '\\0';",
            "char reference3Init = '\\0';\n\t\t\t\t\tref char reference3 = ref reference3Init;",
            "hindi_ref",
            &mut stats,
        )
    })?;

    // SimpleJSON/JSONArray.cs
    edit(tree, "SimpleJSON/JSONArray.cs", |s| {
        let mut n = 0usize;
        let s = JSON_LIST_DEL_RE
            .replace(&s, |_c: &regex::Captures| {
                n += 1;
                ""
            })
            .into_owned();
        bump(&mut stats, "json_landing_pad", n);
        let mut k = 0usize;
        let s = JSON_LIST_READ_RE
            .replace(&s, |_c: &regex::Captures| {
                k += 1;
                "List<JSONNode> list2 = null;"
            })
            .into_owned();
        bump(&mut stats, "json_landing_pad", k);
        if n == 0 || k == 0 {
            bail!("102: json_landing_pad: text not found");
        }
        sub1(
            &s,
            "\t\t\tthrow list2;",
            "\t\t\tthrow new InvalidOperationException();",
            "json_landing_pad",
            &mut stats,
        )
    })?;

    // SimpleJSON/JSONClass.cs
    edit(tree, "SimpleJSON/JSONClass.cs", |s| {
        let anchor = "A1:99:1:6:86:271893eba440f82a:271893eba440f82a49905c77:84abc4e8b7f7416d570e170d";
        let resolved = resolve_spec(&s, anchor)?
            .with_context(|| "102: json_dict_enumerator anchor not found")?;
        let i = s
            .find(&resolved)
            .with_context(|| "102: json_dict_enumerator anchor text not found")?;
        let j_rel = s[i..]
            .find("_getEnumeratorRetType;")
            .with_context(|| "102: _getEnumeratorRetType; not found")?;
        let j_nl = s[i + j_rel..]
            .find('\n')
            .with_context(|| "102: newline after _getEnumeratorRetType; not found")?;
        let j = i + j_rel + j_nl + 1;
        bump(&mut stats, "json_dict_enumerator", 1);
        Ok(format!(
            "{}CG__7__wrap1 = jSONClass.m_Dict.GetEnumerator();\n{}",
            &s[..i],
            &s[j..]
        ))
    })?;

    // SimpleJSON/JSONData.cs
    edit(tree, "SimpleJSON/JSONData.cs", |s| {
        bump(&mut stats, "json_serialize", 1);
        replace_method(
            &s,
            r"public unsafe override void Serialize\(BinaryWriter aWriter\)",
            JSONDATA_SERIALIZE,
        )
    })?;

    // GoogleTranslation.cs
    edit(tree, "GoogleTranslation.cs", |s| {
        bump(&mut stats, "google_translate", 1);
        replace_method(
            &s,
            r"public static void Translate\(string text, string LanguageCodeFrom, string LanguageCodeTo, fnOnTranslated OnTranslationReady\)",
            TRANSLATE,
        )
    })?;

    // LocalizationParamsManager.cs
    edit(tree, "LocalizationParamsManager.cs", |s| {
        bump(&mut stats, "set_parameter", 1);
        replace_method(
            &s,
            r"public void SetParameterValue\(string ParamName, string ParamValue, bool localize = true\)",
            SET_PARAM,
        )
    })?;

    // RTLFixerTool.cs
    edit(tree, "RTLFixerTool.cs", |s| {
        bump(&mut stats, "rtl_fixline_passthrough", 1);
        replace_method(&s, r"internal static string FixLine\(string str\)", FIXLINE)
    })?;

    // BaseSpecializationManager.cs
    edit(tree, "BaseSpecializationManager.cs", |s| {
        bump(&mut stats, "fallback_specialization", 1);
        replace_method(
            &s,
            r"public virtual string GetFallbackSpecialization\(string specialization\)",
            FALLBACK,
        )
    })?;

    // LanguageSourceData.cs (UnloadLanguage)
    edit(tree, "LanguageSourceData.cs", |s| {
        bump(&mut stats, "unload_dispose", 1);
        Ok(UNLOAD_DISPOSE_RE
            .replace(&s, "${1}enumerator.Dispose();\n")
            .into_owned())
    })?;

    let stats_str = stats
        .iter()
        .map(|(k, v)| format!("'{k}': {v}"))
        .collect::<Vec<_>>()
        .join(", ");
    Ok((0, format!("102: I2.Runtime repairs {{{stats_str}}}")))
}
