use crate::lib_helpers::replace_once;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::Result;

const TAG: &str = "// REPAIRED (port/REPAIRS.md #421)";
const PLAT: &str = "Footlong/Footlong/Platforms/PCVRPlatform.cs";
const SHIM: &str = "Footlong/Footlong/PortCompat/PortI2Languages.cs";

const CODE: &str = "// Port-added (port/REPAIRS.md #421) - NOT recovered code: the game's I2 Localization table on PC.\n\
using System.IO;\n\
using System.Text;\n\
using I2.Loc;\n\
using UnityEngine;\n\
\n\
namespace Footlong.PortCompat\n\
{\n\
\t// The Quest player loads the Resources asset \"I2Languages\" (LanguageSourceAsset); the PC player has no such\n\
\t// Resource. This builds the same asset from <content dir>/i2languages.json (tools/build_i2_languages.py) and puts it\n\
\t// in I2's ResourceManager.Assets, where ResourceManager.GetAsset finds it before trying Resources.Load.\n\
\tinternal static class PortI2Languages\n\
\t{\n\
\t\tpublic const string FileName = \"i2languages.json\";\n\
\n\
\t\t// LocalizationManager.GlobalSources[0] (LocalizationManager's static constructor)\n\
\t\tpublic const string AssetName = \"I2Languages\";\n\
\n\
\t\tpublic static string LoadedFrom { get; private set; }\n\
\n\
\t\t[RuntimeInitializeOnLoadMethod(RuntimeInitializeLoadType.BeforeSceneLoad)]\n\
\t\tprivate static void RegisterAtStartup()\n\
\t\t{\n\
\t\t\tif (Application.isMobilePlatform)\n\
\t\t\t{\n\
\t\t\t\treturn;\n\
\t\t\t}\n\
\t\t\tRegister(global::Footlong.Platforms.PCVRPlatform.ContentDirectory);\n\
\t\t}\n\
\n\
\t\tpublic static void Register(string contentDir)\n\
\t\t{\n\
\t\t\tif (LoadedFrom != null)\n\
\t\t\t{\n\
\t\t\t\treturn;\n\
\t\t\t}\n\
\t\t\tstring file = Path.Combine(contentDir ?? \"\", FileName);\n\
\t\t\tif (!File.Exists(file))\n\
\t\t\t{\n\
\t\t\t\tDebug.LogWarning(\"[PortI2Languages] no \" + file + \": the game's I2 Localization table is missing, texts show their terms (port/unity_test_kit/tools/build_i2_languages.py)\");\n\
\t\t\t\treturn;\n\
\t\t\t}\n\
\t\t\tLanguageSourceAsset asset = ScriptableObject.CreateInstance<LanguageSourceAsset>();\n\
\t\t\tasset.name = AssetName;\n\
\t\t\tasset.hideFlags = HideFlags.DontUnloadUnusedAsset;\n\
\t\t\tJsonUtility.FromJsonOverwrite(File.ReadAllText(file, Encoding.UTF8), asset);\n\
\t\t\tI2.Loc.ResourceManager manager = I2.Loc.ResourceManager.pInstance;\n\
\t\t\tUnityEngine.Object[] assets = manager.Assets ?? new UnityEngine.Object[0];\n\
\t\t\tUnityEngine.Object[] withTable = new UnityEngine.Object[assets.Length + 1];\n\
\t\t\tassets.CopyTo(withTable, 0);\n\
\t\t\twithTable[assets.Length] = asset;\n\
\t\t\tmanager.Assets = withTable;\n\
\t\t\tLoadedFrom = file;\n\
\t\t\tDebug.Log(\"[PortI2Languages] \" + file + \": \" + asset.mSource.mTerms.Count + \" terms, \" + asset.mSource.mLanguages.Count + \" languages\");\n\
\t\t}\n\
\t}\n\
}\n";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let Some(s) = tree.get(PLAT) else {
        return Ok((
            0,
            "421: no Footlong PCVRPlatform in the tree - nothing to do".to_string(),
        ));
    };
    if !s.contains(TAG) {
        let old =
            "A1:32:12:0:252:611a0fb30e005fb3:347aa126367fba471190e752:347aa126367fba471190e752";
        let new = format!(
            "\t\tpublic override string ContentLoadPath => ContentDirectory; {TAG}\n\
\n\
\t\t// {}: static, for code that runs before the platform object exists (PortI2Languages)\n\
\t\tinternal static string ContentDirectory\n\
\t\t{{\n\
\t\t\tget\n\
\t\t\t{{\n\
\t\t\t\tstring dir = Arg(\"-footlong-content\");\n\
\t\t\t\tif (string.IsNullOrEmpty(dir))\n\
\t\t\t\t{{\n\
\t\t\t\t\tdir = Path.Combine(Path.GetDirectoryName(Application.dataPath), \"Content\");\n\
\t\t\t\t}}\n\
\t\t\t\treturn dir;\n\
\t\t\t}}\n\
\t\t}}",
            TAG.trim_start_matches(['/', ' '])
        );
        let out = replace_once(s, old, &new, "421: PCVRPlatform.ContentLoadPath anchor")?;
        tree.set(PLAT.to_string(), out);
    }

    if tree.get(SHIM) != Some(CODE) {
        tree.set(SHIM.to_string(), CODE.to_string());
    }
    Ok((0, "421: PCVRPlatform.ContentDirectory + PortI2Languages".to_string()))
}
