use crate::lib_helpers::resolve_or_literal;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Context, Result};

const P: &str = "Footlong/Footlong/StoryWorkOrderManager.cs";
const TAG: &str = "// REPAIRED (port/REPAIRS.md #143)";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let s = tree
        .get(P)
        .with_context(|| format!("143: missing {P}"))?
        .to_string();
    if s.contains(TAG) {
        return Ok((0, "143: already applied".to_string()));
    }
    let old_head = resolve_or_literal(
        &s,
        "A1:99:2:0:100:d61074a1adcaf81d:13246b959ca068a86552cbf7:e680b0571866370bfc6a26c4",
    )?;
    let count = s.matches(&old_head).count();
    let Some(i) = s.find(&old_head) else {
        bail!("143: matrix read not found");
    };
    if count != 1 {
        bail!("143: matrix read not found");
    }
    let old_tail = "\t\t\t\t\t\tDebug.Log(\"all: \" + __Rewind.Reference<Object>(bits).name);\n\
\t\t\t\t\t\tlist.Add(__Rewind.Reference<WorkOrderDefinition>(bits));\n\
\t\t\t\t\t}\n";
    let Some(rel_j) = s[i..].find(old_tail) else {
        bail!("143: loop body end not found");
    };
    let j = i + rel_j + old_tail.len();
    let repl = format!(
        "\t\t\t\t\tWorkOrderDefinition[,] matrix = workOrderMatrix.Matrix; {TAG}: matrix[row, column]\n\
\t\t\t\t\tWorkOrderDefinition workOrderDefinition = matrix[(int)num4, (int)num];\n\
\t\t\t\t\tif (workOrderDefinition != null && !Singleton<WorkOrderManager>.I.SaveData.CompletedWorkOrdersRefs.Contains(workOrderDefinition.RefId.RefId))\n\
\t\t\t\t\t{{\n\
\t\t\t\t\t\tDebug.Log(\"all: \" + workOrderDefinition.name);\n\
\t\t\t\t\t\tlist.Add(workOrderDefinition);\n\
\t\t\t\t\t}}\n"
    );
    let out = format!("{}{}{}", &s[..i], repl, &s[j..]);
    tree.set(P, out);
    Ok((
        0,
        "143: StoryWorkOrderManager.GetStoryWorkOrders column scan (matrix[row, column], completed-work-order filter)".to_string(),
    ))
}
