use crate::lib_helpers::replace_once;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{Context, Result};

const TAG: &str = "// REPAIRED (port/REPAIRS.md #470)";
const NOTE: &str = "\t\t\t__Rewind.Note(\"1 part(s) of this method were not recovered: an instance method called on an object the code did not keep\");\n";

const SITES: &[(&str, &str)] = &[
    ("Footlong/Footlong/FreeplayLoadoutButton.cs", "_loadoutOverlay"),
    ("Footlong/Footlong/FreeplayLevelButton.cs", "_levelOverlay"),
];

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    if !tree.exists(SITES[0].0) {
        return Ok((0, "470: Footlong not in this tree".to_string()));
    }
    let mut done = 0usize;
    for &(rel, overlay) in SITES {
        let s = tree
            .get(rel)
            .with_context(|| format!("470: missing {rel}"))?;
        if s.contains(TAG) {
            continue;
        }
        let old = format!(
            "\t\tpublic override void OnClick()\n\t\t{{\n{NOTE}\t\t\t{overlay}.SetActive(value: true);\n\t\t\tthis.OnClick();\n\t\t}}\n"
        );
        let new = format!(
            "\t\tpublic override void OnClick()\n\t\t{{\n\t\t\t{overlay}.SetActive(value: true);\n\t\t\tbase.OnClick(); {TAG}: tail branch to BackgroundZoomButton::OnClick 0x4C6544C (was this.OnClick(): endless recursion)\n\t\t}}\n"
        );
        let out = replace_once(s, &old, &new, &format!("470: {rel}: OnClick anchor"))?;
        tree.set(rel.to_string(), out);
        done += 1;
    }
    Ok((
        0,
        format!("470: Freeplay loadout / level button OnClick -> base.OnClick() ({done} file(s))"),
    ))
}
