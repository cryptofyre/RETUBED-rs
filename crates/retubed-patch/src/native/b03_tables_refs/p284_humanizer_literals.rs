use crate::lib_helpers::{block_end, build_table_path, read_text_lf};
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Context, Result};
use fancy_regex::Regex as FancyRegex;
use regex::Regex;
use std::collections::{BTreeSet, HashMap};
use std::sync::LazyLock;

const P: &str = "Footlong/Footlong/EnglishObjectiveHumanizer.cs";
const TAG: &str = "// REPAIRED (port/REPAIRS.md #284)";
const EMPTY: &str = "__Rewind.Opaque<long>(\"__statics()\")";

static SLOT_RE: LazyLock<FancyRegex> =
    LazyLock::new(|| crate::lib_helpers::compile_fancy(r#"(?<![\w."])(1[67]\d{7})L?\b"#).unwrap());
static HAS_SLOT_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"1[67]\d{7}|__statics").unwrap());
static LEFTOVER_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"__Rewind\.(Opaque|Effect|Reference)").unwrap());
static LEFTOVER_LIST_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"__Rewind\.\w+<?\w*>?\("[^"]*""#).unwrap());
static NOTE_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"\n\s*__Rewind\.Note\("[^\n]*"\);"#).unwrap());
static INDENT_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\n(\s*)").unwrap());

fn cs_json_lit(text: &str) -> Result<String> {
    // serde_json::to_string leaves non-ASCII UTF-8 unescaped and escapes control chars like
    // Python's json.dumps(text, ensure_ascii=False).
    Ok(serde_json::to_string(text)?)
}

fn rewrite_rhs(expr: &str, slots: &HashMap<i64, String>, where_: &str) -> Result<String> {
    let mut err: Option<anyhow::Error> = None;
    let out = SLOT_RE
        .replace_all(expr, |caps: &fancy_regex::Captures| {
            let n: i64 = caps[1].parse().unwrap();
            match slots.get(&n) {
                Some(txt) => cs_json_lit(txt).unwrap_or_else(|e| {
                    err = Some(e);
                    caps[0].to_string()
                }),
                None => {
                    err = Some(anyhow::anyhow!("284: {where_}: slot {n} not in the table"));
                    caps[0].to_string()
                }
            }
        })
        .into_owned();
    if let Some(e) = err {
        return Err(e);
    }
    Ok(out.replace(EMPTY, "string.Empty"))
}

pub fn run(tree: &mut SourceTree, ctx: &NativeCtx<'_>) -> Result<(i32, String)> {
    let Some(orig) = tree.get(P) else {
        return Ok((0, "284: Footlong not in this tree".to_string()));
    };
    if orig.contains(TAG) {
        return Ok((0, "284: already applied".to_string()));
    }
    let mut s = orig.to_string();

    let table_path = build_table_path(ctx, "284_humanizer_literals", "tsv")?;
    let raw = read_text_lf(&table_path)?;
    let mut slots: HashMap<i64, String> = HashMap::new();
    for line in raw.split('\n') {
        if line.is_empty() {
            continue;
        }
        let (a, t) = line
            .split_once('\t')
            .with_context(|| format!("284: malformed TSV line: {line:?}"))?;
        let key: i64 = a.parse().with_context(|| format!("284: bad slot id {a:?}"))?;
        let val: String =
            serde_json::from_str(t).with_context(|| format!("284: bad JSON for slot {key}"))?;
        slots.insert(key, val);
    }

    let ref_id_asset_new = format!(
        "value = ((asset is GameModeDef gameModeDef) ? gameModeDef.DisplayName : ((AreaDef)asset).DisplayName); {TAG}: [asset + 0x38] = _displayName of both"
    );

    let specs: Vec<(&str, &[&str], Vec<(&str, &str)>)> = vec![
        (
            r"public string HumanizeAction\(",
            &["num"],
            vec![("return __Rewind.Opaque<string>(\"__load8(m0)\");", "return s_num;")],
        ),
        (
            r"private string HumanizeResetAction\(",
            &["num"],
            vec![("return __Rewind.Opaque<string>(\"__load8(conv.u8(m0))\");", "return s_num;")],
        ),
        (
            r"public string HumanizeObjective\(",
            &["num", "num3", "num4"],
            vec![
                ("value = __Rewind.Opaque<string>(\"__load8(m0)\");", "value = s_num;"),
                (
                    "string item = __Rewind.Opaque<string>(\"__load8(m3)\") + objectOrItemDescription;",
                    "string item = s_num3 + objectOrItemDescription;",
                ),
                ("value2 = __Rewind.Opaque<string>(\"__load8(m13)\");", "value2 = s_num4;"),
            ],
        ),
        (
            r"private string HumanizeResetClause\(",
            &["num"],
            vec![
                ("long bits = __Rewind.Opaque<long>(\"__load8(m0)\");", "string resetObject = s_num;"),
                ("__Rewind.Reference<string>(bits)", "resetObject"),
            ],
        ),
        (
            r"private static void AppendRefIDConstraint\(",
            &["num", "num2"],
            vec![
                ("sb.Append(__Rewind.Opaque<string>(\"__load8(m1)\"));", "sb.Append(s_num);"),
                ("sb.Append(__Rewind.Opaque<string>(\"__load8(m3)\"));", "sb.Append(s_num2);"),
                (
                    "value = __Rewind.Opaque<string>(\"__load8(__address(__reference_arithmetic((t11 + 56L))))\");",
                    ref_id_asset_new.as_str(),
                ),
            ],
        ),
        (
            r"private static void AppendMovementConstraint\(",
            &["num"],
            vec![("sb.Append(__Rewind.Opaque<string>(\"__load8(m0)\"));", "sb.Append(s_num);")],
        ),
        (
            r"private static void AppendStatusEffectConstraint\(",
            &["num"],
            vec![("sb.Append(__Rewind.Opaque<string>(\"__load8(m0)\"));", "sb.Append(s_num);")],
        ),
        (
            r"static string GetFormattedDistance\(",
            &["num7"],
            vec![
                (
                    "return text17 + \" meter\" + __Rewind.Opaque<string>(\"__load8(m0)\");",
                    "return text17 + \" meter\" + s_num7;",
                ),
            ],
        ),
        (
            r"static string GetSecondsText\(",
            &["num6"],
            vec![("__Rewind.Opaque<object>(\"__load8(m0)\")", "s_num6")],
        ),
        (
            r"private static void AppendAreaConstraint\(",
            &["num"],
            vec![("sb.Append(__Rewind.Opaque<string>(\"__load8(m0)\"));", "sb.Append(s_num);")],
        ),
        (
            r"private static void AppendSosigConstraint\(",
            &["num", "num2"],
            vec![
                ("long bits = __Rewind.Opaque<long>(\"__load8(m0)\");", "string verb = s_num;"),
                ("__Rewind.Reference<string>(bits)", "verb"),
                ("sb.Append(__Rewind.Opaque<string>(\"__load8(m1)\"));", "sb.Append(s_num2);"),
            ],
        ),
        (
            r"private static void AppendObjectOrItemEquippedConstraint\(",
            &["num", "num2"],
            vec![
                ("sb.Append(__Rewind.Opaque<string>(\"__load8(m0)\"));", "sb.Append(s_num);"),
                (
                    "sb.Append(__Rewind.Opaque<string>(\"__load8(m1)\")).Append(objectOrItemDescription);",
                    "sb.Append(s_num2).Append(objectOrItemDescription);",
                ),
            ],
        ),
        (
            r"private static string GetDefaultResetObject\(",
            &["num"],
            vec![("return __Rewind.Opaque<string>(\"__load8(m0)\");", "return s_num;")],
        ),
        (
            r"private static void AppendItemCategory\(",
            &["num"],
            vec![("sb.Append(__Rewind.Opaque<string>(\"__load8(conv.u8(m0))\"));", "sb.Append(s_num);")],
        ),
        (
            r"private static void AppendItemEra\(",
            &["num"],
            vec![("sb.Append(__Rewind.Opaque<string>(\"__load8(conv.u8(m0))\"));", "sb.Append(s_num);")],
        ),
        (
            r"private static void AppendItemCountry\(",
            &["num"],
            vec![("sb.Append(__Rewind.Opaque<string>(\"__load8(conv.u8(m0))\"));", "sb.Append(s_num);")],
        ),
    ];

    for (sig, vars, uses) in specs {
        let sig_re = Regex::new(sig)?;
        let ms: Vec<_> = sig_re.find_iter(&s).collect();
        if ms.len() != 1 {
            bail!("284: {sig} x{}", ms.len());
        }
        let open_brace = s[ms[0].end()..]
            .find('{')
            .map(|d| ms[0].end() + d)
            .with_context(|| format!("284: missing '{{' for {sig}"))?;
        let end = block_end(&s, open_brace)?;
        let body_orig = &s[open_brace + 1..end - 1];
        let lines: Vec<&str> = body_orig.split('\n').collect();

        let var_res: Vec<(&str, Regex)> = vars
            .iter()
            .map(|&v| {
                (
                    v,
                    Regex::new(&format!(r"^(\s*)(?:long |int )?{v} = (.*)$")).unwrap(),
                )
            })
            .collect();

        let mut changed = 0usize;
        let mut out: Vec<String> = Vec::with_capacity(lines.len());
        let mut k = 0usize;
        while k < lines.len() {
            let line = lines[k];
            let mut hit = false;
            for (v, vre) in &var_res {
                if let Some(m) = vre.captures(line) {
                    let ind = &m[1];
                    let mut stmt = m[2].to_string();
                    while !stmt.trim_end().ends_with(';') {
                        k += 1;
                        if k >= lines.len() {
                            bail!("284: {sig}: unterminated assignment for {v}");
                        }
                        stmt.push('\n');
                        stmt.push_str(lines[k]);
                    }
                    if !HAS_SLOT_RE.is_match(&stmt) {
                        break;
                    }
                    let rewritten = rewrite_rhs(&stmt, &slots, sig)?;
                    out.push(format!("{ind}s_{v} = {rewritten} {TAG}"));
                    changed += 1;
                    hit = true;
                    break;
                }
            }
            if !hit {
                out.push(line.to_string());
            }
            k += 1;
        }

        let mut body = out.join("\n");
        if changed == 0 {
            bail!("284: {sig}: no selection assignments found");
        }
        for (old, new) in uses {
            if !body.contains(old) {
                bail!("284: {sig}: use site {old:?} x0");
            }
            body = body.replace(old, new);
        }
        if LEFTOVER_RE.is_match(&body) {
            let left: BTreeSet<String> = LEFTOVER_LIST_RE
                .find_iter(&body)
                .map(|m| m.as_str().to_string())
                .collect();
            let list: Vec<String> = left.into_iter().collect();
            bail!("284: {sig}: placeholders left: {}", list.join(", "));
        }

        body = NOTE_RE.replace_all(&body, "").into_owned();
        let first_nl = body
            .find('\n')
            .with_context(|| format!("284: {sig}: no newline in body"))?;
        let ind = INDENT_RE
            .captures(&body[first_nl..])
            .map(|c| c[1].to_string())
            .unwrap_or_default();
        let decl_vars = vars
            .iter()
            .map(|v| format!("s_{v} = null"))
            .collect::<Vec<_>>()
            .join(", ");
        let decl = format!(
            "{ind}string {decl_vars}; {TAG}: the selected literal (was a slot number)"
        );
        body = format!("{}\n{decl}{}", &body[..first_nl], &body[first_nl..]);
        s = format!("{}{body}{}", &s[..open_brace + 1], &s[end - 1..]);
    }

    let old_prefix = "stringBuilder.Append(__Rewind.Opaque<string>(\"__load8(__load8(((t67 <u 4) ? ((conv.i8(t67) << 3) + 165289232L) : __undefined())))\"));";
    let prefix_cnt = s.matches(old_prefix).count();
    if prefix_cnt != 1 {
        bail!("284: item set prefix x{prefix_cnt}");
    }
    let new_prefix = format!(
        "stringBuilder.Append(((uint)num < 4u) ? new string[4] {{ \"real \", \"grounded-fictional \", \"science fiction \", \"meme \" }}[num] : string.Empty); {TAG}: table 0x9DA1D10[_set - 1] (relocs: 4 literal slots), else String.Empty"
    );
    s = s.replace(old_prefix, &new_prefix);

    let old_note = "\t\t\t__Rewind.Note(\"2 part(s) of this method were not recovered: load: address without a typed base\");\n\t\t\tif ((bool)constraint.itemDef)";
    let note_cnt = s.matches(old_note).count();
    if note_cnt != 1 {
        bail!("284: description note x{note_cnt}");
    }
    s = s.replace(old_note, "\t\t\tif ((bool)constraint.itemDef)");

    tree.set(P.to_string(), s);
    Ok((
        0,
        "284: EnglishObjectiveHumanizer selected literals in 17 methods".to_string(),
    ))
}
