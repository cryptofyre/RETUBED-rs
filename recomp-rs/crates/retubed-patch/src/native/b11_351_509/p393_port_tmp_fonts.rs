use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Result};

const P: &str = "Footlong/Footlong/PortCompat/PortTmpFonts.cs";
const GUARD: &str = "Footlong/Footlong/PortCompat/PortResources.cs";

const BODY: &str = "// Port-added (port/REPAIRS.md #393) - NOT recovered code: TMP <font=\"...\"> tags naming the game's built-in font assets\n\
// (Quest: data.unity3d/resources.assets \"Fonts & Materials/...\"), which a PC player does not have as Resources.\n\
using System.Collections.Generic;\n\
using TMPro;\n\
using UnityEngine;\n\
using UnityEngine.TextCore.LowLevel;\n\
\n\
namespace Footlong.PortCompat\n\
{\n\
\tinternal static class PortTmpFonts\n\
\t{\n\
\t\tprivate const string SourceFontPrefix = \"porttmp/\";\n\
\n\
\t\tprivate static readonly Dictionary<string, TMP_FontAsset> _cache = new Dictionary<string, TMP_FontAsset>();\n\
\n\
\t\t[RuntimeInitializeOnLoadMethod(RuntimeInitializeLoadType.BeforeSceneLoad)]\n\
\t\tprivate static void Install()\n\
\t\t{\n\
\t\t\tTMP_Text.OnFontAssetRequest -= Request;\n\
\t\t\tTMP_Text.OnFontAssetRequest += Request;\n\
\t\t}\n\
\n\
\t\tprivate static TMP_FontAsset Request(int hashCode, string name)\n\
\t\t{\n\
\t\t\tif (string.IsNullOrEmpty(name))\n\
\t\t\t{\n\
\t\t\t\treturn null;\n\
\t\t\t}\n\
\t\t\tif (_cache.TryGetValue(name, out TMP_FontAsset cached))\n\
\t\t\t{\n\
\t\t\t\treturn cached;\n\
\t\t\t}\n\
\t\t\tstring resourcePath = TMP_Settings.defaultFontAssetPath + name;\n\
\t\t\tTMP_FontAsset fontAsset = Resources.Load<TMP_FontAsset>(resourcePath);\n\
\t\t\tif (fontAsset == null)\n\
\t\t\t{\n\
\t\t\t\tFont sourceFont = PortResources.Load<Font>(SourceFontPrefix + resourcePath);\n\
\t\t\t\tif (sourceFont != null)\n\
\t\t\t\t{\n\
\t\t\t\t\t// the game's FA6SDF creation settings: 90 pt sampling, padding 9, SDFAA, 1024 x 1024, dynamic, multi-atlas\n\
\t\t\t\t\tfontAsset = TMP_FontAsset.CreateFontAsset(sourceFont, 90, 9, GlyphRenderMode.SDFAA, 1024, 1024, AtlasPopulationMode.Dynamic, true);\n\
\t\t\t\t\tif (fontAsset != null)\n\
\t\t\t\t\t{\n\
\t\t\t\t\t\tint slash = name.LastIndexOf('/');\n\
\t\t\t\t\t\tfontAsset.name = slash >= 0 ? name.Substring(slash + 1) : name;\n\
\t\t\t\t\t}\n\
\t\t\t\t}\n\
\t\t\t\tDebug.Log(\"[PortTmpFonts] <font=\\\"\" + name + \"\\\">: \" + (fontAsset != null ? \"built from the game's source font \" + sourceFont.name : \"no font asset (no Resource, no \" + SourceFontPrefix + resourcePath + \" in builtin_resources.unity3d)\"));\n\
\t\t\t}\n\
\t\t\t_cache[name] = fontAsset;\n\
\t\t\treturn fontAsset;\n\
\t\t}\n\
\t}\n\
}\n";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    if !tree.exists(GUARD) {
        return Ok((0, "393: Footlong (PortCompat) not in this tree".to_string()));
    }
    if let Some(cur) = tree.get(P) {
        if cur == BODY {
            return Ok((0, "393: already applied".to_string()));
        }
        bail!("393: PortTmpFonts.cs exists with other content");
    }
    tree.set(P.to_string(), BODY.to_string());
    Ok((0, "393: PortTmpFonts.cs added".to_string()))
}
