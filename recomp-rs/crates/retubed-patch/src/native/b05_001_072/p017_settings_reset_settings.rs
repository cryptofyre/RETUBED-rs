use crate::lib_helpers::{block_end, replace_method_anchored};
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Context, Result};
use regex::Regex;

const REL: &str = "Footlong/Footlong/Settings.cs";
const RESET_ANCHOR: &str =
    "A1:538:1:2:27:564f474843c07df8:564f474843c07df855e7ab1c:c128ab7709ba556be619d837";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let s = tree
        .get(REL)
        .with_context(|| format!("017: missing {REL}"))?
        .to_string();
    if s.contains("REPAIRED (port/REPAIRS.md #017)") {
        return Ok((0, "017: already applied".into()));
    }

    let m = Regex::new(r"public void ResetSettings\(\)\s*\{")?
        .find(&s)
        .ok_or_else(|| anyhow::anyhow!("017: ResetSettings not found"))?;
    let brace = m.end() - 1;
    let end = block_end(&s, brace)?;
    let body = &s[brace..end];

    let setting_re = Regex::new(r"(?m)^\s*(setting\.\w+ = current3\.\w+;)$")?;
    let setting_copies: Vec<&str> = setting_re
        .captures_iter(body)
        .map(|c| c.get(1).unwrap().as_str())
        .collect();
    let st_re = Regex::new(
        r"SettingsSO\.Setting\.SettingType settingType = current3\.settingType;\s*setting\.settingType = settingType;",
    )?;
    let cat_re = Regex::new(
        r"(?m)^\s*(settingsCategory\.(?:name|description|isDeveloperOnly|key) = current\.\w+;)$",
    )?;
    let cat_copies: Vec<&str> = cat_re
        .captures_iter(body)
        .map(|c| c.get(1).unwrap().as_str())
        .collect();

    if !st_re.is_match(body) || setting_copies.len() != 30 || cat_copies.len() != 4 {
        bail!(
            "017: anchors ({}, {})",
            setting_copies.len(),
            cat_copies.len()
        );
    }

    let mut setting_lines = Vec::with_capacity(31);
    setting_lines.push("\t\t\t\t\tsetting.settingType = sourceSetting.settingType;".to_string());
    for x in &setting_copies {
        setting_lines.push(format!("\t\t\t\t\t{}", x.replace("current3.", "sourceSetting.")));
    }
    let setting_block = setting_lines.join("\n");

    let cat_lines: Vec<String> = cat_copies
        .iter()
        .map(|x| format!("\t\t\t\t{}", x.replace("current.", "sourceCategory.")))
        .collect();

    let new_method = format!(
        "\t\t// REPAIRED (port/REPAIRS.md #017): enumerator struct copies through List<object>.Enumerator re-lifted to foreach.\n\t\tpublic void ResetSettings()\n\t\t{{\n\t\t\tsettingsCatogories = new List<SettingsSO.SettingsCategory>();\n\t\t\tforeach (SettingsSO.SettingsCategory sourceCategory in settingsSO.settingsCategories)\n\t\t\t{{\n\t\t\t\tSettingsSO.SettingsCategory settingsCategory = new SettingsSO.SettingsCategory();\n{}\n{}\n\t\t\t\tsettingsCategory.settings = new List<SettingsSO.Setting>();\n{}\n\t\t\t\tforeach (SettingsSO.Setting sourceSetting in sourceCategory.settings)\n\t\t\t\t{{\n\t\t\t\t\tSettingsSO.Setting setting = new SettingsSO.Setting();\n{}\n\t\t\t\t\tsettingsCategory.settings.Add(setting);\n\t\t\t\t}}\n\t\t\t\tsettingsCatogories.Add(settingsCategory);\n\t\t\t}}\n\t\t\tOnSettingsChanged?.Invoke();\n\t\t}}",
        cat_lines[0],
        cat_lines[1..3].join("\n"),
        cat_lines[3],
        setting_block
    );

    let s = replace_method_anchored(&s, RESET_ANCHOR, &new_method, "017 ResetSettings")?;
    tree.set(REL, s);
    Ok((0, "017: applied".into()))
}
