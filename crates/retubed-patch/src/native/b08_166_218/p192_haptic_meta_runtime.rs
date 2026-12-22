use crate::lib_helpers::replace_once;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::Result;

const TAG: &str = "// REPAIRED (port/REPAIRS.md #192)";
const P: &str = "Footlong/Footlong/Haptic.cs";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    if !tree.exists(P) {
        return Ok((0, "192: no Footlong in the tree - nothing to do".into()));
    }
    if !tree.has_assembly("Oculus.Haptics") {
        // with Rewind's stub Oculus.Haptics every call throws NullReferenceException: #069's PC paths are the right ones
        return Ok((
            0,
            "192: Oculus.Haptics is not recovered in this tree (stub) - nothing to do".into(),
        ));
    }
    let mut s = tree.get(P).unwrap().to_string();
    if s.contains(TAG) {
        return Ok((0, "192: already applied".into()));
    }

    // OnAwake: the Quest dictionary fill, and the player whenever the runtime is there
    s = replace_once(
        &s,
        "A1:34:4:0:235:acfa6971b946e7c4:51beaff90bdbef0a93c8fcea:51beaff90bdbef0a93c8fcea",
        &format!(
            "\t\t\t\t\tdictionary2.Add(hapticClip.name, hapticClip); {TAG}: as on Quest (0x832B218); the clips load with Oculus.Haptics recovered"
        ),
        "192: OnAwake dictionary",
    )?;
    s = replace_once(
        &s,
        "A1:59:5:0:222:390084222e5a559d:236784841ca4d8709bdbe6ca:236784841ca4d8709bdbe6ca",
        &format!(
            "\t\t\tif (!UseMetaRuntime)\n\
\t\t\t{{\n\
\t\t\t\treturn; {TAG}: PC without Meta's haptics runtime: the #069 fallback pulses\n\
\t\t\t}}\n\
\t\t\tHapticClipPlayer hapticClipPlayer = new HapticClipPlayer();"
        ),
        "192: OnAwake player",
    )?;

    // the clip overloads: the fallback only without the runtime
    s = replace_once(
        &s,
        "A1:67:4:0:111:28d0863d7df4743e:fe0410ad237235f7a8eb2b6f:fe0410ad237235f7a8eb2b6f",
        &format!(
            "\t\tpublic void PlayHaptic(string clipName, Controller controller)\n\
\t\t{{\n\
\t\t\tPortTrace?.Invoke($\"clip name {{clipName}} controller {{controller}}\"); {TAG}: kit trace\n\
\t\t\tif (!UseMetaRuntime) {TAG}: was !Application.isMobilePlatform\n\
\t\t\t{{"
        ),
        "192: PlayHaptic(string, Controller)",
    )?;
    s = replace_once(
        &s,
        "A1:79:4:0:111:0ce57edb0b1f63e1:e9ab5e29f9f55c94b4868f1e:e9ab5e29f9f55c94b4868f1e",
        &format!(
            "\t\tpublic void PlayHaptic(HapticClip clip, Controller controller)\n\
\t\t{{\n\
\t\t\tPortTrace?.Invoke($\"clip {{(clip != null ? clip.name : \"null\")}} controller {{controller}}\"); {TAG}: kit trace\n\
\t\t\tif (!UseMetaRuntime) {TAG}: was !Application.isMobilePlatform\n\
\t\t\t{{"
        ),
        "192: PlayHaptic(HapticClip, Controller)",
    )?;
    s = replace_once(
        &s,
        "A1:106:4:0:70:9c44274af005d1ed:6c53d7c3a093578815235242:6c53d7c3a093578815235242",
        &format!(
            "\t\t\tPortTrace?.Invoke($\"footlong clip {{(clip != null ? clip.name : \"null\")}} -> {{((clip != null && clip.hapticClip != null) ? clip.hapticClip.name : \"null\")}} hand {{handedness}}\"); {TAG}: kit trace\n\
\t\t\tif (clip != null)\n\
\t\t\t{{\n\
\t\t\t\tif (!UseMetaRuntime) {TAG}: was !Application.isMobilePlatform\n\
\t\t\t\t{{"
        ),
        "192: PlayHaptic(FootlongHapticClip, Handedness)",
    )?;
    s = replace_once(
        &s,
        "A1:122:4:0:126:643d1f1632e1891b:4ef5e7ee3091753f7c66e3e2:4ef5e7ee3091753f7c66e3e2",
        &format!(
            "\t\t\tPortTrace?.Invoke($\"clip {{(clip != null ? clip.name : \"null\")}} hand {{handedness}} supported {{supported}}\"); {TAG}: kit trace\n\
\t\t\tif (handedness != Player.Handedness.None && !(clip == null) && supported)\n\
\t\t\t{{\n\
\t\t\t\tif (!UseMetaRuntime) {TAG}: was !Application.isMobilePlatform\n\
\t\t\t\t{{"
        ),
        "192: PlayHaptic(HapticClip, Handedness)",
    )?;
    s = replace_once(
        &s,
        "A1:163:5:0:107:761a1f38da1d7d93:4f4cb46f344c6416fe0bb77d:4f4cb46f344c6416fe0bb77d",
        &format!(
            "\t\t\tPortTrace?.Invoke($\"impulse amplitude {{amplitude}} duration {{duration}} hand {{handedness}}\"); {TAG}: kit trace\n\
\t\t\tif (handedness == Player.Handedness.None)\n\
\t\t\t{{\n\
\t\t\t\treturn;\n\
\t\t\t}}\n\
\t\t\tfloat num = Mathf.Clamp01(amplitude);"
        ),
        "192: PlayHaptic(float, float, Handedness)",
    )?;
    s = replace_once(
        &s,
        "A1:192:2:0:31:110f18d36572b715:5d5f6fbd5f38168c08d39952:5d5f6fbd5f38168c08d39952",
        &format!(
            "\t\tpublic void StopHaptics()\n\
\t\t{{\n\
\t\t\tPortTrace?.Invoke(\"stop\"); {TAG}: kit trace"
        ),
        "192: StopHaptics",
    )?;

    // the runtime probe and the trace hook
    s = replace_once(
        &s,
        "A1:20:2:0:26:2bc257620600ea37:f0e49bae45ff6bd17d043b61:f0e49bae45ff6bd17d043b61",
        &format!(
            "\t\tprivate bool supported;\n\
\n\
\t\t{TAG}: PORT - Meta's native haptics runtime (haptics_sdk). The Quest build ships it (libhaptics_sdk.so); on PC it\n\
\t\t// is haptics_sdk.dll from Meta's Haptics SDK package, present only if installed with the player. Without it every\n\
\t\t// Oculus.Haptics call throws DllNotFoundException, so the #069 OpenXR pulses stand in.\n\
\t\tprivate static int metaRuntime = -1;\n\
\n\
\t\tpublic static Action<string> PortTrace;\n\
\n\
\t\tprivate static bool UseMetaRuntime\n\
\t\t{{\n\
\t\t\tget\n\
\t\t\t{{\n\
\t\t\t\tif (Application.isMobilePlatform)\n\
\t\t\t\t{{\n\
\t\t\t\t\treturn true;\n\
\t\t\t\t}}\n\
\t\t\t\tif (metaRuntime < 0)\n\
\t\t\t\t{{\n\
\t\t\t\t\tstring why;\n\
\t\t\t\t\ttry\n\
\t\t\t\t\t{{\n\
\t\t\t\t\t\tmetaRuntime = (global::Oculus.Haptics.Haptics.Instance != null) ? 1 : 0;\n\
\t\t\t\t\t\twhy = (metaRuntime == 1) ? (\"initialized, \" + (global::Oculus.Haptics.Haptics.IsPCMHaptics ? \"OVRPlugin backend\" : \"callback backend\")) : \"did not initialize\";\n\
\t\t\t\t\t}}\n\
\t\t\t\t\tcatch (Exception ex)\n\
\t\t\t\t\t{{\n\
\t\t\t\t\t\tmetaRuntime = 0;\n\
\t\t\t\t\t\twhy = ((ex is DllNotFoundException || ex is EntryPointNotFoundException) ? \"not installed (\" : \"failed (\") + ex.GetType().Name + \": \" + ex.Message + \")\";\n\
\t\t\t\t\t}}\n\
\t\t\t\t\tDebug.Log(\"[Haptic] Meta haptics runtime: \" + why + ((metaRuntime == 1) ? \"; clip haptics as on Quest\" : \"; OpenXR pulse fallback (#069)\"));\n\
\t\t\t\t}}\n\
\t\t\t\treturn metaRuntime == 1;\n\
\t\t\t}}\n\
\t\t}}\n"
        ),
        "192: fields",
    )?;

    tree.set(P, s);
    Ok((0,
        "192: Haptic - Quest clip path whenever Meta's haptics runtime initializes, #069 fallback otherwise; kit trace".into(),
    ))
}
