use crate::lib_helpers::replace_once;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Context, Result};
use regex::{NoExpand, Regex};

const P: &str = "Footlong/Footlong/Serialization/ObjectSerialization.cs";
const TAG: &str = "// REPAIRED (port/REPAIRS.md #163)";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    if !tree.exists(P) {
        return Ok((0, "163: Footlong not in tree".to_string()));
    }
    let s = tree
        .get(P)
        .with_context(|| format!("163: missing {P}"))?
        .to_string();
    if s.contains(TAG) {
        return Ok((0, "163: already applied".to_string()));
    }

    // 1. the catch around the component's RestoreState
    let t12 = "\t".repeat(12);
    let old = format!("{t12}savableState.RestoreState(saveStateContext, componentState3.State);\n");
    let repl = format!(
        "{t12}try {TAG}: catch (Exception) around the component's RestoreState only (LSDA: [0x4F740CC, 0x4F74100) -> 0x4F74120)\n\
{t12}{{\n\
{t12}\tsavableState.RestoreState(saveStateContext, componentState3.State);\n\
{t12}}}\n\
{t12}catch (Exception restoreException)\n\
{t12}{{\n\
{t12}\tDebug.LogError(\"Error while restoring state for component \" + serializedComponent.Id + \" on object \" + component.gameObject.name + \". See next error for details.\");\n\
{t12}\tDebug.LogError(restoreException);\n\
{t12}}}\n"
    );
    let s = replace_once(&s, &old, &repl, "163: RestoreState call")?;

    // 2. the finally around the body: from `new GameObject[count]` to `return array;`
    let t6 = "\t".repeat(6);
    let head = format!("{t6}_deserializingDepth++;\n{t6}GameObject[] array = new GameObject[count];\n");
    let tail = format!(
        "{t6}enumerator.Dispose();\n\
{t6}_deserializingDepth += -1; // REPAIRED (port/REPAIRS.md #069): the pending-exception register lived in enumerator2's (nulled) slot\n\
{t6}return array;\n"
    );
    if s.matches(&head).count() != 1 || s.matches(&tail).count() != 1 {
        bail!("163: body bounds not found");
    }
    let i = s.find(&head).unwrap();
    let j = s.find(&tail).unwrap();
    if i >= j {
        bail!("163: body bounds not found");
    }
    let body_start = i + format!("{t6}_deserializingDepth++;\n").len();
    let raw_body = format!(
        "{}{t6}enumerator.Dispose();\n{t6}return array;\n",
        &s[body_start..j]
    );
    let mut body = String::new();
    for line in raw_body.split_inclusive('\n') {
        if line.trim().is_empty() {
            body.push_str(line);
        } else {
            body.push('\t');
            body.push_str(line);
        }
    }
    let s = format!(
        "{}{t6}_deserializingDepth++;\n\
{t6}try {TAG}: try / finally (LSDA: every call site from 0x4F73AD0 lands in 0x4F74C48)\n\
{t6}{{\n\
{body}{t6}}}\n\
{t6}finally\n\
{t6}{{\n\
{t6}\t_deserializingDepth--; {TAG}: on every exit (was: the normal return only)\n\
{t6}}}\n{}",
        &s[..i],
        &s[j + tail.len()..]
    );
    let re_note = Regex::new(
        r#"\n\t+__Rewind\.Note\("1 part\(s\) of this method were not recovered: lift: exception handling not reconstructed: the landing pads of one try region set up registers differently"\);"#,
    )?;
    let s = re_note.replace_all(&s, NoExpand("")).into_owned();
    tree.set(P, s);

    Ok((
        0,
        "163: ObjectSerialization.RestoreObjects try / finally (_deserializingDepth) and catch around RestoreState".to_string(),
    ))
}
