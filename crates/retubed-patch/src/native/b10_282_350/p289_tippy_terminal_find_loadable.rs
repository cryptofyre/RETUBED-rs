use crate::lib_helpers::resolve_or_literal;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Result};

const P: &str = "Footlong/Footlong/TippyTerminal.cs";
const TAG: &str = "// REPAIRED (port/REPAIRS.md #289)";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let Some(orig) = tree.get(P) else {
        return Ok((0, "289: Footlong not in this tree".into()));
    };
    if orig.contains(TAG) {
        return Ok((0, "289: already applied".into()));
    }
    let sig = resolve_or_literal(
        orig,
        "A1:1162:2:0:33:935793b5ce2bc41e:269b658b57ff516434467183:702a43f4ca260f40d3f36a55",
    )?;
    let sig_count = orig.matches(&sig).count();
    if sig_count != 1 {
        bail!("289: signature x{sig_count}");
    }
    let i = orig.find(&sig).unwrap();
    let local = resolve_or_literal(
        orig,
        "A1:1569:1:0:85:7286f6de39f2f683:7286f6de39f2f683f3dc784d:db7ecb27ac49834eeeaab26b",
    )?;
    let Some(rel_j) = orig[i..].find(&local) else {
        bail!("289: local function not found");
    };
    let j = i + rel_j;
    let body = format!(
        "\t\tprivate void FindNewLoadable()\n\
\t\t{{\n\
\t\t\t{TAG}: re-lifted from 0x50AB568\n\
\t\t\tDetectedLoadable detectedLoadable = selectedLoadable;\n\
\t\t\tRoundTypeDef asset = null;\n\
\t\t\tILoadable loadable;\n\
\t\t\tint num;\n\
\t\t\tif (detectedLoadable != null)\n\
\t\t\t{{\n\
\t\t\t\tloadable = detectedLoadable.Loadable;\n\
\t\t\t\tnum = detectedLoadable.SelectedRoundIndex;\n\
\t\t\t}}\n\
\t\t\telse\n\
\t\t\t{{\n\
\t\t\t\tloadable = null;\n\
\t\t\t\tnum = -1;\n\
\t\t\t}}\n\
\t\t\tselectedLoadable = null;\n\
\t\t\tList<DetectedLoadable> list = new List<DetectedLoadable>();\n\
\t\t\tforeach (VirtualRigidbody item in bodiesInSensor)\n\
\t\t\t{{\n\
\t\t\t\tif (!item.gameObject.activeInHierarchy)\n\
\t\t\t\t{{\n\
\t\t\t\t\tcontinue;\n\
\t\t\t\t}}\n\
\t\t\t\tILoadable[] componentsInChildren = item.GetComponentsInChildren<ILoadable>();\n\
\t\t\t\tfor (int i = 0; i < componentsInChildren.Length; i++)\n\
\t\t\t\t{{\n\
\t\t\t\t\tDetectedLoadable detected = new DetectedLoadable();\n\
\t\t\t\t\tdetected.gameObject = item.gameObject;\n\
\t\t\t\t\tdetected.body = item;\n\
\t\t\t\t\tdetected.Loadable = componentsInChildren[i];\n\
\t\t\t\t\tlist.Add(detected);\n\
\t\t\t\t}}\n\
\t\t\t}}\n\
\t\t\tforeach (DetectedLoadable current2 in list)\n\
\t\t\t{{\n\
\t\t\t\tbool foundRound = false;\n\
\t\t\t\tbool canFill = true;\n\
\t\t\t\tILoadable loadable3 = current2.Loadable;\n\
\t\t\t\tif (loadable3 == null)\n\
\t\t\t\t{{\n\
\t\t\t\t\tthrow new NullReferenceException();\n\
\t\t\t\t}}\n\
\t\t\t\tList<ItemRoundDef> roundItems = null;\n\
\t\t\t\tList<RoundTypeDef> roundTypes = null;\n\
\t\t\t\tList<ItemRoundDef> allRounds = null;\n\
\t\t\t\tint lastLoadedIndex = -1;\n\
\t\t\t\tif (loadable3 is Magazine magazine)\n\
\t\t\t\t{{\n\
\t\t\t\t\tif (magazine.IsInserted || magazine.IsInternal)\n\
\t\t\t\t\t{{\n\
\t\t\t\t\t\tcontinue;\n\
\t\t\t\t\t}}\n\
\t\t\t\t\tcurrent2.fillable = true;\n\
\t\t\t\t\troundItems = new List<ItemRoundDef>();\n\
\t\t\t\t\troundTypes = new List<RoundTypeDef>();\n\
\t\t\t\t\tallRounds = new List<ItemRoundDef>();\n\
\t\t\t\t\tfor (int i = 0; i < magazine.RoundContainers.Length; i++)\n\
\t\t\t\t\t{{\n\
\t\t\t\t\t\tExternalReference<RoundTypeDef>[] compatibleRoundTypes = magazine.RoundContainers[i].CompatibleRoundTypes;\n\
\t\t\t\t\t\tfor (int j = 0; j < compatibleRoundTypes.Length; j++)\n\
\t\t\t\t\t\t{{\n\
\t\t\t\t\t\t\tif (compatibleRoundTypes[j].TryGetAsset(out asset) && asset != null && TryAddRoundToList(asset, current2, roundItems, roundTypes, allRounds, ref foundRound, ref canFill) && asset == magazine.LastLoadedRoundType)\n\
\t\t\t\t\t\t\t{{\n\
\t\t\t\t\t\t\t\tlastLoadedIndex = roundTypes.Count + -1;\n\
\t\t\t\t\t\t\t}}\n\
\t\t\t\t\t\t}}\n\
\t\t\t\t\t}}\n\
\t\t\t\t}}\n\
\t\t\t\telse if (loadable3 is RevolverSpeedloader speedloader)\n\
\t\t\t\t{{\n\
\t\t\t\t\tif (speedloader.IsInserted)\n\
\t\t\t\t\t{{\n\
\t\t\t\t\t\tcontinue;\n\
\t\t\t\t\t}}\n\
\t\t\t\t\tcurrent2.fillable = true;\n\
\t\t\t\t\troundItems = new List<ItemRoundDef>();\n\
\t\t\t\t\troundTypes = new List<RoundTypeDef>();\n\
\t\t\t\t\tallRounds = new List<ItemRoundDef>();\n\
\t\t\t\t\tRevolverSpeedloader.RoundSlot[] roundSlots = speedloader.RoundSlots;\n\
\t\t\t\t\tfor (int i = 0; i < roundSlots.Length; i++)\n\
\t\t\t\t\t{{\n\
\t\t\t\t\t\tRevolverSpeedloader.RoundSlot roundSlot = roundSlots[i];\n\
\t\t\t\t\t\tExternalReference<RoundTypeDef>[] compatibleRoundTypes2 = roundSlot.CompatibleRoundTypes;\n\
\t\t\t\t\t\tfor (int j = 0; j < compatibleRoundTypes2.Length; j++)\n\
\t\t\t\t\t\t{{\n\
\t\t\t\t\t\t\tRoundTypeDef roundTypeDef = compatibleRoundTypes2[j];\n\
\t\t\t\t\t\t\tif ((TryAddRoundToList(roundTypeDef, current2, roundItems, roundTypes, allRounds, ref foundRound, ref canFill) & (lastLoadedIndex < 0)) && roundTypeDef == roundSlot.LastLoadedRoundType)\n\
\t\t\t\t\t\t\t{{\n\
\t\t\t\t\t\t\t\tlastLoadedIndex = roundTypes.Count + -1;\n\
\t\t\t\t\t\t\t}}\n\
\t\t\t\t\t\t}}\n\
\t\t\t\t\t}}\n\
\t\t\t\t}}\n\
\t\t\t\telse if (loadable3 is StripperClip stripperClip)\n\
\t\t\t\t{{\n\
\t\t\t\t\tif (stripperClip.IsInserted)\n\
\t\t\t\t\t{{\n\
\t\t\t\t\t\tcontinue;\n\
\t\t\t\t\t}}\n\
\t\t\t\t\tcurrent2.fillable = true;\n\
\t\t\t\t\troundItems = new List<ItemRoundDef>(stripperClip.CompatibleRoundTypes.Length);\n\
\t\t\t\t\troundTypes = new List<RoundTypeDef>(stripperClip.CompatibleRoundTypes.Length);\n\
\t\t\t\t\tallRounds = new List<ItemRoundDef>();\n\
\t\t\t\t\tExternalReference<RoundTypeDef>[] compatibleRoundTypes3 = stripperClip.CompatibleRoundTypes;\n\
\t\t\t\t\tfor (int j = 0; j < compatibleRoundTypes3.Length; j++)\n\
\t\t\t\t\t{{\n\
\t\t\t\t\t\tRoundTypeDef roundTypeDef2 = compatibleRoundTypes3[j];\n\
\t\t\t\t\t\tif (TryAddRoundToList(roundTypeDef2, current2, roundItems, roundTypes, allRounds, ref foundRound, ref canFill) && roundTypeDef2 == stripperClip.LastLoadedRoundType)\n\
\t\t\t\t\t\t{{\n\
\t\t\t\t\t\t\tlastLoadedIndex = roundTypes.Count + -1;\n\
\t\t\t\t\t\t}}\n\
\t\t\t\t\t}}\n\
\t\t\t\t}}\n\
\t\t\t\telse\n\
\t\t\t\t{{\n\
\t\t\t\t\tcurrent2.fillable = false;\n\
\t\t\t\t\tcanFill = false;\n\
\t\t\t\t\tILoadable.LoadableRoundHolder[] loadableRoundHolders = loadable3.LoadableRoundHolders;\n\
\t\t\t\t\tfor (int i = 0; i < loadableRoundHolders.Length; i++)\n\
\t\t\t\t\t{{\n\
\t\t\t\t\t\tExternalReference<RoundTypeDef>[] compatibleRoundTypes4 = loadableRoundHolders[i].CompatibleRoundTypes;\n\
\t\t\t\t\t\troundItems = new List<ItemRoundDef>(compatibleRoundTypes4.Length);\n\
\t\t\t\t\t\troundTypes = new List<RoundTypeDef>(compatibleRoundTypes4.Length);\n\
\t\t\t\t\t\tallRounds = new List<ItemRoundDef>();\n\
\t\t\t\t\t\tfor (int j = 0; j < compatibleRoundTypes4.Length; j++)\n\
\t\t\t\t\t\t{{\n\
\t\t\t\t\t\t\tTryAddRoundToList(compatibleRoundTypes4[j], current2, roundItems, roundTypes, allRounds, ref foundRound, ref canFill);\n\
\t\t\t\t\t\t}}\n\
\t\t\t\t\t}}\n\
\t\t\t\t}}\n\
\t\t\t\tif (roundItems == null || !foundRound || roundItems.Count == 0)\n\
\t\t\t\t{{\n\
\t\t\t\t\tcontinue;\n\
\t\t\t\t}}\n\
\t\t\t\tif (!canFill && selectedLoadable != null)\n\
\t\t\t\t{{\n\
\t\t\t\t\tcontinue;\n\
\t\t\t\t}}\n\
\t\t\t\tselectedLoadable = current2;\n\
\t\t\t\tcurrent2.RoundItems = roundItems;\n\
\t\t\t\tcurrent2.RoundTypes = roundTypes;\n\
\t\t\t\tcurrent2.AllCompatibleRoundItems = allRounds;\n\
\t\t\t\tint count = roundItems.Count;\n\
\t\t\t\tif (loadable == selectedLoadable.Loadable && num >= 1 && num < count)\n\
\t\t\t\t{{\n\
\t\t\t\t\tcurrent2.SelectedRoundIndex = num;\n\
\t\t\t\t}}\n\
\t\t\t\telse\n\
\t\t\t\t{{\n\
\t\t\t\t\tcurrent2.SelectedRoundIndex = 0;\n\
\t\t\t\t\tif (count > 1)\n\
\t\t\t\t\t{{\n\
\t\t\t\t\t\tif (lastLoadedIndex >= 0 && roundItems[lastLoadedIndex] != null)\n\
\t\t\t\t\t\t{{\n\
\t\t\t\t\t\t\tcurrent2.SelectedRoundIndex = lastLoadedIndex;\n\
\t\t\t\t\t\t}}\n\
\t\t\t\t\t\telse\n\
\t\t\t\t\t\t{{\n\
\t\t\t\t\t\t\tfor (int k = 0; k < roundItems.Count; k++)\n\
\t\t\t\t\t\t\t{{\n\
\t\t\t\t\t\t\t\tif (roundItems[k] != null)\n\
\t\t\t\t\t\t\t\t{{\n\
\t\t\t\t\t\t\t\t\tcurrent2.SelectedRoundIndex = k;\n\
\t\t\t\t\t\t\t\t\tbreak;\n\
\t\t\t\t\t\t\t\t}}\n\
\t\t\t\t\t\t\t}}\n\
\t\t\t\t\t\t}}\n\
\t\t\t\t\t}}\n\
\t\t\t\t}}\n\
\t\t\t\tif (canFill)\n\
\t\t\t\t{{\n\
\t\t\t\t\tbreak;\n\
\t\t\t\t}}\n\
\t\t\t}}\n"
    );
    let s = format!("{}{}{}", &orig[..i], body, &orig[j..]);
    tree.set(P, s);
    Ok((0, "289: TippyTerminal.FindNewLoadable re-lifted".into()))
}
