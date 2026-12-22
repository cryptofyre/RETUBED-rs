use crate::lib_helpers::replace_once;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::Result;

const TAG: &str = "// REPAIRED (port/REPAIRS.md #287)";

fn patch(
    tree: &mut SourceTree,
    p: &str,
    subs: &[(&str, &str, &str)],
    label: &str,
) -> Result<(bool, String)> {
    let Some(orig) = tree.get(p) else {
        return Ok((false, format!("287: {p} not in this tree")));
    };
    if orig.contains(TAG) {
        return Ok((false, format!("287: {label} already applied")));
    }
    let mut s = orig.to_string();
    for &(old, new, what) in subs {
        s = replace_once(&s, old, new, &format!("287: {label} {what}"))?;
    }
    tree.set(p, s);
    Ok((true, format!("287: {label}")))
}

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let mut msgs = Vec::new();

    let (c1, m1) = patch(
        tree,
        "Footlong/Footlong/StoryWorkOrderMatrix.cs",
        &[(
            "A1:20:3:0:304:335ad561df1c4687:30c51dd755c18674a4618827:4a4f6fecbb4910262cafb0c3",
            &format!(
                "\t\t\tMatrix = new WorkOrderDefinition[6, 30]; {TAG}: GenArrayNew with the lengths vector at 0x1A0DFB0 = (6, 30)\n"
            ),
            "matrix",
        )],
        "StoryWorkOrderMatrix() Matrix = new WorkOrderDefinition[6, 30]",
    )?;
    if c1 {
    }
    msgs.push(m1);

    let (c2, m2) = patch(
        tree,
        "Footlong/WorkOrderManager.cs",
        &[
            (
                "A1:447:3:0:148:aa12da3489f6be28:b5edeb7a94e9d765917d2c2b:065695c0d3ab76866c71d7a7",
                &format!(
                    "\t\t\tif (obj.ToString().Equals(\"\")) {TAG}: string vtable slot 3 (Object.ToString) via [klass + 0x168]\n"
                ),
                "ToString call",
            ),
            (
                "A1:439:2:0:92:cd3d21d7c5c5d82b:89cbd31a99da52afeb9cce3d:4409b42c6ae71b3b24e54e3c",
                "",
                "note",
            ),
        ],
        "WorkOrderManager.OnEventTracked ToString",
    )?;
    if c2 {
    }
    msgs.push(m2);

    Ok((0, msgs.join("; ")))
}
