use crate::lib_helpers::{remove_type, replace_method, resolve_or_literal};
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Context, Result};

const N: &str = "541";
const TAG: &str = "// REPAIRED (port/REPAIRS.md #541)";
const P: &str = "Footlong/Footlong/PneumaticStation.cs";
const DEBUG_ALIAS_ANCHOR: &str =
    "A1:11:1:0:32:129a33132741f0f2:129a33132741f0f211cf0969:129a33132741f0f211cf0969";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let Some(orig) = tree.get(P) else {
        return Ok((0, format!("{N}: Footlong not in this tree - nothing to do")));
    };
    let mut s = orig.to_string();
    if s.contains(TAG) {
        return Ok((0, format!("{N}: already applied")));
    }
    let re_decl = regex::Regex::new(r"private struct (CG_CreateContainer_d__\d+) : IAsyncStateMachine")?;
    let decl_matches: Vec<_> = re_decl.captures_iter(&s).collect();
    if decl_matches.len() != 1 {
        bail!("{N}: state machine x{}", decl_matches.len());
    }
    let decl = decl_matches[0].get(0).unwrap().as_str().to_string();
    let sm_name = decl_matches[0][1].to_string();
    if !s.contains(&format!("[AsyncStateMachine(typeof({sm_name}))]")) {
        bail!("{N}: kick-off attribute for {sm_name} not found");
    }
    let alias = resolve_or_literal(&s, DEBUG_ALIAS_ANCHOR)?;
    if s.matches(&alias).count() != 1 {
        bail!("{N}: expected the Debug alias");
    }

    let new_method = format!(
        "\t\tprivate async Awaitable CreateContainer()
\t\t{{
\t\t\t{TAG}: re-lifted from <CreateContainer>d__31.MoveNext (0x509E964); the catch from its LSDA
\t\t\ttry
\t\t\t{{
\t\t\t\tInstantiateParameters parameters = default;
\t\t\t\tparameters.parent = null;
\t\t\t\tparameters.scene = default;
\t\t\t\tparameters.worldSpace = false;
\t\t\t\tparameters.originalImmutable = true;
\t\t\t\tAsyncInstantiateOperation<GameObject> asyncOperation = UnityEngine.Object.InstantiateAsync(containerPrefab, parameters);
\t\t\t\tawait asyncOperation;
\t\t\t\tContainer = asyncOperation.Result[0].GetComponent<PneumaticContainer>();
\t\t\t\tContainer.transform.parent = containerMover;
\t\t\t\tContainer.transform.SetLocalPositionAndRotation(Vector3.zero, Quaternion.identity);
\t\t\t\tPneumaticContainer container = Container;
\t\t\t\tif (container.storageMode == PneumaticContainer.StorageMode.Grid)
\t\t\t\t{{
\t\t\t\t\tif (useExtractCapacityChart)
\t\t\t\t\t{{
\t\t\t\t\t\tif (!extractCapacityFlag.TryGetAsset(out FacilityFlagDef asset))
\t\t\t\t\t\t{{
\t\t\t\t\t\t\tthrow new UnassignedReferenceException(\"Extract capacity flag is not set on prefab or is invalid.\");
\t\t\t\t\t\t}}
\t\t\t\t\t\tif (extractCapacityChart == null)
\t\t\t\t\t\t{{
\t\t\t\t\t\t\tthrow new UnassignedReferenceException(\"Extract capacity chart is not set on prefab.\");
\t\t\t\t\t\t}}
\t\t\t\t\t\tint flagValue = FlagManager.GetFlagValue(asset);
\t\t\t\t\t\tExtractCapacityChart.Entry[] levels = extractCapacityChart.Levels;
\t\t\t\t\t\tint last = levels.Length - 1;
\t\t\t\t\t\tContainer.SetGrids(levels[(flagValue >= 0) ? ((flagValue >= last) ? last : flagValue) : 0].Grids);
\t\t\t\t\t}}
\t\t\t\t\telse
\t\t\t\t\t{{
\t\t\t\t\t\tcontainer.SetGrids(defaultContainerGridSizes);
\t\t\t\t\t}}
\t\t\t\t}}
\t\t\t}}
\t\t\tcatch (Exception ex)
\t\t\t{{
\t\t\t\tDebug.LogError(\"Error while spawning pneumatic container. See next error for details.\", this);
\t\t\t\tDebug.LogError(ex, this);
\t\t\t}}
\t\t}}
"
    );

    s = remove_type(&s, &decl)?;
    s = replace_method(&s, r"private Awaitable CreateContainer\(\)", &new_method)
        .with_context(|| format!("{N}: kick-off"))?;
    if s.contains(&sm_name) {
        bail!("{N}: state machine still referenced");
    }
    tree.set(P.to_string(), s);
    Ok((
        0,
        format!(
            "{N}: PneumaticStation.CreateContainer re-lifted (a failed spawn logs two errors and completes, as on Quest)"
        ),
    ))
}
