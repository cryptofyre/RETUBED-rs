use crate::lib_helpers::{replace_method, resolve_or_literal};
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Result};

const TAG: &str = "// REPAIRED (port/REPAIRS.md #182)";
const ASM: &str = "BrewedInk.MarkdownSupport.Highlight";
const D: &str = "BrewedInk.MarkdownSupport.Highlight/Highlight/";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    if !tree.has_assembly(ASM) {
        return Ok((
            0,
            "182: no BrewedInk.MarkdownSupport.Highlight in the tree".into(),
        ));
    }

    let engine_new = format!(
        "\t\tprivate string ElementMatchHandler(Definition definition, Match match) {TAG}: the machine code at 0x4A8D01C\n\
\t\t{{\n\
\t\t\tif (definition == null)\n\
\t\t\t{{\n\
\t\t\t\tthrow new ArgumentNullException(\"definition\");\n\
\t\t\t}}\n\
\t\t\tif (match == null)\n\
\t\t\t{{\n\
\t\t\t\tthrow new ArgumentNullException(\"match\");\n\
\t\t\t}}\n\
\t\t\tPattern pattern = definition.Patterns.First((KeyValuePair<string, Pattern> x) => match.Groups[x.Key].Success).Value;\n\
\t\t\tif (pattern != null)\n\
\t\t\t{{\n\
\t\t\t\tif (pattern is BlockPattern)\n\
\t\t\t\t{{\n\
\t\t\t\t\treturn ProcessBlockPatternMatch(definition, (BlockPattern)pattern, match);\n\
\t\t\t\t}}\n\
\t\t\t\tif (pattern is MarkupPattern)\n\
\t\t\t\t{{\n\
\t\t\t\t\treturn ProcessMarkupPatternMatch(definition, (MarkupPattern)pattern, match);\n\
\t\t\t\t}}\n\
\t\t\t\tif (pattern is WordPattern)\n\
\t\t\t\t{{\n\
\t\t\t\t\treturn ProcessWordPatternMatch(definition, (WordPattern)pattern, match);\n\
\t\t\t\t}}\n\
\t\t\t}}\n\
\t\t\treturn match.Value;\n\
\t\t}}"
    );

    let def_new = format!(
        "\t\tpublic string GetRegexPattern() {TAG}: the machine code at 0x4A8BE44\n\
\t\t{{\n\
\t\t\tStringBuilder allExpressions = new StringBuilder();\n\
\t\t\tStringBuilder blockExpressions = new StringBuilder();\n\
\t\t\tStringBuilder markupExpressions = new StringBuilder();\n\
\t\t\tStringBuilder wordExpressions = new StringBuilder();\n\
\t\t\tforeach (Pattern pattern in Patterns.Values)\n\
\t\t\t{{\n\
\t\t\t\tif (pattern == null)\n\
\t\t\t\t{{\n\
\t\t\t\t\tcontinue;\n\
\t\t\t\t}}\n\
\t\t\t\tif (pattern is BlockPattern)\n\
\t\t\t\t{{\n\
\t\t\t\t\tif (blockExpressions.Length >= 2)\n\
\t\t\t\t\t{{\n\
\t\t\t\t\t\tblockExpressions.Append(\"|\");\n\
\t\t\t\t\t}}\n\
\t\t\t\t\tblockExpressions.AppendFormat(\"(?'{{0}}'{{1}})\", pattern.Name, pattern.GetRegexPattern());\n\
\t\t\t\t}}\n\
\t\t\t\telse if (pattern is MarkupPattern)\n\
\t\t\t\t{{\n\
\t\t\t\t\tif (markupExpressions.Length >= 2)\n\
\t\t\t\t\t{{\n\
\t\t\t\t\t\tmarkupExpressions.Append(\"|\");\n\
\t\t\t\t\t}}\n\
\t\t\t\t\tmarkupExpressions.AppendFormat(\"(?'{{0}}'{{1}})\", pattern.Name, pattern.GetRegexPattern());\n\
\t\t\t\t}}\n\
\t\t\t\telse if (pattern is WordPattern)\n\
\t\t\t\t{{\n\
\t\t\t\t\tif (wordExpressions.Length >= 2)\n\
\t\t\t\t\t{{\n\
\t\t\t\t\t\twordExpressions.Append(\"|\");\n\
\t\t\t\t\t}}\n\
\t\t\t\t\twordExpressions.AppendFormat(\"(?'{{0}}'{{1}})\", pattern.Name, pattern.GetRegexPattern());\n\
\t\t\t\t}}\n\
\t\t\t}}\n\
\t\t\tif (blockExpressions.Length >= 1)\n\
\t\t\t{{\n\
\t\t\t\tallExpressions.AppendFormat(\"(?'blocks'{{0}})+?\", blockExpressions);\n\
\t\t\t}}\n\
\t\t\tif (markupExpressions.Length >= 1)\n\
\t\t\t{{\n\
\t\t\t\tallExpressions.AppendFormat(\"|(?'markup'{{0}})+?\", markupExpressions);\n\
\t\t\t}}\n\
\t\t\tif (wordExpressions.Length >= 1)\n\
\t\t\t{{\n\
\t\t\t\tallExpressions.AppendFormat(\"|(?'words'{{0}})+?\", wordExpressions);\n\
\t\t\t}}\n\
\t\t\treturn allExpressions.ToString();\n\
\t\t}}"
    );

    let word_new = format!(
        "\t\tprivate string GetNonWords() {TAG}: the machine code at 0x4A8C77C\n\
\t\t{{\n\
\t\t\tstring input = string.Join(\"\", Words.ToArray());\n\
\t\t\tList<string> nonWords = new List<string>();\n\
\t\t\tforeach (Match match in Regex.Matches(input, \"\\\\W\").Cast<Match>().Where((Match x) => !nonWords.Contains(x.Value)))\n\
\t\t\t{{\n\
\t\t\t\tnonWords.Add(match.Value);\n\
\t\t\t}}\n\
\t\t\treturn string.Join(\"\", nonWords.ToArray());\n\
\t\t}}"
    );

    let xml_font_new = format!(
        "\t\tprivate Font GetPatternFont(XElement fontElement, Font? defaultFont = null) {TAG}: the machine code at 0x4A8E380\n\
\t\t{{\n\
\t\t\tbool isBold;\n\
\t\t\tbool isItalic;\n\
\t\t\tif (fontElement.GetAttributeValue(\"name\") != null)\n\
\t\t\t{{\n\
\t\t\t\tstring style = fontElement.GetAttributeValue(\"style\");\n\
\t\t\t\tisBold = style.Contains(\"bold\");\n\
\t\t\t\tisItalic = style.Contains(\"italic\") || style.Contains(\"oblique\");\n\
\t\t\t}}\n\
\t\t\telse if (defaultFont.HasValue)\n\
\t\t\t{{\n\
\t\t\t\tisBold = defaultFont.Value.IsBold;\n\
\t\t\t\tisItalic = defaultFont.Value.IsItalic;\n\
\t\t\t}}\n\
\t\t\telse\n\
\t\t\t{{\n\
\t\t\t\tisBold = false;\n\
\t\t\t\tisItalic = false;\n\
\t\t\t}}\n\
\t\t\treturn new Font(isBold, isItalic);\n\
\t\t}}"
    );

    let lines = [(
        format!("{D}Configuration/XmlConfiguration.cs"),
        "A1:201:2:0:76:44c97b400d4b2f1e:075461a59d99b400d780e81a:4f8d19099fa6f1cf6ce23d2f",
        format!(
            "\t\t\treturn (xElement != null) ? GetPatternColors(xElement) : null; {TAG}: 0x4A8E4E0 (`this` stays this)\n"
        ),
    )];

    let edits = [
        (
            format!("{D}Engines/Engine.cs"),
            r"private unsafe string ElementMatchHandler\(Definition definition, Match match\)",
            engine_new,
        ),
        (
            format!("{D}Patterns/Definition.cs"),
            r"public string GetRegexPattern\(\)",
            def_new,
        ),
        (
            format!("{D}Patterns/WordPattern.cs"),
            r"private string GetNonWords\(\)",
            word_new,
        ),
        (
            format!("{D}Configuration/XmlConfiguration.cs"),
            r"private Font GetPatternFont\(XElement fontElement, Font\? defaultFont = null\)",
            xml_font_new,
        ),
    ];

    let mut n = 0i32;
    for (rel, old_spec, new_text) in &lines {
        let s = tree
            .get(rel)
            .ok_or_else(|| anyhow::anyhow!("182: missing file {rel}"))?
            .to_string();
        if s.contains(new_text.as_str()) {
            continue;
        }
        let old = resolve_or_literal(&s, old_spec)?;
        let cnt = s.matches(&old).count();
        if cnt != 1 {
            let preview: String = old_spec.trim().chars().take(70).collect();
            bail!("182: {rel}: expected text x{cnt}: {preview:?}");
        }
        tree.set(rel.clone(), s.replace(&old, new_text));
        n += 1;
    }

    for (rel, rx, new_text) in &edits {
        let s = tree
            .get(rel)
            .ok_or_else(|| anyhow::anyhow!("182: missing file {rel}"))?
            .to_string();
        let first_line = new_text.split('\n').next().unwrap_or("");
        if s.contains(TAG) && s.contains(first_line) {
            continue;
        }
        let updated = replace_method(&s, rx, new_text)
            .map_err(|e| anyhow::anyhow!("182: {rel}: {e}"))?;
        tree.set(rel.clone(), updated);
        n += 1;
    }

    if n == 0 {
        return Ok((0, "182: already applied".into()));
    }
    Ok((0, format!("182: Highlight: {n} edits from the machine code")))
}
