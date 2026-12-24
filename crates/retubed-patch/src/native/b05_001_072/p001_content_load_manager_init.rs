use crate::lib_helpers::resolve_spec;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Context, Result};

const REL: &str = "Footlong.Content.System/Footlong/Content/ContentLoadManager.cs";
const START_MARKER: &str =
    "A1:764:4:0:125:d8f2a76bdd5f6c7c:71c9d97fb06dd73bc055afc4:9ea3926d4b51545034f62634";
const END_MARKER: &str =
    "A1:1631:4:0:117:d8f2a76bdd5f6c7c:141e47633137110bc09614ae:35e4aa65b83e4d29ced33f34";
const OLD_KICKOFF: &str =
    "A1:2596:12:0:536:8cf303994961a6e9:be18fe759011d6cf46695a90:be18fe759011d6cf46695a90";

const NEW_METHOD: &str = r#"		// REPAIRED (port/REPAIRS.md #001): re-lifted from the IL2CPP state machine CG_InitializeInternalAsync_d__22.
		private static async Awaitable InitializeInternalAsync(string contentPath, string[] allowedModules)
		{
			await Awaitable.BackgroundThreadAsync();
			if (File.Exists(Path.Combine(contentPath, "do_content_trace")))
			{
				ContentTracing = true;
				Debug.Log("[Content] Content tracing is enabled!");
			}
			string[] files = Directory.GetFiles(contentPath, "*.hdog");
			Debug.Log("[Content] Dir: " + contentPath + "; files: " + string.Join(", ", files.Select(Path.GetFileName)));
			Debug.Log("[Content] Starting pre-pass");
			Dictionary<string, ModuleData> foundModules = new Dictionary<string, ModuleData>();
			foreach (string file in files)
			{
				if (!PackedFile.TryGetFileEntries(file, out PackedFileEntry[] entries))
				{
					Debug.LogError("[Content] Failed to read packed file entries from " + file);
					continue;
				}
				PackedFileEntry infoEntry = entries.FirstOrDefault((PackedFileEntry e) => e.FileType == FourCC.FileTypeInfo);
				if (infoEntry == null)
				{
					Debug.LogError("[Content] Packed file " + file + " has no manifest file entry?");
					continue;
				}
				Debug.Log("[Content] Reading manifest from " + file);
				PackedFileManifest manifest;
				await using (Stream fs = infoEntry.GetStream())
				{
					await using (GZipStream gzs = new GZipStream(fs, CompressionMode.Decompress))
					{
						using (StreamReader reader = new StreamReader(gzs))
						{
							manifest = Newtonsoft.Json.JsonConvert.DeserializeObject<PackedFileManifest>(await reader.ReadToEndAsync());
						}
					}
				}
				if (!foundModules.TryGetValue(manifest.ModuleNamespace, out ModuleData module))
				{
					module = new ModuleData(manifest.ModuleNamespace);
					foundModules.Add(manifest.ModuleNamespace, module);
				}
				if (manifest.FileIndex == 0)
				{
					module.Manifest = manifest;
				}
				// entries[0] is the info/manifest entry; the native loop starts at index 1.
				for (int i = 1; i < entries.Length; i++)
				{
					module.Files.Add(entries[i]);
				}
			}
			await Awaitable.MainThreadAsync();
			Debug.Log("[Content] Finished pre-pass");
			foreach (ModuleData module in foundModules.Values)
			{
				if (module.Namespace.StartsWith("footlong") && !allowedModules.Contains(module.Namespace))
				{
					Debug.Log("[Content] Skipping module " + module.Namespace + " because it is not allowed.");
					continue;
				}
				ModulesByName.Add(module.Namespace, module);
				Debug.Log("[Content] Loading content from module " + module.Namespace);
				PackedFileEntry persistentEntry = module.Files.FirstOrDefault((PackedFileEntry f) => f.FileType == FourCC.FileTypeAssetBundlePersistent);
				if (persistentEntry == null)
				{
					Debug.LogError("[Content] Module " + module.Namespace + " has no persistent bundle entry?");
					continue;
				}
				AssetBundleCreateRequest persistentBundleLoadReq = AssetBundle.LoadFromFileAsync(persistentEntry.SourceFile, 0u, persistentEntry.Offset);
				await Awaitable.FromAsyncOperation(persistentBundleLoadReq);
				module.PersistentBundle = persistentBundleLoadReq.assetBundle;
				AssetBundleRequest refAssetsLoadReq = module.PersistentBundle.LoadAllAssetsAsync<ReferencableAsset>();
				await Awaitable.FromAsyncOperation(refAssetsLoadReq);
				int externalCount = 0;
				foreach (ReferencableAsset asset in refAssetsLoadReq.allAssets.Cast<ReferencableAsset>())
				{
					if (asset.RefId.ModuleName != module.Namespace)
					{
						Debug.LogError(string.Format("[Content] {0} does not match module's namespace ({1}). Skipping.", asset.RefId, module.Namespace));
						continue;
					}
					Type type = asset.GetType();
					if (!ReferencableAssetsByType.TryGetValue(type, out List<ReferencableAsset> byType))
					{
						byType = new List<ReferencableAsset>();
						ReferencableAssetsByType.Add(type, byType);
					}
					ReferencableAssetsByExtRef.Add(asset.RefId.RefId, asset);
					byType.Add(asset);
					externalCount++;
				}
				foreach (PackedFileEntry f in module.Files.Where((PackedFileEntry e) => e.FileType == FourCC.FileTypeAssetBundleReferenced))
				{
					BundleLoadData bundleLoadData = new BundleLoadData
					{
						File = f
					};
					BundlesByName.Add(f.FileName, bundleLoadData);
					if (module.Manifest.BundleDependencyMap.TryGetValue(f.FileName, out List<string> dependencies))
					{
						bundleLoadData.Dependencies = dependencies;
					}
				}
				int internalCount = 0;
				foreach (KeyValuePair<string, string> pair in module.Manifest.AssetToBundleMap)
				{
					string assetName = pair.Key;
					string bundleName = pair.Value;
					if (BundlesByName.TryGetValue(bundleName, out BundleLoadData bundle))
					{
						if (!AssetsByGuid.TryAdd(assetName, new AssetLoadData
						{
							Bundle = bundle,
							AssetName = assetName
						}))
						{
							Debug.LogError("[Content] Two modules have an asset with the same name? What? '" + assetName);
						}
						else
						{
							internalCount++;
						}
					}
					else
					{
						Debug.LogError("[Content] Asset " + assetName + " in module " + module.Namespace + " is in bundle " + bundleName + ", but that bundle doesn't exist?");
					}
				}
				int remapCount = 0;
				foreach (KeyValuePair<string, string> pair in module.Manifest.RefIdRemaps)
				{
					string fromRef = pair.Key;
					string toRef = pair.Value;
					if (!ReferenceUtils.TryParseRef(fromRef, out string fromModule, out string _))
					{
						Debug.LogError("[Content] Module '" + module.Namespace + "' tried to remap from an invalid RefID '" + fromRef + "'.");
					}
					else if (fromModule != module.Namespace)
					{
						Debug.LogError("[Content] Module '" + module.Namespace + "' tried to remap a RefID that doesn't belong to it '" + fromRef + "'.");
					}
					else if (!ReferenceUtils.TryParseRef(toRef, out string _, out string _))
					{
						Debug.LogError("[Content] Module '" + module.Namespace + "' tried to remap to an invalid RefID '" + toRef + "'.");
					}
					else if (!ExtRefRemaps.TryAdd(fromRef, toRef))
					{
						Debug.LogError("[Content] Module '" + module.Namespace + "' contains more than one remap for RefID '" + fromRef + "'.");
					}
					else
					{
						remapCount++;
					}
				}
				Debug.Log(string.Format("[Content] Registered {0} external, {1} internal, and {2} remapped assets from {3}", externalCount, internalCount, remapCount, module.Namespace));
			}
			Debug.Log("[Content] Finished registering assets from modules.");
		}
"#;

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let s = tree
        .get(REL)
        .with_context(|| format!("001: missing {REL}"))?
        .to_string();

    let Some(start) = resolve_spec(&s, START_MARKER)? else {
        return Ok((0, "already applied (state machine not found)".into()));
    };
    let end = match resolve_spec(&s, END_MARKER)? {
        Some(e) => e,
        None => {
            let re = regex::Regex::new(
                r"(?m)^\t\t\[StructLayout\(\(LayoutKind\)3\)\]\n\t\t\[CompilerGenerated\]\n\t\tprivate struct CG_LoadBundleAsync_d__\d+ : IAsyncStateMachine\n",
            )?;
            re.find(&s)
                .ok_or_else(|| anyhow::anyhow!("001: end_marker (CG_LoadBundleAsync_d__) not found"))?
                .as_str()
                .to_string()
        }
    };
    let a = s
        .find(&start)
        .ok_or_else(|| anyhow::anyhow!("001: start_marker not found"))?;
    let b = s
        .find(&end)
        .ok_or_else(|| anyhow::anyhow!("001: end_marker not found"))?;
    let s = format!("{}{}", &s[..a], &s[b..]);

    let Some(kickoff) = resolve_spec(&s, OLD_KICKOFF)? else {
        bail!("kickoff stub not found; file changed?");
    };
    if !s.contains(&kickoff) {
        bail!("kickoff stub not found; file changed?");
    }
    let s = s.replace(&kickoff, NEW_METHOD);
    tree.set(REL, s);
    Ok((0, "applied 001".into()))
}
