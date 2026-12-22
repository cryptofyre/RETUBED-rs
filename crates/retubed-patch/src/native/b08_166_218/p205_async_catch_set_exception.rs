use crate::lib_helpers::replace_once;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::Result;

const TAG: &str = "// REPAIRED (port/REPAIRS.md #205)";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let sites = [
        (
            "Footlong/Footlong/FacilityDailyRunMenu.cs",
            "A1:426:8:0:232:b3f6493034957756:d677a44faff45facbf82a67a:d677a44faff45facbf82a67a",
            format!(
                "\t\t\t\tcatch (Exception CG_ex)\n\
\t\t\t\t{{\n\
\t\t\t\t\tCG__1__state = -2;\n\
\t\t\t\t\tCG_infoWait_5__2 = default;\n\
\t\t\t\t\tCG_resultsWait_5__3 = default;\n\
\t\t\t\t\tCG__t__builder.SetException(CG_ex); {TAG}: 0x4BEFAE0 (Rewind __native_0x4BDFA50)\n\
\t\t\t\t\treturn;\n\
\t\t\t\t}}"
            ),
        ),
        (
            "Footlong/Footlong/Store.cs",
            "A1:355:9:0:259:b3f6493034957756:e4f5baa45fda25c8c7209581:e4f5baa45fda25c8c7209581",
            format!(
                "\t\t\t\tcatch (Exception CG_ex)\n\
\t\t\t\t{{\n\
\t\t\t\t\tCG__1__state = -2;\n\
\t\t\t\t\tCG_inventoryRandom_5__2 = null;\n\
\t\t\t\t\tCG_itemPool_5__3 = null;\n\
\t\t\t\t\tCG_shelves_5__4 = null;\n\
\t\t\t\t\tCG__t__builder.SetException(CG_ex); {TAG}: 0x4BEFAE0 (Rewind __native_0x4BDFA50)\n\
\t\t\t\t\treturn;\n\
\t\t\t\t}}"
            ),
        ),
    ];

    let mut done = 0i32;
    for (rel, old, new_text) in &sites {
        let Some(s) = tree.get(rel) else {
            continue;
        };
        let s = s.to_string();
        if s.contains(TAG) {
            continue;
        }
        let updated = replace_once(&s, old, new_text, &format!("205: {rel}: catch"))?;
        tree.set(*rel, updated);
        done += 1;
    }
    let msg = if done > 0 {
        format!("205: async catch SetException ({done} sites)")
    } else {
        "205: already applied".into()
    };
    Ok((0, msg))
}
