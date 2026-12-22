use crate::lib_helpers::{replace_method_anchored, resolve_or_literal};
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Context, Result};
use regex::Regex;

const P: &str = "Footlong/Footlong/AutoStoreLooseItems.cs";
const TAG: &str = "// REPAIRED (port/REPAIRS.md #161)";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    if !tree.exists(P) {
        return Ok((0, "161: Footlong not in tree".to_string()));
    }
    let s = tree
        .get(P)
        .with_context(|| format!("161: missing {P}"))?
        .to_string();
    if s.contains(TAG) {
        return Ok((0, "161: already applied".to_string()));
    }

    for marker in [
        "A1:133:1:20:48:9869b36af7335cd7:9869b36af7335cd73d8a01e6:3687d733416d5cb468b1d81d",
        "A1:171:1:20:25:527440ea33b9d473:527440ea33b9d47313b4e5b1:3e8fea02e9de6ce9dc529010",
        "__load8((t13 + 40L))",
    ] {
        let resolved = resolve_or_literal(&s, marker)?;
        if !s.contains(&resolved) {
            bail!("161: placeholder {marker:?} not found");
        }
    }

    let s = replace_method_anchored(
        &s,
        "A1:91:1:2:23:e237a5c6c0ab884e:e237a5c6c0ab884eaf73f0f3:a8c1b9575852c48d6d23c201",
        &format!(
            "\t\tprivate void Autosave()\n\
\t\t{{\n\
\t\t\t{TAG}: re-lifted from the machine code (0x4C62440)\n\
\t\t\tif (hasStored)\n\
\t\t\t{{\n\
\t\t\t\treturn;\n\
\t\t\t}}\n\
\t\t\tAutosaveData autosaveData = SaveManager.CurrentProfile.GetOrCreateComponent<AutosaveData>(AutosaveDataLocation.Namespace, AutosaveDataLocation.Name);\n\
\t\t\tautosaveData.objectStates = SerializeLooseItems(); {TAG}: str x1, [x0, #0x28]\n\
\t\t\tautosaveData.SetDirtyAndSave();\n\
\t\t}}\n"
        ),
        "161: Autosave",
    )?;
    let s = replace_method_anchored(
        &s,
        "A1:137:1:2:28:0a521e8df8675175:0a521e8df86751752d026bc2:004c407ce6f5d2fa9b62366c",
        &format!(
            "\t\tprivate void ClearAutosave()\n\
\t\t{{\n\
\t\t\t{TAG}: re-lifted from the machine code (0x4C62954)\n\
\t\t\tAutosaveData autosaveData = SaveManager.CurrentProfile.GetOrCreateComponent<AutosaveData>(AutosaveDataLocation.Namespace, AutosaveDataLocation.Name);\n\
\t\t\tautosaveData.objectStates = null; {TAG}: str xzr, [x0, #0x28]\n\
\t\t\tautosaveData.SetDirtyAndSave();\n\
\t\t}}\n"
        ),
        "161: ClearAutosave",
    )?;
    let s = replace_method_anchored(
        &s,
        "A1:180:1:2:30:06028b7577d69b79:06028b7577d69b795329f142:f974dbff4d416ab6e765a56c",
        &format!(
            "\t\tprivate void RestoreAutosave()\n\
\t\t{{\n\
\t\t\t{TAG}: re-lifted from the machine code (0x4C622C0)\n\
\t\t\tAutosaveData autosaveData = SaveManager.CurrentProfile.GetOrCreateComponent<AutosaveData>(AutosaveDataLocation.Namespace, AutosaveDataLocation.Name);\n\
\t\t\tif (autosaveData.objectStates != null) {TAG}: ldr x8, [x0, #0x28]\n\
\t\t\t{{\n\
\t\t\t\tSingleton<InventoryManager>.I.DumpInInventory((IEnumerable<CompoundObjectState>)autosaveData.objectStates);\n\
\t\t\t\tClearAutosave();\n\
\t\t\t}}\n\
\t\t}}\n"
        ),
        "161: RestoreAutosave",
    )?;
    let re_left = Regex::new(r"__Rewind\.(?:Opaque|Effect|Reference)")?;
    let left = re_left.find_iter(&s).count();
    tree.set(P, s);

    Ok((
        0,
        format!(
            "161: AutoStoreLooseItems Autosave / ClearAutosave / RestoreAutosave re-lifted (objectStates +0x28); placeholders left: {left}"
        ),
    ))
}
