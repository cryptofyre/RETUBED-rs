use crate::lib_helpers::replace_method;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Result};

const N: &str = "588";
const TAG: &str = "// REPAIRED (port/REPAIRS.md #588)";
const REL: &str = "Footlong/Footlong/MeatmasGiftSpawner.cs";

const SAVE_DATA: &str = r#"		private void SaveData()
		{
			// REPAIRED (port/REPAIRS.md #588): GetOrCreateComponent<SavedMeatmasGiftState> generic virtual dispatch
			ISaveDataScope currentProfile = SaveManager.CurrentProfile;
			NamespacedName giftSaveLocation = GiftSaveLocation;
			SavedMeatmasGiftState state = currentProfile.GetOrCreateComponent<SavedMeatmasGiftState>(giftSaveLocation.Namespace, giftSaveLocation.Name);
			state.OpenedGifts = _openedGifts.ToArray();
			state.SetDirtyAndSave();
		}
"#;

const LOAD_SAVED_DATA: &str = r#"		private void LoadSavedData()
		{
			// REPAIRED (port/REPAIRS.md #588): GetOrCreateComponent<SavedMeatmasGiftState> generic virtual dispatch
			_openedGifts.Clear();
			ISaveDataScope currentProfile = SaveManager.CurrentProfile;
			NamespacedName giftSaveLocation = GiftSaveLocation;
			SavedMeatmasGiftState state = currentProfile.GetOrCreateComponent<SavedMeatmasGiftState>(giftSaveLocation.Namespace, giftSaveLocation.Name);
			if (state == null || state.OpenedGifts == null)
			{
				return;
			}
			for (int i = 0; i < state.OpenedGifts.Length; i++)
			{
				string id = state.OpenedGifts[i];
				if (!_openedGifts.Contains(id))
				{
					_openedGifts.Add(id);
				}
			}
		}
"#;

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let Some(orig) = tree.get(REL) else {
        return Ok((0, format!("{N}: {REL} not in this tree - skipped")));
    };
    if orig.contains(TAG) {
        return Ok((0, format!("{N}: already applied")));
    }

    let s = replace_method(orig, r"private void SaveData\(\)", SAVE_DATA)?;
    let s = replace_method(&s, r"private void LoadSavedData\(\)", LOAD_SAVED_DATA)?;

    if s.contains("__Rewind.") {
        bail!("{N}: {REL} still contains __Rewind.");
    }

    tree.set(REL.to_string(), s);
    Ok((
        0,
        format!("{N}: MeatmasGiftSpawner SaveData / LoadSavedData restored"),
    ))
}
