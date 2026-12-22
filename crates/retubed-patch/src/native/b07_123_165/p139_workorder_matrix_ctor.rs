use crate::lib_helpers::replace_once;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{Context, Result};

const P: &str = "Footlong/Footlong/WorkOrderMatrix.cs";
const TAG: &str = "// REPAIRED (port/REPAIRS.md #139)";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let s = tree
        .get(P)
        .with_context(|| format!("139: missing {P}"))?
        .to_string();
    if s.contains(TAG) {
        return Ok((0, "139: already applied".to_string()));
    }
    let s = replace_once(
        &s,
        "A1:23:1:0:117:feee7bccada8bb47:feee7bccada8bb4799d91ec3:feee7bccada8bb4799d91ec3",
        &format!(
            "\t\t\tMatrix = new WorkOrderDefinition[100, 6]; {TAG}: GenArrayNew with the constant lengths (100, 6)"
        ),
        "139: WorkOrderMatrix ctor",
    )?;
    tree.set(P, s);
    Ok((
        0,
        "139: WorkOrderMatrix() Matrix = new WorkOrderDefinition[100, 6]".to_string(),
    ))
}
