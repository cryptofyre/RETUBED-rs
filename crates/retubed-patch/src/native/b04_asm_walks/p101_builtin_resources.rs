use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::Result;
use fancy_regex::Regex as FancyRegex;
use std::sync::LazyLock;

const SHIM_REL: &str = "Footlong/Footlong/PortCompat/PortResources.cs";
const SHIM: &str = r#"// Port-added (port/REPAIRS.md #101) - NOT recovered code: the game's built-in Resources on PC.
using System;
using System.IO;
using UnityEngine;

namespace Footlong.PortCompat
{
	internal static class PortResources
	{
		public const string BundleFile = "builtin_resources.unity3d";

		private static AssetBundle _bundle;

		private static bool _tried;

		private static AssetBundle Bundle
		{
			get
			{
				if (!_tried && Platform.Current != null)
				{
					_tried = true;
					string path = Path.Combine(Platform.Current.ContentLoadPath ?? "", BundleFile);
					if (File.Exists(path))
					{
						_bundle = AssetBundle.LoadFromFile(path);
						Debug.Log("[PortResources] " + (_bundle != null ? "loaded " : "could not load ") + path);
					}
					else
					{
						Debug.LogWarning("[PortResources] no " + path + ": the game's built-in Resources are missing (port/unity_test_kit/tools/build_resources_bundle.py)");
					}
				}
				return _bundle;
			}
		}

		public static T Load<T>(string path) where T : UnityEngine.Object
		{
			T found = Resources.Load<T>(path);
			if (found != null)
			{
				return found;
			}
			AssetBundle bundle = Bundle;
			return bundle != null ? bundle.LoadAsset<T>(path.ToLowerInvariant()) : null;
		}

		public static UnityEngine.Object Load(string path, Type type)
		{
			UnityEngine.Object found = Resources.Load(path, type);
			if (found != null)
			{
				return found;
			}
			AssetBundle bundle = Bundle;
			return bundle != null ? bundle.LoadAsset(path.ToLowerInvariant(), type) : null;
		}

		public static UnityEngine.Object Load(string path)
		{
			return Load(path, typeof(UnityEngine.Object));
		}
	}
}
"#;

static CALL_RE: LazyLock<FancyRegex> = LazyLock::new(|| {
    crate::lib_helpers::compile_fancy(r"(?<![\w.])(?:UnityEngine\.)?Resources\.Load(?=(?:<[\w.]+>)?\()").unwrap()
});

pub fn run(tree: &mut SourceTree, _ctx: &NativeCtx<'_>) -> Result<(i32, String)> {
    tree.set(SHIM_REL.to_string(), SHIM.to_string());

    let mut n = 0usize;
    let mut files = 0usize;
    for rel in tree.assembly_paths("Footlong") {
        if rel == SHIM_REL {
            continue;
        }
        let s = tree.get(&rel).unwrap().to_string();
        if !s.contains("Resources.Load") {
            continue;
        }
        let mut k = 0usize;
        let t = CALL_RE
            .replace_all(&s, |_caps: &fancy_regex::Captures| {
                k += 1;
                "global::Footlong.PortCompat.PortResources.Load"
            })
            .into_owned();
        if k > 0 {
            tree.set(rel, t);
            n += k;
            files += 1;
        }
    }

    Ok((
        0,
        format!("101: PortResources shim; {n} Resources.Load sites in {files} files"),
    ))
}
