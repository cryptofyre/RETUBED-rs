use crate::lib_helpers::{build_table_path, read_text_lf, resolve_spec};
use crate::native::NativeCtx;
use crate::technie_tables;
use crate::vfs::SourceTree;
use anyhow::{bail, Context, Result};

const TAG: &str = "// REPAIRED (port/REPAIRS.md #150)";
const D: &str = "TechniePhysicsCreator/Technie/PhysicsCreator/";

fn resolve_or_lit(s: &str, spec: &str) -> Result<Option<String>> {
    if spec.starts_with("A1:") {
        resolve_spec(s, spec)
    } else {
        Ok(Some(spec.to_string()))
    }
}

fn sub(tree: &mut SourceTree, rel: &str, pairs: &[(&str, &str)], what: &str) -> Result<()> {
    let mut s = tree
        .get(rel)
        .with_context(|| format!("150: missing file {rel}"))?
        .to_string();
    let mut changed = false;
    for &(old, new) in pairs {
        let old_res = resolve_or_lit(&s, old)?;
        let new_res = resolve_or_lit(&s, new)?;
        if let Some(ref nr) = new_res {
            let old_present = old_res.as_deref().is_some_and(|o| s.contains(o));
            if s.contains(nr) && !old_present {
                continue;
            }
        }
        let Some(old_str) = old_res else {
            bail!("150: {what}: anchor not found: {old}");
        };
        let cnt = s.matches(&old_str).count();
        if cnt != 1 {
            let preview: String = old.trim().chars().take(60).collect();
            bail!("150: {what}: {preview:?} x{cnt}");
        }
        s = s.replace(&old_str, new);
        changed = true;
    }
    if changed {
        tree.set(rel.to_string(), s);
    }
    Ok(())
}

pub fn run(tree: &mut SourceTree, ctx: &NativeCtx<'_>) -> Result<(i32, String)> {
    if !technie_tables::have_assembly(tree) {
        return Ok((0, "150: no TechniePhysicsCreator in the tree".to_string()));
    }

    let table_path = build_table_path(ctx, "150_technie_compile_bodies", "cs.txt")?;
    let text = read_text_lf(&table_path)?;
    technie_tables::apply_table(tree, &text, TAG, "150")?;

    // HullSimplifier.PopNextPlane
    let hs_item = format!("\t\t\titem.normal = new Vector3(x, y, z); {TAG}\n");
    let hs_result = format!("\t\t\tresult.normal = new Vector3(x, y, z); {TAG}\n");
    sub(
        tree,
        &format!("{D}HullSimplifier.cs"),
        &[
            (
                "A1:517:2:0:41:4aa761c9a607ab01:92a69efc19a98688bf865689:073a03be6fd8168d2f42e27e",
                &hs_item,
            ),
            (
                "A1:520:2:0:43:7ded88614585b193:70f4d4c7d56c7dc8f67f6f09:82c4749e929e2beb79b7896c",
                &hs_result,
            ),
        ],
        "PopNextPlane",
    )?;

    // QuickHull3D.doAdjacentMerge & checkFaceConvexity
    let qh_1 = format!("\t\t\tHalfEdge halfEdge = face.he0; {TAG}: oppFaceDistance receivers are `this`");
    let qh_3 = format!("\t\t\t\tquickHull3D = this; {TAG}\n");
    let qh_4 = format!("\t\t\t\tdouble num11 = oppFaceDistance(he); {TAG}\n");
    let qh_5 = format!(
        "\t\t\tHalfEdge halfEdge = face.he0; {TAG}: oppFaceDistance receivers are `this`\n\
         \t\t\twhile (true)\n\
         \t\t\t{{\n\
         \t\t\t\tface.checkConsistency();"
    );
    sub(
        tree,
        &format!("{D}QHull/QuickHull3D.cs"),
        &[
            (
                "A1:1097:4:0:192:8e264e4935a3a868:4c29db9346af4d8d9cd29057:4c29db9346af4d8d9cd29057",
                &qh_1,
            ),
            ("\t\t\t\tulong bits = (uint)num2;\n", ""),
            (
                "A1:1173:2:0:63:f6de630e5de68434:7391d0e99a96fd8c5056fdbb:fb372c46c4f6a118ab6c4058",
                &qh_3,
            ),
            (
                "A1:1177:2:0:83:177a671c52ce20da:d7a160236507cc84151417a6:8da9ae4e9a7e39a261092d36",
                &qh_4,
            ),
            (
                "A1:1492:5:0:209:91fc1b11b931df56:6c80bf15ed850a1e465426c3:6c80bf15ed850a1e465426c3",
                &qh_5,
            ),
        ],
        "QuickHull3D",
    )?;

    // Hull.GenerateCollisionMesh
    let hull_new = format!(
        "\t\t\t{TAG}: the three receivers Rewind lost are `this`; GenerateConvexHull ignores destMesh\n"
    );
    sub(
        tree,
        &format!("{D}Rigid/Hull.cs"),
        &[(
            "\t\t\t__Rewind.Note(\"3 part(s) of this method were not recovered: an instance method called on an object the code did not keep\");\n",
            &hull_new,
        )],
        "Hull.GenerateCollisionMesh",
    )?;

    Ok((0, "150: done".to_string()))
}
