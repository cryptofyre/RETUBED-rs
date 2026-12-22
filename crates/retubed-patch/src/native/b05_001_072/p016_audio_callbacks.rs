use crate::lib_helpers::resolve_required;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Context, Result};
use fancy_regex::{Captures, Regex as FancyRegex};
use regex::{NoExpand, Regex};

const REL: &str = "Footlong/Audio.cs";
const LOAD_BANK_HEADER_ANCHOR: &str =
    "A1:313:4:0:81:460b5f4f2f293212:0e2853acf30cf60cb4f164f3:31a643e98e1ee89f5ba430d7";

fn fancy_replace_all_count<F>(re: &FancyRegex, text: &str, mut f: F) -> Result<(String, usize)>
where
    F: FnMut(&Captures<'_>) -> String,
{
    let mut out = String::with_capacity(text.len());
    let mut last = 0usize;
    let mut pos = 0usize;
    let mut count = 0usize;
    while let Some(caps) = re.captures_from_pos(text, pos)? {
        let m = caps.get(0).unwrap();
        out.push_str(&text[last..m.start()]);
        out.push_str(&f(&caps));
        last = m.end();
        pos = m.end().max(pos + 1);
        count += 1;
    }
    out.push_str(&text[last..]);
    Ok((out, count))
}

fn sub1(s: &mut String, old: &str, new_text: &str) -> Result<()> {
    if s.matches(old).count() != 1 {
        let preview: String = old.chars().take(60).collect();
        bail!("016: anchor {preview}");
    }
    *s = s.replace(old, new_text);
    Ok(())
}

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let s = tree
        .get(REL)
        .with_context(|| format!("016: missing {REL}"))?
        .to_string();
    if s.contains("REPAIRED (port/REPAIRS.md #016)") {
        return Ok((0, "016: already applied".into()));
    }

    let re_a = crate::lib_helpers::compile_fancy(
        r"(?P<ind>[ \t]*)if \(\(\(int\)\(nint\)(?P<g>\w+)\.handle & 1\) == 0\)\s*\{\s*(?P<x>\w+) = __Rewind\.Reference<object>\(\*\(long\*\)\(void\*\)(?P=g)\.handle\);\s*\}\s*else\s*\{\s*object (?P<t>\w+) = GCHandle\.GetTarget\((?P=g)\.handle\);\s*(?P=x) = (?P=t);\s*\}",
    )?;
    let re_b = crate::lib_helpers::compile_fancy(
        r"(?P<ind>[ \t]*)if \(\(\(int\)\(nint\)(?P<g>\w+)\.handle & 1\) == 0\)\s*\{\s*long (?P<n>\w+) = \*\(long\*\)\(void\*\)(?P=g)\.handle;\s*if \((?P=n) != 0L\)\s*\{\s*(?P<x>\w+) = __Rewind\.Reference<object>\((?P=n)\);\s*goto (?P<L>\w+);\s*\}\s*\}\s*else\s*\{\s*object (?P<t>\w+) = GCHandle\.GetTarget\((?P=g)\.handle\);\s*if \((?P=t) != null\)\s*\{\s*(?P=x) = (?P=t);\s*goto (?P=L);\s*\}\s*\}",
    )?;

    let (s, na) = fancy_replace_all_count(&re_a, &s, |caps| {
        let ind = caps.name("ind").unwrap().as_str();
        let x = caps.name("x").unwrap().as_str();
        let g = caps.name("g").unwrap().as_str();
        format!("{ind}{x} = {g}.Target;")
    })?;
    let (mut s, nb) = fancy_replace_all_count(&re_b, &s, |caps| {
        let ind = caps.name("ind").unwrap().as_str();
        let t = caps.name("t").unwrap().as_str();
        let g = caps.name("g").unwrap().as_str();
        let x = caps.name("x").unwrap().as_str();
        let l = caps.name("L").unwrap().as_str();
        format!(
            "{ind}object {t} = {g}.Target;\n{ind}if ({t} != null)\n{ind}{{\n{ind}\t{x} = {t};\n{ind}\tgoto {l};\n{ind}}}"
        )
    })?;

    if na + nb != 8 || s.contains("GCHandle.GetTarget") {
        bail!("016: GCHandle folds {na}+{nb}");
    }

    sub1(
        &mut s,
        "\t\t\t__Rewind.Effect(\"__call_indirect(__vtable(), m1, __vtable(), 0L, 0L)\");\n\t\t\t((Stream)obj2).Dispose();",
        "\t\t\t((Stream)obj2).Close();\n\t\t\t((Stream)obj2).Dispose();",
    )?;
    sub1(
        &mut s,
        "\t\t\tif (0 > (int)numBytes)\n\t\t\t{\n\t\t\t\tSystem.ThrowHelper.ThrowArgumentOutOfRangeException();\n\t\t\t}\n\t\t\tnum2 = __Rewind.Opaque<long>(\"__call_indirect(__vtable(), m1, buffer, conv.u8(numBytes), __vtable())\");",
        "\t\t\tnum2 = ((Stream)obj2).Read(new Span<byte>((void*)buffer, (int)numBytes));",
    )?;
    sub1(
        &mut s,
        "\t\t\t__Rewind.Effect(\"__call_indirect(__vtable(), m1, conv.u8(pos), 0L, __vtable())\");",
        "\t\t\t((Stream)obj2).Seek(pos, SeekOrigin.Begin);",
    )?;

    let lb = Regex::new(
        r"\(\(Audio\)(?:__Rewind\.Reference<Audio>\(flag \? 1 : 0\)|this)\.GetBankLanguage\(\)\)\.LoadBankInternal\(bank, FmodBankLanguage\.English\);",
    )?;
    if lb.find_iter(&s).count() != 1 {
        bail!("016: LoadBank anchor");
    }
    let s = lb
        .replace_all(
            &s,
            NoExpand(
                "LoadBankInternal(bank, GetBankLanguage()); // REPAIRED (port/REPAIRS.md #016): receiver/argument crossed in x0",
            ),
        )
        .into_owned();

    let hdr_old = resolve_required(&s, LOAD_BANK_HEADER_ANCHOR, "016: LoadBank header")?;
    let s = s.replace(&hdr_old, "\tpublic void LoadBank(FmodBankDef bank)\n\t{\n");

    let note_re = Regex::new(
        r#"([ \t]*)__Rewind\.Note\("3 part\(s\) of this method were not recovered: virtual slot \d+ not found on object;[^\n]*\n"#,
    )?;
    let s = note_re
        .replace_all(&s, |caps: &regex::Captures<'_>| {
            format!(
                "{}// REPAIRED (port/REPAIRS.md #016): Stream virtual call + inlined GCHandle.Target restored.\n",
                &caps[1]
            )
        })
        .into_owned();

    if s.matches("REPAIRED (port/REPAIRS.md #016)").count() != 4 {
        bail!(
            "016: expected 4 REPAIRED markers, found {}",
            s.matches("REPAIRED (port/REPAIRS.md #016)").count()
        );
    }

    tree.set(REL, s);
    Ok((0,
        format!("016: applied (GCHandle.Target folds {na} plain + {nb} null-checked)"),
    ))
}
