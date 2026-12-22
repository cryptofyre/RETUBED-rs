use crate::lib_helpers::replace_once;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Result};

const TAG: &str = "// REPAIRED (port/REPAIRS.md #299)";

fn patch(
    tree: &mut SourceTree,
    p: &str,
    subs: &[(&str, &str)],
    note_prefixes: &[&str],
    what: &str,
) -> Result<(bool, String)> {
    let Some(orig) = tree.get(p) else {
        return Ok((false, format!("299: {p} not in this tree")));
    };
    if orig.contains(TAG) {
        return Ok((false, format!("299: {p} already applied")));
    }
    let mut s = orig.to_string();
    for &(old, new) in subs {
        let preview: String = old.trim().chars().take(70).collect();
        s = replace_once(&s, old, new, &format!("299: {p} ({preview})"))?;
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
            bail!("299: {p} note x{}: {preview}", hits.len());
        }
        lines.remove(hits[0]);
    }
    tree.set(p, lines.join("\n"));
    Ok((true, format!("299: {what}")))
}

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let mut msgs = Vec::new();

    let (c, m) = patch(
        tree,
        "Footlong/Footlong/SecurityRoom.cs",
        &[(
            "\t\t\t\t__Rewind.Reference<TakeAndHoldLevel>(flag ? 1 : 0).SecurityRoomUnlocked();\n",
            &format!("\t\t\t\tTakeAndHoldLevel.I.SecurityRoomUnlocked(); {TAG}: x0 (op_Implicit's bool) is never read by SecurityRoomUnlocked\n"),
        )],
        &[],
        "SecurityRoom.Unlock",
    )?;
    if c {
    }
    msgs.push(m);

    let (c, m) = patch(
        tree,
        "Footlong/MenuTextInput.cs",
        &[(
            "\t\tif (!__Rewind.Reference<string>(inputText.Length).Equals((object)null))\n",
            &format!("\t\tif (inputText.Length != 0) {TAG}: ldr w8, [inputText, #0x10]; cbz w8\n"),
        )],
        &[],
        "MenuTextInput.OnValueChanged",
    )?;
    if c {
    }
    msgs.push(m);

    let (c, m) = patch(
        tree,
        "Footlong/SL_Category.cs",
        &[
            (
                "\t\tif (!__Rewind.Reference<string>(categoryID.mTerm.Length).Equals((object)null) || lessonIDs.Length != 0)\n",
                &format!("\t\tif (categoryID.mTerm.Length != 0 || lessonIDs.Length != 0) {TAG}: 0x4D31428..0x4D31444\n"),
            ),
            (
                "\t\t\t\t\t\t\t\t\t\tlong bits = __Rewind.Opaque<long>(\"__load8(__address(__reference_arithmetic((local46.get_Current() + 40L))))\");\n\
\t\t\t\t\t\t\t\t\t\tLocalizedString subCategoryID2 = lessonDefinition4.subCategoryID;\n\
\t\t\t\t\t\t\t\t\t\tif (!(__Rewind.Reference<string>(bits) == subCategoryID2))\n",
                &format!(
                    "\t\t\t\t\t\t\t\t\t\tstring bits = enumerator.Current.lessonID; {TAG}: SL_LessonButton + 0x28 (0x4D31698)\n\
\t\t\t\t\t\t\t\t\t\tLocalizedString subCategoryID2 = lessonDefinition4.subCategoryID;\n\
\t\t\t\t\t\t\t\t\t\tif (!(bits == subCategoryID2))\n"
                ),
            ),
        ],
        &[],
        "SL_Category.SetupLessonButtons",
    )?;
    if c {
    }
    msgs.push(m);

    let (c, m) = patch(
        tree,
        "Footlong/Footlong/VendOS/WienRpedia/WienRpedia.cs",
        &[
            (
                "\t\t\tif (state != null)\n\
\t\t\t{\n\
\t\t\t\tif (state is WikiAppState)\n\
\t\t\t\t{\n\
\t\t\t\t\tlong num = ((!(state is WikiAppState)) ? 174260928L : __Rewind.Opaque<long>(\"__address(__reference_arithmetic((state + 16L)))\"));\n\
\t\t\t\t}\n\
\t\t\t\telse\n\
\t\t\t\t{\n\
\t\t\t\t\tlong num = 174260928L;\n\
\t\t\t\t}\n\
\t\t\t}\n\
\t\t\telse\n\
\t\t\t{\n\
\t\t\t\tlong num = 174260928L;\n\
\t\t\t}\n\
\t\t\tlong bits = __Rewind.Opaque<long>(\"__load8(m0)\");\n",
                &format!(
                    "\t\t\tstring bits = ((state is WikiAppState wikiAppState) ? wikiAppState.Page : \"home\"); {TAG}: &state.Page (+0x10) or &literal \"home\" (0x4F27F8C..0x4F27FE0)\n"
                ),
            ),
            (
                "\t\t\t_currentPage = __Rewind.Reference<string>(bits);\n",
                &format!("\t\t\t_currentPage = bits; {TAG}\n"),
            ),
        ],
        &["__Rewind.Note(\"3 part(s) of this method were not recovered: load: address without a typed base; address computation: no field at offset 0x10 of Footlong.VendOS.App.IAppState;"],
        "WienRpedia.ApplyState",
    )?;
    if c {
    }
    msgs.push(m);

    Ok((0, msgs.join("; ")))
}
