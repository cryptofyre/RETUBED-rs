use crate::lib_helpers::relift;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Result};

const P: &str = "Footlong/Footlong/VendOS/ItemSpawner/VaultSceneLoadPanel.cs";
const SM: &str = "private struct CG_ExecuteLoad_d__11 : IAsyncStateMachine";
const NEW: &str = "\t\tprivate async Awaitable ExecuteLoad(SavedSceneState vaultScene)\n\
\t\t{\n\
\t\t\t// REPAIRED (port/REPAIRS.md #311): re-lifted from <ExecuteLoad>d__11.MoveNext (0x4F4ED3C) with its try/catch/finally; the receiver is _vaultListItemSpawnerPage (this+0x28)\n\
\t\t\tButton btn = _loadButton.GetComponent<Button>();\n\
\t\t\ttry\n\
\t\t\t{\n\
\t\t\t\tbtn.interactable = false;\n\
\t\t\t\tawait _vaultListItemSpawnerPage.LoadScene(vaultScene);\n\
\t\t\t}\n\
\t\t\tcatch (Exception ex)\n\
\t\t\t{\n\
\t\t\t\tUnityEngine.Debug.LogError(\"Scene Load Failed: \" + ex.Message);\n\
\t\t\t}\n\
\t\t\tfinally\n\
\t\t\t{\n\
\t\t\t\tif ((bool)_loadButton)\n\
\t\t\t\t{\n\
\t\t\t\t\tbtn.interactable = true;\n\
\t\t\t\t}\n\
\t\t\t}\n\
\t\t}\n";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let Some(orig) = tree.get(P) else {
        return Ok((0, "311: no Footlong in the tree - nothing to do".into()));
    };
    if !orig.contains("REPAIRS.md #311") && !orig.contains(SM) {
        bail!("311: the ExecuteLoad state machine is not there as expected");
    }
    let (_applied, msg) = relift(
        tree,
        P,
        SM,
        r"private Awaitable ExecuteLoad\(SavedSceneState vaultScene\)",
        NEW,
        "311: VaultSceneLoadPanel.ExecuteLoad",
    )?;
    Ok((0, msg))
}
