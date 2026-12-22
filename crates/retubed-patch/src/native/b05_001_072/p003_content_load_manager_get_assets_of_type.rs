use crate::lib_helpers::{remove_type, replace_method};
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{Context, Result};

const REL: &str = "Footlong.Content.System/Footlong/Content/ContentLoadManager.cs";
const DECL: &str = "private sealed class CG_CG_GetAssetsOfType_g__EnumerateAssetsOfType_24_0_d<T>";

const NEW_METHOD: &str = r#"		// REPAIRED (port/REPAIRS.md #003): re-lifted from the iterator class CG_CG_GetAssetsOfType_g__EnumerateAssetsOfType_24_0_d<T>.
		public static IEnumerable<T> GetAssetsOfType<T>() where T : ReferencableAsset
		{
			return EnumerateAssetsOfType();
			static IEnumerable<T> EnumerateAssetsOfType()
			{
				if (ReferencableAssetsByType.TryGetValue(typeof(T), out List<ReferencableAsset> assets))
				{
					foreach (ReferencableAsset asset in assets)
					{
						yield return asset as T;
					}
				}
			}
		}
"#;

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let s = tree
        .get(REL)
        .with_context(|| format!("003: missing {REL}"))?
        .to_string();
    if !s.contains(DECL) {
        return Ok((0, "003: already applied".into()));
    }
    let s = remove_type(&s, DECL)?;
    let s = replace_method(
        &s,
        r"public static IEnumerable<T> GetAssetsOfType<T>\(\) where T : ReferencableAsset",
        NEW_METHOD,
    )?;
    tree.set(REL, s);
    Ok((0, "003: applied".into()))
}
