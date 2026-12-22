use crate::lib_helpers::{replace_method_anchored, resolve_or_literal};
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Context, Result};

const P: &str = "Footlong/Footlong/Facility.cs";
const TAG: &str = "// REPAIRED (port/REPAIRS.md #164)";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    if !tree.exists(P) {
        return Ok((0, "164: Footlong not in tree".to_string()));
    }
    let s = tree
        .get(P)
        .with_context(|| format!("164: missing {P}"))?
        .to_string();
    if s.contains(TAG) {
        return Ok((0, "164: already applied".to_string()));
    }

    for marker in [
        "A1:1814:1:21:32:a0e4c1d2f315bd10:a0e4c1d2f315bd107612e7cb:c72c157e662530b6764ebdc8",
        "A1:1863:1:20:24:7175229a4832431c:7175229a4832431ca8105e97:559f3d1150c990ea256d6e17",
        "A1:1907:1:20:41:c8868103493f1f58:c8868103493f1f58ffc8e5fc:329d38d94ffa7c255c4ac307",
        "A1:1950:1:3:59:915870825b479aab:915870825b479aabb1bccf0d:83a4a20b96474679f3af49bb",
        "A1:1992:1:20:25:527440ea33b9d473:527440ea33b9d47313b4e5b1:3e8fea02e9de6ce9dc529010",
    ] {
        let resolved = resolve_or_literal(&s, marker)?;
        let count = s.matches(&resolved).count();
        if count != 1 {
            bail!("164: placeholder {marker:?} x{count}");
        }
    }

    let s = replace_method_anchored(
        &s,
        "A1:1726:1:2:49:38f378dc192a3d2d:38f378dc192a3d2d57ffd727:d01dc4fb20d364143253dada",
        &format!(
            "\t\tpublic static RunHistorySaveData LoadRunHistory()\n\
\t\t{{\n\
\t\t\t{TAG}: 0x50760B0 tail-calls the component fetch; #087's dead dispatch scaffolding dropped\n\
\t\t\treturn SaveManager.CurrentProfile.GetOrCreateComponent<RunHistorySaveData>(RunHistorySaveDataLocation.Namespace, RunHistorySaveDataLocation.Name);\n\
\t\t}}\n"
        ),
        "164: LoadRunHistory",
    )?;
    let s = replace_method_anchored(
        &s,
        "A1:1766:1:2:50:e6afaca393c4bd82:e6afaca393c4bd8229522486:6c5276448de31a67e215b548",
        &format!(
            "\t\tpublic static void SaveRunHistory(HistoricRun run)\n\
\t\t{{\n\
\t\t\t{TAG}: re-lifted from the machine code (0x507508C)\n\
\t\t\tRunHistorySaveData runHistorySaveData = SaveManager.CurrentProfile.GetOrCreateComponent<RunHistorySaveData>(RunHistorySaveDataLocation.Namespace, RunHistorySaveDataLocation.Name);\n\
\t\t\trunHistorySaveData.Runs.Add(run); {TAG}: ldr x0, [x0, #0x28]; List.Add inlined (24-byte copy)\n\
\t\t\trunHistorySaveData.SetDirtyAndSave();\n\
\t\t}}\n"
        ),
        "164: SaveRunHistory",
    )?;
    let s = replace_method_anchored(
        &s,
        "A1:1827:1:2:36:8963afef41ba7b3e:8963afef41ba7b3e75a19d9e:95096074305a7a9879741bdc",
        &format!(
            "\t\tpublic static void ClearRunHistory()\n\
\t\t{{\n\
\t\t\t{TAG}: re-lifted from the machine code (0x50761D4)\n\
\t\t\tRunHistorySaveData runHistorySaveData = SaveManager.CurrentProfile.GetOrCreateComponent<RunHistorySaveData>(RunHistorySaveDataLocation.Namespace, RunHistorySaveDataLocation.Name);\n\
\t\t\trunHistorySaveData.Runs.Clear(); {TAG}: List.Clear inlined (_size = 0, _version + 1)\n\
\t\t\trunHistorySaveData.SetDirtyAndSave();\n\
\t\t}}\n"
        ),
        "164: ClearRunHistory",
    )?;
    let s = replace_method_anchored(
        &s,
        "A1:1873:1:2:38:1abd65497205346e:1abd65497205346eb90e4f3e:84bacf288b3f2042f5ca0207",
        &format!(
            "\t\tpublic static void SaveInProgressRun()\n\
\t\t{{\n\
\t\t\t{TAG}: re-lifted from the machine code (0x5076324)\n\
\t\t\tInProgressRunSaveData inProgressRunSaveData = SaveManager.CurrentProfile.GetOrCreateComponent<InProgressRunSaveData>(InProgressRunSaveDataLocation.Namespace, InProgressRunSaveDataLocation.Name);\n\
\t\t\tinProgressRunSaveData.run = Run; {TAG}: str x1, [x0, #0x28]\n\
\t\t\tinProgressRunSaveData.SaveImmediate();\n\
\t\t}}\n"
        ),
        "164: SaveInProgressRun",
    )?;
    let s = replace_method_anchored(
        &s,
        "A1:1916:1:2:55:fe7b4ccff1161237:fe7b4ccff11612372f8183f8:9c8c140e6af0e35c0aa5653d",
        &format!(
            "\t\tpublic static bool IsRunInProgress(out FacilityRun run)\n\
\t\t{{\n\
\t\t\t{TAG}: re-lifted from the machine code (0x50764A4)\n\
\t\t\tInProgressRunSaveData inProgressRunSaveData = SaveManager.CurrentProfile.GetOrCreateComponent<InProgressRunSaveData>(InProgressRunSaveDataLocation.Namespace, InProgressRunSaveDataLocation.Name);\n\
\t\t\trun = inProgressRunSaveData.run; {TAG}: ldr x1, [x0, #0x28]\n\
\t\t\treturn inProgressRunSaveData.run != null;\n\
\t\t}}\n"
        ),
        "164: IsRunInProgress",
    )?;
    let s = replace_method_anchored(
        &s,
        "A1:1958:1:2:39:6e7c03585f6a6e49:6e7c03585f6a6e49ee9d82f9:70a734f03638548f3cd6bed3",
        &format!(
            "\t\tpublic static void ClearInProgressRun()\n\
\t\t{{\n\
\t\t\t{TAG}: re-lifted from the machine code (0x50765F4)\n\
\t\t\tInProgressRunSaveData inProgressRunSaveData = SaveManager.CurrentProfile.GetOrCreateComponent<InProgressRunSaveData>(InProgressRunSaveDataLocation.Namespace, InProgressRunSaveDataLocation.Name);\n\
\t\t\tinProgressRunSaveData.run = null; {TAG}: str xzr, [x0, #0x28]\n\
\t\t\tinProgressRunSaveData.SaveImmediate();\n\
\t\t}}\n"
        ),
        "164: ClearInProgressRun",
    )?;
    tree.set(P, s);

    Ok((
        0,
        "164: Facility SaveRunHistory / ClearRunHistory / SaveInProgressRun / IsRunInProgress / ClearInProgressRun re-lifted (+0x28)".to_string(),
    ))
}
