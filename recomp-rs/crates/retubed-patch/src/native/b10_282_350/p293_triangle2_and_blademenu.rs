use crate::lib_helpers::{replace_method, replace_once};
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::Result;

const TAG: &str = "// REPAIRED (port/REPAIRS.md #293)";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let mut msgs = Vec::new();

    let p1 = "Footlong/Habrador_Computational_Geometry/Triangle2.cs";
    if let Some(orig) = tree.get(p1) {
        if orig.contains(TAG) {
            msgs.push("293: Triangle2 already applied".into());
        } else {
            let new_method = format!(
                "\t\tpublic void ChangeOrientation()\n\
\t\t{{\n\
\t\t\tMyVector2 myVector = p1; {TAG}: ext v0.16b, v0.16b, v0.16b, #8 - p1 <-> p2\n\
\t\t\tp1 = p2;\n\
\t\t\tp2 = myVector;\n\
\t\t}}"
            );
            let s = replace_method(orig, r"public void ChangeOrientation\(\)", &new_method)?;
            tree.set(p1, s);
            msgs.push("293: Triangle2.ChangeOrientation swap".into());
        }
    } else {
        msgs.push(format!("293: {p1} not in this tree"));
    }

    let p2 = "Footlong/BladeMenu_OptionsCategory.cs";
    if let Some(orig) = tree.get(p2) {
        if orig.contains(TAG) {
            msgs.push("293: BladeMenu_OptionsCategory already applied".into());
        } else {
            let new_text = format!(
                "\t\tSettingsMenuItem component = transform.gameObject.GetComponent<SettingsMenuItem>();\n\
\t\tKeyValuePair<string, SettingsSO.Setting> keyValuePair = settingsForMenu[idx];\n\
\t\tSettingsSO.Setting.SettingType settingsType = keyValuePair.Value.settingType; {TAG}: value + 0x34\n\
\t\tKeyValuePair<string, SettingsSO.Setting> keyValuePair2 = settingsForMenu[idx];\n\
\t\tstring label = keyValuePair2.Value.name; {TAG}: value + 0x18\n\
\t\tKeyValuePair<string, SettingsSO.Setting> keyValuePair3 = settingsForMenu[idx];\n\
\t\tcomponent.Setup(settingsType, label, keyValuePair3.Value.key); {TAG}: value + 0x10\n"
            );
            let s = replace_once(
                orig,
                "A1:48:9:0:839:7bdf11101937931d:46bced158744d9dc14c1e258:f48ea0144d8baf10a4d681d6",
                &new_text,
                "293: ProvideData",
            )?;
            tree.set(p2, s);
            msgs.push("293: BladeMenu_OptionsCategory.ProvideData setting fields".into());
        }
    } else {
        msgs.push(format!("293: {p2} not in this tree"));
    }

    Ok((0, msgs.join("; ")))
}
