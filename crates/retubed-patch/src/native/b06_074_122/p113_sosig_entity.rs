use crate::lib_helpers::replace_once;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{Context, Result};

const P: &str = "Footlong/Footlong/Sosig.cs";
const TAG: &str = "// REPAIRED (port/REPAIRS.md #113)";

const REPS: &[(&str, &str)] = &[
    (
        "A1:348:1:4:65:f868f0a29c4d14df:f868f0a29c4d14df76e01159:e3d38e841b2a368f53317329",
        "visual = aIVisual;",
    ),
    (
        "A1:369:1:5:141:0b14f1376d94166f:0b14f1376d94166ffff19459:a083bff103e3f47e4819a0e0",
        "entity = aIBuild10.Entity;",
    ),
    (
        "A1:563:1:3:72:46a1d24892d0d802:46a1d24892d0d802a621c385:ccda298b29690a7c0a43fae1",
        "componentData.armedFirearm = holdingFirearm;",
    ),
    (
        "A1:564:1:3:80:f40fcea266729c38:f40fcea266729c3800857c95:61f641fdcb3c227afa0e56e1",
        "componentData.firearmAimA.present = aim.present;",
    ),
];

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let mut s = tree
        .get(P)
        .with_context(|| format!("113: missing {P}"))?
        .to_string();
    for &(anchor, new_expr) in REPS {
        let repl = format!("{new_expr} {TAG}");
        s = replace_once(&s, anchor, &repl, "113: Sosig site")?;
    }
    tree.set(P, s);
    Ok((0,
        format!("113: Sosig entity build and Write: {} sites", REPS.len()),
    ))
}
