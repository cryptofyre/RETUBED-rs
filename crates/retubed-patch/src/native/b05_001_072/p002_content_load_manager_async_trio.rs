use crate::lib_helpers::relift;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::Result;

const REL: &str = "Footlong.Content.System/Footlong/Content/ContentLoadManager.cs";

const UNINIT_BODY: &str = r#"		// REPAIRED (port/REPAIRS.md #002): re-lifted from CG_UninitializeAsync_d__21.
		private static async Awaitable UninitializeAsync()
		{
			Debug.Log("[Content] Unloading existing content");
			foreach (KeyValuePair<string, BundleLoadData> pair in BundlesByName)
			{
				BundleLoadData bundle = pair.Value;
				if (bundle.LoadedBundle != null)
				{
					await Awaitable.FromAsyncOperation(bundle.LoadedBundle.UnloadAsync(unloadAllLoadedObjects: true));
				}
			}
			foreach (KeyValuePair<string, ModuleData> pair in ModulesByName)
			{
				await Awaitable.FromAsyncOperation(pair.Value.PersistentBundle.UnloadAsync(unloadAllLoadedObjects: true));
			}
			ReferencableAssetsByExtRef.Clear();
			ExtRefRemaps.Clear();
			foreach (KeyValuePair<Type, List<ReferencableAsset>> pair in ReferencableAssetsByType)
			{
				pair.Value.Clear();
			}
			AssetsByGuid.Clear();
			BundlesByName.Clear();
			ModulesByName.Clear();
		}
"#;

const LOAD_BUNDLE_BODY: &str = r#"		// REPAIRED (port/REPAIRS.md #002): re-lifted from CG_LoadBundleAsync_d__33.
		private static async Awaitable LoadBundleAsync(BundleLoadData data)
		{
			if (data.LoadedBundle != null)
			{
				return;
			}
			if (data.CompletionSource != null)
			{
				if (ContentTracing)
				{
					Debug.Log("[Content] Bundle " + data.File.FileName + " is already loading, waiting for completion.");
				}
				await data.WaitTask;
				return;
			}
			data.CompletionSource = new AwaitableCompletionSource();
			data.WaitTask = AsSystemTask(data.CompletionSource.Awaitable);
			foreach (string dependency in data.Dependencies)
			{
				if (!BundlesByName.TryGetValue(dependency, out BundleLoadData dependencyBundle))
				{
					// Original behavior: bail out without completing data.CompletionSource.
					Debug.LogError("[Content] Could not load " + data.File.FileName + ": unknown dependency " + dependency);
					return;
				}
				await LoadBundleAsync(dependencyBundle);
				IncrementBundleRefCount(dependencyBundle);
			}
			if (ContentTracing)
			{
				Debug.Log("[Content] Loading asset bundle asynchronously " + data.File.FileName);
			}
			data.AsyncOperation = AssetBundle.LoadFromFileAsync(data.File.SourceFile, 0u, data.File.Offset);
			await Awaitable.FromAsyncOperation(data.AsyncOperation);
			if (data.AsyncOperation != null)
			{
				if (ContentTracing)
				{
					Debug.Log("[Content] Asynchronous load for bundle " + data.File.FileName + " completed");
				}
				data.CompleteAsyncOperation();
			}
			else if (ContentTracing)
			{
				Debug.Log("[Content] Asynchronous load for bundle " + data.File.FileName + " was preempted");
			}
		}
"#;

const LOAD_INTERNAL_BODY: &str = r#"		// REPAIRED (port/REPAIRS.md #002): re-lifted from CG_LoadInternalAssetAsync_d__35.
		private static async Awaitable LoadInternalAssetAsync(AssetLoadData data, InternalReference reference)
		{
			await LoadBundleAsync(data.Bundle);
			IncrementBundleRefCount(data.Bundle);
			if (data.LoadedObject != null)
			{
				return;
			}
			if (data.CompletionSource != null)
			{
				if (ContentTracing)
				{
					Debug.Log("[Content] Waiting for existing asynchronous asset load " + data.AssetName);
				}
				await data.WaitTask;
				return;
			}
			if (ContentTracing)
			{
				Debug.Log("[Content] Loading asset asynchronously " + data.AssetName);
			}
			data.CompletionSource = new AwaitableCompletionSource();
			data.WaitTask = AsSystemTask(data.CompletionSource.Awaitable);
			data.AsyncOperation = data.Bundle.LoadedBundle.LoadAssetWithSubAssetsAsync(data.AssetName);
			await Awaitable.FromAsyncOperation(data.AsyncOperation);
			if (data.AsyncOperation != null)
			{
				if (ContentTracing)
				{
					Debug.Log("[Content] Completed asynchronous asset load " + data.AssetName);
				}
				data.CompleteAsyncOperation(reference);
			}
			else if (ContentTracing)
			{
				Debug.Log("[Content] Asynchronous asset load was preempted " + data.AssetName);
			}
		}
"#;

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let mut msgs = Vec::with_capacity(3);

    let (c, m) = relift(
        tree,
        REL,
        "private struct CG_UninitializeAsync_d__21 : IAsyncStateMachine",
        r"private static Awaitable UninitializeAsync\(\)",
        UNINIT_BODY,
        "002a UninitializeAsync",
    )?;
    if c {
    }
    msgs.push(m);

    let (c, m) = relift(
        tree,
        REL,
        "private struct CG_LoadBundleAsync_d__33 : IAsyncStateMachine",
        r"private static Awaitable LoadBundleAsync\(BundleLoadData data\)",
        LOAD_BUNDLE_BODY,
        "002b LoadBundleAsync",
    )?;
    if c {
    }
    msgs.push(m);

    let (c, m) = relift(
        tree,
        REL,
        "private struct CG_LoadInternalAssetAsync_d__35 : IAsyncStateMachine",
        r"private static Awaitable LoadInternalAssetAsync\(AssetLoadData data, InternalReference reference\)",
        LOAD_INTERNAL_BODY,
        "002c LoadInternalAssetAsync",
    )?;
    if c {
    }
    msgs.push(m);

    Ok((0, msgs.join("; ")))
}
