use crate::lib_helpers::replace_once;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Result};

const TAG: &str = "// REPAIRED (port/REPAIRS.md #391)";

fn patch_file(
    tree: &mut SourceTree,
    rel: &str,
    subs: &[(&str, &str)],
    note_prefixes: &[&str],
) -> Result<bool> {
    let Some(mut s) = tree.get(rel).map(str::to_string) else {
        return Ok(false);
    };
    if s.contains(TAG) {
        return Ok(false);
    }
    for &(old, new) in subs {
        s = replace_once(&s, old, new, &format!("391: {rel}"))?;
    }
    if !note_prefixes.is_empty() {
        let mut lines: Vec<&str> = s.split('\n').collect();
        for &pre in note_prefixes {
            let idxs: Vec<usize> = lines
                .iter()
                .enumerate()
                .filter(|(_, l)| l.trim_start_matches('\t').starts_with(pre))
                .map(|(n, _)| n)
                .collect();
            if idxs.len() != 1 {
                bail!(
                    "391: {rel} note x{}: {}",
                    idxs.len(),
                    &pre[..pre.len().min(60)]
                );
            }
            lines.remove(idxs[0]);
        }
        s = lines.join("\n");
    }
    tree.set(rel.to_string(), s);
    Ok(true)
}

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let mut done = 0usize;

    let r1_new = format!(
        "\t\t\t\tif (ItemSpawner.ShouldFillRoundContainer() && spawnedObj != null && _item.HasProperty<ItemRoundContainerDef>()) {TAG}: [this+0x20] null-checked, x0 dead (0x4F3D8C4)\n"
    );
    if patch_file(
        tree,
        "Footlong/Footlong/VendOS/ItemSpawner/ItemItemSpawnerPage.cs",
        &[(
            "\t\t\t\tif (((ItemSpawner)(object)this).ShouldFillRoundContainer() && spawnedObj != null && _item.HasProperty<ItemRoundContainerDef>())\n",
            &r1_new,
        )],
        &[],
    )? {
        done += 1;
    }

    let r2_new2 = format!(
        "\t\t\t\t\tRoundContainerUtil.TryLoadRoundContainerWithDefaultRound(spawnedObj, _item);\n\
\t\t\t\t}}\n\
\t\t\t}}; {TAG}: the receiver is _itemSpawner (+0x58, null-checked, x0 dead; 0x4F3E4EC)\n\
\t\t\titemSpawner.SpawnItem(item, configureItem);"
    );
    if patch_file(
        tree,
        "Footlong/Footlong/VendOS/ItemSpawner/ItemRelatedItem.cs",
        &[
            (
                "\t\t\t\tif (((ItemSpawner)(object)this).ShouldFillRoundContainer() && spawnedObj != null",
                "\t\t\t\tif (_itemSpawner.ShouldFillRoundContainer() && spawnedObj != null",
            ),
            (
                "\t\t\t\t\tRoundContainerUtil.TryLoadRoundContainerWithDefaultRound(spawnedObj, _item);\n\t\t\t\t}\n\t\t\t};\n\t\t\titemSpawner.SpawnItem(item, configureItem);",
                &r2_new2,
            ),
        ],
        &[],
    )? {
        done += 1;
    }

    let r3_new = format!(
        "\t\tpublic Type SavableStateType => roundData.SavableStateType; {TAG}: [this+0x80], x0 dead (0x4E98F38)\n"
    );
    if patch_file(
        tree,
        "Footlong/Footlong/Round.cs",
        &[(
            "\t\tpublic Type SavableStateType => ((RoundData)(object)this).SavableStateType;\n",
            &r3_new,
        )],
        &[],
    )? {
        done += 1;
    }

    let r4_new = format!(
        "\t\t\t\tif (true) {TAG}: klass+0xE4 class-init test (both arms read DisplayNames)\n"
    );
    if patch_file(
        tree,
        "Footlong.Content.Definitions/Footlong/Content/TagRoundPropertyExtension.cs",
        &[(
            "\t\t\t\tif (__Rewind.Opaque<int>(\"__undefined()\") == 0)\n",
            &r4_new,
        )],
        &["__Rewind.Note(\"1 part(s) of this method were not recovered: native operation left in the code (undefined)\");"],
    )? {
        done += 1;
    }

    Ok((
        0,
        format!("391: spawnr prefill / round state / round property text ({done} file(s))"),
    ))
}
