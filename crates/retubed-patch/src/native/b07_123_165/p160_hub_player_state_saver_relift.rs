use crate::lib_helpers::{replace_method_anchored, resolve_or_literal};
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Context, Result};
use regex::Regex;

const P: &str = "Footlong/Footlong/HubPlayerStateSaver.cs";
const TAG: &str = "// REPAIRED (port/REPAIRS.md #160)";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    if !tree.exists(P) {
        return Ok((0, "160: Footlong not in tree".to_string()));
    }
    let s = tree
        .get(P)
        .with_context(|| format!("160: missing {P}"))?
        .to_string();
    if s.contains(TAG) {
        return Ok((0, "160: already applied".to_string()));
    }

    for (sig, marker) in [
        (
            "private static void SaveHubPlayerState()",
            "A1:105:1:42:43:bed69caccbb0bf21:bed69caccbb0bf21787305fd:758a3ee4c80a775d0b86b8ac",
        ),
        (
            "public static void ClearHubPlayerState()",
            "A1:143:1:20:25:527440ea33b9d473:527440ea33b9d47313b4e5b1:3e8fea02e9de6ce9dc529010",
        ),
        (
            "public void RestoreHubPlayerState(out bool restoredHubPlayerState)",
            "__load8((t14 + 40L))",
        ),
    ] {
        let resolved = resolve_or_literal(&s, marker)?;
        if !s.contains(&resolved) {
            bail!("160: {sig}: placeholder {marker:?} not found");
        }
    }

    let s = replace_method_anchored(
        &s,
        "A1:63:1:2:40:cd581a818e50c159:cd581a818e50c1591a364efe:c7cf295208d2d174f12b24e7",
        &format!(
            "\t\tprivate static void SaveHubPlayerState()\n\
\t\t{{\n\
\t\t\t{TAG}: re-lifted from the machine code (0x4C6308C)\n\
\t\t\tif (Singleton<Player>.I == null)\n\
\t\t\t{{\n\
\t\t\t\treturn;\n\
\t\t\t}}\n\
\t\t\tSavedPlayerHubState savedPlayerHubState = SaveManager.CurrentProfile.GetOrCreateComponent<SavedPlayerHubState>(PlayerStateSaveLocation.Namespace, PlayerStateSaveLocation.Name);\n\
\t\t\tsavedPlayerHubState.PlayerState = Singleton<Player>.I.SaveState(false); {TAG}: str x1, [x0, #0x28]\n\
\t\t\tsavedPlayerHubState.SetDirtyAndSave();\n\
\t\t}}\n"
        ),
        "160: SaveHubPlayerState",
    )?;
    let s = replace_method_anchored(
        &s,
        "A1:109:1:2:40:48ba53271f7a56b1:48ba53271f7a56b14be507af:61e1d4612b0a432fcd7c823d",
        &format!(
            "\t\tpublic static void ClearHubPlayerState()\n\
\t\t{{\n\
\t\t\t{TAG}: re-lifted from the machine code (0x4C63360)\n\
\t\t\tSavedPlayerHubState savedPlayerHubState = SaveManager.CurrentProfile.GetOrCreateComponent<SavedPlayerHubState>(PlayerStateSaveLocation.Namespace, PlayerStateSaveLocation.Name);\n\
\t\t\tsavedPlayerHubState.PlayerState = null; {TAG}: str xzr, [x0, #0x28]\n\
\t\t\tsavedPlayerHubState.SetDirtyAndSave();\n\
\t\t}}\n"
        ),
        "160: ClearHubPlayerState",
    )?;
    let s = replace_method_anchored(
        &s,
        "A1:152:1:2:66:7fe05db2793605fe:7fe05db2793605fee20bf2f0:349de667be007f2322221ed9",
        &format!(
            "\t\tpublic void RestoreHubPlayerState(out bool restoredHubPlayerState)\n\
\t\t{{\n\
\t\t\t{TAG}: re-lifted from the machine code (0x4C634A4)\n\
\t\t\tSavedPlayerHubState savedPlayerHubState = SaveManager.CurrentProfile.GetOrCreateComponent<SavedPlayerHubState>(PlayerStateSaveLocation.Namespace, PlayerStateSaveLocation.Name);\n\
\t\t\tif (savedPlayerHubState.PlayerState != null) {TAG}: ldr x8, [x0, #0x28]\n\
\t\t\t{{\n\
\t\t\t\tSingleton<Player>.I.RestoreState(savedPlayerHubState.PlayerState);\n\
\t\t\t\trestoredHubPlayerState = true;\n\
\t\t\t}}\n\
\t\t\telse\n\
\t\t\t{{\n\
\t\t\t\trestoredHubPlayerState = false;\n\
\t\t\t}}\n\
\t\t}}\n"
        ),
        "160: RestoreHubPlayerState",
    )?;
    let re_left = Regex::new(r"__Rewind\.(?:Opaque|Effect|Reference)")?;
    let left = re_left.find_iter(&s).count();
    tree.set(P, s);

    Ok((
        0,
        format!(
            "160: HubPlayerStateSaver Save / Clear / RestoreHubPlayerState re-lifted (PlayerState +0x28); placeholders left: {left}"
        ),
    ))
}
