use crate::lib_helpers::replace_method_anchored;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Context, Result};

const REL: &str = "Footlong/Footlong/Settings.cs";

const LOAD_ANCHOR: &str =
    "A1:269:1:2:26:10bd42d0553a9244:10bd42d0553a9244e30e3c78:c8a463c91089d2e871192236";
const GET_INT_ANCHOR: &str =
    "A1:642:1:2:43:e255ef02616bf592:e255ef02616bf592f6190bac:1bebd8a095899f761d1d2135";

const INT_CASES: &[(&str, &str, Option<&str>)] = &[
    ("Language", "language", Some("SettingsSO.Setting.Language")),
    ("NPCDamage", "npcDamageValue", Some("DifficultyManager.Damage")),
    ("UnitSystem", "unitSystemValue", Some("UnitConversion.UnitSystem")),
    ("GoreMode", "goreModeValue", Some("GoreManager.GoreMode")),
    (
        "SmoothMoveMode",
        "smoothMoveValue",
        Some("LocomotionController.SmoothMoveMode"),
    ),
    ("Int", "intValue", None),
    (
        "PowerUpDuration",
        "powerUpDurationValue",
        Some("DifficultyManager.PowerupDuration"),
    ),
    ("TurnMode", "turnValue", Some("LocomotionController.TurnMode")),
    (
        "ResolutionMode",
        "resolutionValue",
        Some("SettingsSO.Setting.ResolutionMode"),
    ),
    ("Gravity", "gravityValue", Some("Gravity.GravityMode")),
    ("PlayerDamage", "playerDamageValue", Some("DifficultyManager.Damage")),
    ("Enum", "enumIndex", None),
    (
        "ArmswingerBaseSpeed",
        "armswingerBaseSpeedValue",
        Some("LocomotionController.ArmswingerBaseSpeed"),
    ),
    (
        "StickOrientation",
        "stickOrientationValue",
        Some("LocomotionController.StickOrientation"),
    ),
    (
        "TeleportMode",
        "teleportValue",
        Some("RaycastCharacterController.TeleportMode"),
    ),
    ("Hand", "handValue", Some("Input.XRHand")),
];

const GET_INT_METHOD: &str = r#"		// REPAIRED (port/REPAIRS.md #015): int/long unbox paths were merged by the recovery.
		private int? GetIntValue(object savedValue)
		{
			if (savedValue is int i)
			{
				return i;
			}
			if (savedValue is float f)
			{
				return (int)f;
			}
			if (savedValue is double d)
			{
				return (int)d;
			}
			if (savedValue is long l)
			{
				return (int)l;
			}
			if (savedValue is IConvertible)
			{
				return Convert.ToInt32(savedValue);
			}
			return null;
		}"#;

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let s = tree
        .get(REL)
        .with_context(|| format!("015: missing {REL}"))?
        .to_string();
    if s.contains("REPAIRED (port/REPAIRS.md #015)") {
        return Ok((0, "015: already applied".into()));
    }

    for &(_, fld, cast) in INT_CASES {
        let probe = match cast {
            Some(c) => format!("current.{fld} = ({c})"),
            None => format!("current.{fld} = "),
        };
        if !s.contains(&probe) {
            bail!("015: anchor {probe}");
        }
    }

    let mut arms: Vec<String> = Vec::new();
    arms.push(
        "\t\t\t\t\tcase SettingsSO.Setting.SettingType.Bool:\n\t\t\t\t\t\tif (value is bool b)\n\t\t\t\t\t\t{\n\t\t\t\t\t\t\tsetting.boolValue = b;\n\t\t\t\t\t\t}\n\t\t\t\t\t\tbreak;"
            .to_string(),
    );
    for &(st, fld, cast) in INT_CASES {
        let rhs = match cast {
            Some(c) => format!("({c})i.Value"),
            None => "i.Value".to_string(),
        };
        arms.push(format!(
            "\t\t\t\t\tcase SettingsSO.Setting.SettingType.{st}:\n\t\t\t\t\t{{\n\t\t\t\t\t\tint? i = GetIntValue(value);\n\t\t\t\t\t\tif (i.HasValue)\n\t\t\t\t\t\t{{\n\t\t\t\t\t\t\tsetting.{fld} = {rhs};\n\t\t\t\t\t\t}}\n\t\t\t\t\t\tbreak;\n\t\t\t\t\t}}"
        ));
    }
    arms.push(
        "\t\t\t\t\tcase SettingsSO.Setting.SettingType.Float:\n\t\t\t\t\t{\n\t\t\t\t\t\tfloat? f = GetFloatValue(value);\n\t\t\t\t\t\tif (f.HasValue)\n\t\t\t\t\t\t{\n\t\t\t\t\t\t\tsetting.floatValue = f.Value;\n\t\t\t\t\t\t}\n\t\t\t\t\t\tbreak;\n\t\t\t\t\t}"
            .to_string(),
    );
    for &(st, ty, fld) in &[
        ("String", "string", "stringValue"),
        ("Vector2", "Vector2", "vector2Value"),
        ("Vector3", "Vector3", "vector3Value"),
    ] {
        arms.push(format!(
            "\t\t\t\t\tcase SettingsSO.Setting.SettingType.{st}:\n\t\t\t\t\t\tif (value is {ty} v{st})\n\t\t\t\t\t\t{{\n\t\t\t\t\t\t\tsetting.{fld} = v{st};\n\t\t\t\t\t\t}}\n\t\t\t\t\t\tbreak;"
        ));
    }
    arms.push(
        "\t\t\t\t\tdefault:\n\t\t\t\t\t\tthrow new ArgumentOutOfRangeException();".to_string(),
    );

    let load = format!(
        "\t\t// REPAIRED (port/REPAIRS.md #015): interface/generic-virtual dispatch plumbing and Nullable.HasValue bits restored.\n\t\tpublic void LoadSettings()\n\t\t{{\n\t\t\tISaveDataScope currentProfile = SaveManager.CurrentProfile;\n\t\t\t_saveData = currentProfile.GetOrCreateComponent<SettingsSaveData>(_saveDataLocation.Namespace, _saveDataLocation.Name);\n\t\t\tforeach (SettingsSO.Setting setting in settings.Values)\n\t\t\t{{\n\t\t\t\tif (!_saveData.Settings.TryGetValue(setting.key, out object value))\n\t\t\t\t{{\n\t\t\t\t\tcontinue;\n\t\t\t\t}}\n\t\t\t\tswitch (setting.settingType)\n\t\t\t\t{{\n{}\n\t\t\t\t}}\n\t\t\t}}\n\t\t\tOnSettingsChanged?.Invoke();\n\t\t}}",
        arms.join("\n")
    );

    let s = replace_method_anchored(&s, LOAD_ANCHOR, &load, "015 LoadSettings")?;
    let s = replace_method_anchored(&s, GET_INT_ANCHOR, GET_INT_METHOD, "015 GetIntValue")?;
    tree.set(REL, s);
    Ok((0, "015: applied".into()))
}
