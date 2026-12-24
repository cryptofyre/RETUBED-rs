use crate::lib_helpers::{relift, remove_type, replace_method};
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Context, Result};
use regex::Regex;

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

const ABANDON_BODY: &str = r#"		// REPAIRED (port/REPAIRS.md #002): re-lifted from CG_AbandonLoadRequest_d__32<T>.
		internal static async void AbandonLoadRequest<T>(IContentLoadRequest<T> req) where T : UnityEngine.Object
		{
			try
			{
				if (!req.Completed)
				{
					await req;
				}
			}
			finally
			{
				if (req.Handle != null && !req.Handle.Released)
				{
					req.Handle.Release();
				}
			}
		}
"#;

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let mut msgs = Vec::with_capacity(4);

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

    let src = tree
        .get(REL)
        .with_context(|| format!("002: missing {REL}"))?
        .to_string();
    let re_bundle = Regex::new(r"private struct CG_LoadBundleAsync_d__\d+ : IAsyncStateMachine")?;
    let bundle_decl = re_bundle
        .find(&src)
        .map(|m| m.as_str().to_string());
    if let Some(decl) = bundle_decl {
        let (_c, m) = relift(
            tree,
            REL,
            &decl,
            r"private static Awaitable LoadBundleAsync\(BundleLoadData data\)",
            LOAD_BUNDLE_BODY,
            "002b LoadBundleAsync",
        )?;
        msgs.push(m);
    } else if !src.contains("private static async Awaitable LoadBundleAsync(") {
        bail!("002b LoadBundleAsync: state machine not found and kickoff is not async Awaitable");
    } else {
        msgs.push("002b LoadBundleAsync: already applied".into());
    }

    let src = tree.get(REL).unwrap().to_string();
    let re_internal =
        Regex::new(r"private struct CG_LoadInternalAssetAsync_d__\d+ : IAsyncStateMachine")?;
    let internal_decl = re_internal
        .find(&src)
        .map(|m| m.as_str().to_string());
    if let Some(decl) = internal_decl {
        let (_c, m) = relift(
            tree,
            REL,
            &decl,
            r"private static Awaitable LoadInternalAssetAsync\(AssetLoadData data, InternalReference reference\)",
            LOAD_INTERNAL_BODY,
            "002c LoadInternalAssetAsync",
        )?;
        msgs.push(m);
    } else if !src.contains("private static async Awaitable LoadInternalAssetAsync(") {
        bail!("002c LoadInternalAssetAsync: state machine not found and kickoff is not async Awaitable");
    } else {
        msgs.push("002c LoadInternalAssetAsync: already applied".into());
    }

    let src = tree.get(REL).unwrap().to_string();
    let re_abandon = Regex::new(
        r"private struct CG_AbandonLoadRequest_d__\d+<T> : IAsyncStateMachine where T : UnityEngine\.Object",
    )?;
    if let Some(m_ab) = re_abandon.find(&src) {
        let decl = m_ab.as_str().to_string();
        let updated = remove_type(&src, &decl)?;
        let updated = replace_method(
            &updated,
            r"internal static void AbandonLoadRequest<T>\(IContentLoadRequest<T> req\) where T : UnityEngine\.Object",
            ABANDON_BODY,
        )?;
        tree.set(REL, updated);
        msgs.push("002d AbandonLoadRequest: applied".into());
    } else {
        msgs.push("002d AbandonLoadRequest: not present or already applied".into());
    }

    Ok((0, msgs.join("; ")))
}
