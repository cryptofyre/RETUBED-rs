use crate::lib_helpers::replace_once;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::Result;

const P: &str = "Footlong/Footlong/WorkOrderDefinition.cs";
const TAG: &str = "// REPAIRED (port/REPAIRS.md #286)";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let Some(orig) = tree.get(P) else {
        return Ok((0, "286: Footlong not in this tree".into()));
    };
    if orig.contains(TAG) {
        return Ok((0, "286: already applied".into()));
    }
    let t = "\t".repeat(7);
    let old = format!(
        "{t}long bits = __Rewind.Opaque<long>(\"__SzArrayNew(__load8(173569936L), 6L)\");\n\
{t}__Rewind.Effect(\"__store8((t66 + 32L), m0)\");\n\
{t}__Rewind.Effect(\"__store8((t66 + 40L), __load8(174053160L))\");\n\
{t}EventFilter.ObjectType objectType = current.objectType;\n\
{t}__Rewind.Effect(\"__store8((t66 + 48L), box<ObjectType>(local67).ToString())\");\n\
{t}__Rewind.Effect(\"__store8((t66 + 56L), \\\" \\\")\");\n\
{t}EventFilter.Preposition preposition = current.preposition;\n\
{t}EventFilter.Preposition preposition2 = preposition;\n\
{t}__Rewind.Effect(\"__store8((t66 + 64L), box<Preposition>(local69).ToString())\");\n\
{t}__Rewind.Effect(\"__store8((t66 + 72L), \\\" \\\")\");\n\
{t}string text6 = string.Concat(__Rewind.Reference<string[]>(bits));\n"
    );
    let new = format!(
        "{t}EventFilter.ObjectType objectType = current.objectType;\n\
{t}EventFilter.Preposition preposition = current.preposition;\n\
{t}string text6 = string.Concat(new string[6] {{ text5, \"\\n>\", objectType.ToString(), \" \", preposition.ToString(), \" \" }}); {TAG}: string[6] at 0x4ECDBD8, [0] = running text, [1] = literal 0xA3F39F8\n"
    );
    let mut s = replace_once(orig, &old, &new, "286: header line")?;
    s = replace_once(
        &s,
        "A1:549:2:0:213:44e69c7159c95dde:97d2d71775baf4b42d5161b9:7e8c91d0ffe3dee09acaac76",
        "",
        "286: note",
    )?;
    tree.set(P, s);
    Ok((0,
        "286: WorkOrderObjective.GetDynamicDescription header line".into(),
    ))
}
