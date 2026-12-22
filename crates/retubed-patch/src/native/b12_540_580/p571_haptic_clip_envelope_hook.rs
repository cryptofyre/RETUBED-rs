use crate::lib_helpers::block_end;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Result};
use regex::Regex;

const N: &str = "571";
const P: &str = "Footlong/Footlong/Haptic.cs";
const TAG: &str = "// REPAIRED (port/REPAIRS.md #571)";

fn find_method(s: &str, signature_rx: &str) -> Result<(usize, usize)> {
    let re = Regex::new(&format!(r"{signature_rx}\s*\{{"))?;
    let ms: Vec<_> = re.find_iter(s).collect();
    if ms.len() != 1 {
        bail!("{N}: {signature_rx}: x{}", ms.len());
    }
    let a = ms[0].end() - 1;
    let b = block_end(s, a)?;
    Ok((a, b))
}

fn edit_method(
    s: &mut String,
    signature_rx: &str,
    line_rx: &str,
    new_lines: &[String],
    what: &str,
    after: bool,
) -> Result<()> {
    let (a, b) = find_method(s, signature_rx)?;
    let body = &s[a..b];
    let re_line = Regex::new(&format!(r"(?m)^(?P<i>[ \t]*){line_rx}[^\n]*\n"))?;
    let ls: Vec<_> = re_line.captures_iter(body).collect();
    if ls.len() != 1 {
        bail!("{N}: {what}: x{}", ls.len());
    }
    let m = ls[0].get(0).unwrap();
    let ind = ls[0].name("i").unwrap().as_str();
    let mut ins = String::new();
    for ln in new_lines {
        ins.push_str(ind);
        ins.push_str(ln);
        ins.push('\n');
    }
    let pos = if after { a + m.end() } else { a + m.start() };
    s.insert_str(pos, &ins);
    Ok(())
}

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let Some(orig) = tree.get(P) else {
        return Ok((0, format!("{N}: Haptic not in this tree - skipped")));
    };
    if orig.contains(TAG) {
        return Ok((0, format!("{N}: already applied")));
    }

    let mut s = orig.to_string();

    let re_trace = Regex::new(r"(?m)^(?P<i>[ \t]*)public static Action<string> PortTrace;[ \t]*\n")?;
    let ms: Vec<_> = re_trace.captures_iter(&s).collect();
    if ms.len() != 1 {
        bail!("{N}: PortTrace field x{}", ms.len());
    }
    let tm = ms[0].get(0).unwrap();
    let insert_pos = tm.end();
    let i = ms[0].name("i").unwrap().as_str();
    let fields = format!(
        "{i}{TAG}: the port clip player (PC without Meta's haptics runtime): plays a clip's envelope, false = not played\n{i}public static Func<ScriptableObject, Player.Handedness, bool> PortClipPlayer;\n\n{i}{TAG}: StopHaptics for the port clip player\n{i}public static Action PortStop;\n\n{i}{TAG}: the port direct-impulse player (hand 0/1, amplitude, duration -> handled) for per-controller shaping and gain\n{i}public static Func<int, float, float, bool> PortImpulsePlayer;\n"
    );
    s.insert_str(insert_pos, &fields);

    edit_method(
        &mut s,
        r"public void PlayHaptic\(string (?P<n>\w+), Controller (?P<c>\w+)\)",
        r"PlayHaptic\(0\.5f, 0\.05f, ControllerHands\(",
        &[
            format!(
                "if (PortClipPlayer != null && clipDictionary != null && clipDictionary.TryGetValue(clipName, out HapticClip namedClip) && PortClipPlayer(namedClip, ControllerHands(controller))) {TAG}: the clip's envelope"
            ),
            "{".to_string(),
            "\treturn;".to_string(),
            "}".to_string(),
        ],
        "PlayHaptic(string, Controller) fallback pulse",
        false,
    )?;

    edit_method(
        &mut s,
        r"public void PlayHaptic\(FootlongHapticClip (?P<n>\w+), Player\.Handedness (?P<h>\w+)\)",
        r"PlayHaptic\(0\.5f, 0\.05f, handedness\);",
        &[
            format!(
                "if (PortClipPlayer != null) {TAG}: as on Quest, through the HapticClip overload (its checks, then the envelope)"
            ),
            "{".to_string(),
            "\tPlayHaptic(clip.hapticClip, handedness);".to_string(),
            "\treturn;".to_string(),
            "}".to_string(),
        ],
        "PlayHaptic(FootlongHapticClip, Handedness) fallback pulse",
        false,
    )?;

    edit_method(
        &mut s,
        r"public void PlayHaptic\(HapticClip (?P<n>\w+), Player\.Handedness (?P<h>\w+)\)",
        r"PlayHaptic\(0\.6f, 0\.06f, handedness\);",
        &[
            format!(
                "if (PortClipPlayer != null && PortClipPlayer(clip, handedness)) {TAG}: the clip's envelope"
            ),
            "{".to_string(),
            "\treturn;".to_string(),
            "}".to_string(),
        ],
        "PlayHaptic(HapticClip, Handedness) fallback pulse",
        false,
    )?;

    edit_method(
        &mut s,
        r"public void StopHaptics\(\)",
        r#"PortTrace\?\.Invoke\("stop"\);"#,
        &[format!(
            "PortStop?.Invoke(); {TAG}: the port clip player stops too"
        )],
        "StopHaptics trace line",
        true,
    )?;

    edit_method(
        &mut s,
        r"public void PlayHaptic\(float (?P<a>\w+), float (?P<d>\w+), Player\.Handedness (?P<h>\w+)\)",
        r"bool sent = xrDevice\.SendHapticImpulse\(0u, num, duration\);",
        &[
            format!(
                "if (PortImpulsePlayer != null && PortImpulsePlayer((handedness != Player.Handedness.Left) ? 1 : 0, num, duration)) {TAG}: per-controller scaling & gain"
            ),
            "{".to_string(),
            "\tPortTrace?.Invoke($\"impulse sent True amplitude {num} duration {duration} hand {handedness}\");".to_string(),
            "\treturn;".to_string(),
            "}".to_string(),
        ],
        "PlayHaptic(float, float, Handedness) PC impulse line",
        false,
    )?;

    for (sig, (want1, want2)) in [
        (
            r"public void PlayHaptic\(string (\w+), Controller (\w+)\)",
            ("clipName", "controller"),
        ),
        (
            r"public void PlayHaptic\(FootlongHapticClip (\w+), Player\.Handedness (\w+)\)",
            ("clip", "handedness"),
        ),
        (
            r"public void PlayHaptic\(HapticClip (\w+), Player\.Handedness (\w+)\)",
            ("clip", "handedness"),
        ),
    ] {
        let re = Regex::new(sig)?;
        let Some(c) = re.captures(&s) else {
            bail!("{N}: signature missing after edit: {sig}");
        };
        let got1 = c.get(1).unwrap().as_str();
        let got2 = c.get(2).unwrap().as_str();
        if (got1, got2) != (want1, want2) {
            bail!("{N}: parameter names {got1}, {got2} (expected ({want1:?}, {want2:?}))");
        }
    }

    tree.set(P.to_string(), s);
    Ok((
        0,
        format!("{N}: Haptic - clips go to the port clip player when set (string / FootlongHapticClip / HapticClip fallbacks), StopHaptics stops it"),
    ))
}
