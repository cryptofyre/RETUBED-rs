use crate::lib_helpers::replace_once;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Result};

const TAG: &str = "// REPAIRED (port/REPAIRS.md #297)";

fn patch(
    tree: &mut SourceTree,
    p: &str,
    subs: &[(&str, &str)],
    note_prefixes: &[&str],
    what: &str,
) -> Result<(bool, String)> {
    let Some(orig) = tree.get(p) else {
        return Ok((false, format!("297: {p} not in this tree")));
    };
    if orig.contains(TAG) {
        return Ok((false, format!("297: {p} already applied")));
    }
    let mut s = orig.to_string();
    for &(old, new) in subs {
        let preview: String = old.trim().chars().take(60).collect();
        s = replace_once(&s, old, new, &format!("297: {p} ({preview})"))?;
    }
    let mut lines: Vec<&str> = s.split('\n').collect();
    for &pre in note_prefixes {
        let hits: Vec<usize> = lines
            .iter()
            .enumerate()
            .filter_map(|(n, l)| l.trim_start_matches('\t').starts_with(pre).then_some(n))
            .collect();
        if hits.len() != 1 {
            let preview: String = pre.chars().take(60).collect();
            bail!("297: {p} note x{}: {preview}", hits.len());
        }
        lines.remove(hits[0]);
    }
    tree.set(p, lines.join("\n"));
    Ok((true, format!("297: {what}")))
}

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let mut msgs = Vec::new();

    let (c, m) = patch(
        tree,
        "Footlong/Footlong/NaniteCube.cs",
        &[(
            "\t\t\t\t\t\t\t__Rewind.Effect(\"__Memcpy(__frame(), (*hit.Hits.m_Buffer + (m2 * 120)), 120L)\");\n",
            &format!("\t\t\t\t\t\t\tprojectileEvent = hit.Hits[(int)num2]; {TAG}: memmove(frame, buffer + i * 0x78, 0x78)\n"),
        )],
        &["__Rewind.Note(\"2 part(s) of this method were not recovered: runtime helper Memcpy not translated; Frame value used as data (%50 Add)\");"],
        "NaniteCube.OnHit hit copy",
    )?;
    if c {
    }
    msgs.push(m);

    let (c, m) = patch(
        tree,
        "Footlong/Footlong/PaperTarget.cs",
        &[(
            "\t\t\t\t\t\t__Rewind.Effect(\"__Memcpy(__frame(), (*hitSummary.Hits.m_Buffer + (m2 * 120)), 120L)\");\n",
            &format!("\t\t\t\t\t\tprojectileEvent = hitSummary.Hits[(int)num2]; {TAG}: memmove(frame, buffer + i * 0x78, 0x78)\n"),
        )],
        &["__Rewind.Note(\"2 part(s) of this method were not recovered: runtime helper Memcpy not translated; Frame value used as data (%1466 Add)\");"],
        "PaperTarget.OnHit hit copy",
    )?;
    if c {
    }
    msgs.push(m);

    let (c, m) = patch(
        tree,
        "Footlong/Footlong/SharedUI/GetHitToUISpace.cs",
        &[
            (
                "\t\t\t__Rewind.Effect(\"__Memcpy(__frame(), *hit.Hits.m_Buffer, 120L)\");\n\
\t\t\tif (!(projectileEvent.Importance < _minHitImportance))\n",
                &format!(
                    "\t\t\tprojectileEvent = hit.Hits[0]; {TAG}: memmove(frame, Hits.m_Buffer, 0x78)\n\
\t\t\tif (!(projectileEvent.Importance < _minHitImportance))\n"
                ),
            ),
            (
                "\t\t\t\t__Rewind.Effect(\"__Memcpy(__frame(), *hit.Hits.m_Buffer, 120L)\");\n\
\t\t\t\tVector3 position = projectileEvent2.Position;\n",
                &format!(
                    "\t\t\t\tprojectileEvent2 = hit.Hits[0]; {TAG}: memmove(frame, Hits.m_Buffer, 0x78)\n\
\t\t\t\tVector3 position = projectileEvent2.Position;\n"
                ),
            ),
        ],
        &["__Rewind.Note(\"4 part(s) of this method were not recovered: runtime helper Memcpy not translated; Frame value used as data (%3 Add); Frame value used as data (%1906 Add)\");"],
        "GetHitToUISpace.OnHit hit copies",
    )?;
    if c {
    }
    msgs.push(m);

    let (c, m) = patch(
        tree,
        "Footlong/Footlong/DeathTrigger.cs",
        &[
            (
                "\t\t\t\t__Rewind.Effect(\"__Memset(__frame(), 0L, 316L)\");\n",
                &format!("\t\t\t\tdamage = default; {TAG}: memset(summary + 4, 0, 0x13C) (amount is set before the only use)\n"),
            ),
            (
                "\t\t\t\t\t\t__Rewind.Effect(\"__Memset(__frame(), 0L, 264L)\");\n\
\t\t\t\t\t\t_ = (FixedString128Bytes)asset.ID;\n\
\t\t\t\t\t\t__Rewind.Effect(\"__Memcpy(__frame(), __frame(), 264L)\");\n",
                &format!(
                    "\t\t\t\t\t\tdamage.source = default; {TAG}: memset(source, 0, 0x108)\n\
\t\t\t\t\t\tdamage.source.name = (FixedString128Bytes)asset.ID; {TAG}: memcpy(source + 8, name, 0x80); memcpy(summary + 4, source, 0x108)\n"
                ),
            ),
            (
                "\t\t\t\t__Rewind.Effect(\"__Memcpy(__frame(), __frame(), 316L)\");\n\
\t\t\t\tcomponent.Kill(damage);\n",
                &format!(
                    "\t\t\t\tcomponent.Kill(damage); {TAG}: the memcpy (0x13C) is the by-value argument copy\n"
                ),
            ),
        ],
        &["__Rewind.Note(\"10 part(s) of this method were not recovered: runtime helper Memset not translated; Frame value used as data (%1381 Add)"],
        "DeathTrigger.OnTriggerEnter kill damage",
    )?;
    if c {
    }
    msgs.push(m);

    Ok((0, msgs.join("; ")))
}
