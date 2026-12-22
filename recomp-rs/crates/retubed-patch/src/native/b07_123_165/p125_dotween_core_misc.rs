use crate::lib_helpers::{replace_method, replace_method_anchored, replace_once};
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{Context, Result};
use regex::{NoExpand, Regex};

const TAG: &str = "// REPAIRED (port/REPAIRS.md #125)";
const TW: &str = "DOTween/DG/Tweening";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    if !tree.has_assembly("DOTween") {
        return Ok((0, "125: no DOTween in the tree".to_string()));
    }

    // PluginsManager
    let p = format!("{TW}/Plugins/Core/PluginsManager.cs");
    let s = tree
        .get(&p)
        .with_context(|| format!("125: missing {p}"))?
        .to_string();
    let s = replace_once(
        &s,
        "A1:51:4:0:195:9945498c1ffea097:7a73c526665f56104c5ea989:7a73c526665f56104c5ea989",
        &format!(
            "\t\t\t{TAG}: the generic context's first type is T1\n\
\t\t\tType typeFromHandle = typeof(T1);\n\
\t\t\tType typeFromHandle2 = typeof(T2);"
        ),
        "125: GetDefaultPlugin handle not found",
    )?;
    let re_pm_note =
        Regex::new(r#"\n\t+//IL_0070: Expected I, but got I8\n\t+__Rewind\.Note\("6 part\(s\)[^\n]*"#)?;
    let s = re_pm_note.replace_all(&s, NoExpand("")).into_owned();
    let s = replace_method_anchored(
        &s,
        "A1:269:1:2:99:98ef4b0b9832c2b1:98ef4b0b9832c2b14a1ab2d3:6be7f63fe35f6e5a35facab8",
        &format!(
            "\t\tpublic static ABSTweenPlugin<T1, T2, TPlugOptions> GetCustomPlugin<TPlugin, T1, T2, TPlugOptions>() where TPlugin : ITweenPlugin, new() where TPlugOptions : struct, IPlugOptions\n\
\t\t{{\n\
\t\t\t{TAG}\n\
\t\t\tType typeFromHandle = typeof(TPlugin);\n\
\t\t\tITweenPlugin value;\n\
\t\t\tif (_customPlugins == null)\n\
\t\t\t{{\n\
\t\t\t\t_customPlugins = new Dictionary<Type, ITweenPlugin>(20);\n\
\t\t\t}}\n\
\t\t\telse if (_customPlugins.TryGetValue(typeFromHandle, out value))\n\
\t\t\t{{\n\
\t\t\t\tgoto IL_found;\n\
\t\t\t}}\n\
\t\t\tvalue = new TPlugin();\n\
\t\t\t_customPlugins.Add(typeFromHandle, value);\n\
\t\t\tIL_found:\n\
\t\t\tif (value == null || !(value is ABSTweenPlugin<T1, T2, TPlugOptions>))\n\
\t\t\t{{\n\
\t\t\t\treturn null;\n\
\t\t\t}}\n\
\t\t\treturn value as ABSTweenPlugin<T1, T2, TPlugOptions>;\n\
\t\t}}\n"
        ),
        "125: PluginsManager.GetCustomPlugin",
    )?;
    tree.set(p, s);

    // PathPlugin
    let p = format!("{TW}/Plugins/PathPlugin.cs");
    let s = tree
        .get(&p)
        .with_context(|| format!("125: missing {p}"))?
        .to_string();
    let s = replace_once(
        &s,
        "A1:104:3:0:121:536349088eb2481b:cd16d2cd3a9477ada4745e78:cd16d2cd3a9477ada4745e78",
        &format!(
            "\t\t\t\tnum = endValue2.wps.Length;\n\
\t\t\t\tif (num > endValue2.minInputWaypoints) {TAG}: Path.minInputWaypoints, inlined"
        ),
        "125: PathPlugin decoder read not found",
    )?;
    tree.set(p, s);

    // CatmullRomDecoder
    let p = format!("{TW}/Plugins/Core/PathCore/CatmullRomDecoder.cs");
    let s = tree
        .get(&p)
        .with_context(|| format!("125: missing {p}"))?
        .to_string();
    let s = replace_method_anchored(
        &s,
        "A1:186:1:2:66:71a4cd0f62b3b396:71a4cd0f62b3b396c8c8b5bc:631dc1a62cf93a92ca6158a9",
        &format!(
            "\t\tinternal void SetWaypointsLengths(Path p, int subdivisions)\n\
\t\t{{\n\
\t\t\t{TAG}\n\
\t\t\tint count = p.wps.Length;\n\
\t\t\tfloat[] wpLengths = new float[count];\n\
\t\t\twpLengths[0] = 0f;\n\
\t\t\tfor (int i = 1; i < count; i++)\n\
\t\t\t{{\n\
\t\t\t\t_PartialControlPs[0].a = ((i == 1) ? p.controlPoints[0].a : p.wps[i - 2]);\n\
\t\t\t\t_PartialWps[0] = p.wps[i - 1];\n\
\t\t\t\t_PartialWps[1] = p.wps[i];\n\
\t\t\t\t_PartialControlPs[1].a = ((i == count - 1) ? p.controlPoints[1].a : p.wps[i + 1]);\n\
\t\t\t\tfloat partialLen = 0f;\n\
\t\t\t\tfloat incr = 1f / (float)subdivisions;\n\
\t\t\t\tVector3 prevP = GetPoint(0f, _PartialWps, p, _PartialControlPs);\n\
\t\t\t\tfor (int c = 1; c < subdivisions + 1; c++)\n\
\t\t\t\t{{\n\
\t\t\t\t\tfloat perc = incr * (float)c;\n\
\t\t\t\t\tVector3 currP = GetPoint(perc, _PartialWps, p, _PartialControlPs);\n\
\t\t\t\t\tpartialLen += Vector3.Distance(currP, prevP);\n\
\t\t\t\t\tprevP = currP;\n\
\t\t\t\t}}\n\
\t\t\t\twpLengths[i] = partialLen;\n\
\t\t\t}}\n\
\t\t\tp.wpLengths = wpLengths;\n\
\t\t}}\n"
        ),
        "125: CatmullRomDecoder.SetWaypointsLengths",
    )?;
    tree.set(p, s);

    // EaseCurve
    let p = format!("{TW}/Core/Easing/EaseCurve.cs");
    let s = tree
        .get(&p)
        .with_context(|| format!("125: missing {p}"))?
        .to_string();
    let s = replace_method_anchored(
        &s,
        "A1:14:1:2:99:1c3eccdfa18ee287:1c3eccdfa18ee2874c343a05:43e32ae983e89a25099c3892",
        &format!(
            "\t\tpublic float Evaluate(float time, float duration, float unusedOvershoot, float unusedPeriod)\n\
\t\t{{\n\
\t\t\t{TAG}\n\
\t\t\tfloat time2 = _animCurve[_animCurve.length - 1].time;\n\
\t\t\treturn _animCurve.Evaluate(time / duration * time2);\n\
\t\t}}\n"
        ),
        "125: EaseCurve.Evaluate",
    )?;
    tree.set(p, s);

    // SafeModeReport
    let p = format!("{TW}/Core/SafeModeReport.cs");
    let s = tree
        .get(&p)
        .with_context(|| format!("125: missing {p}"))?
        .to_string();
    let s = replace_method_anchored(
        &s,
        "A1:23:1:2:40:f4244bfbe7306fd4:f4244bfbe7306fd43b1f638f:b6a0a73f0075ee98ea2fdc96",
        &format!(
            "\t\tpublic void Add(SafeModeReportType type)\n\
\t\t{{\n\
\t\t\t{TAG}\n\
\t\t\tswitch (type)\n\
\t\t\t{{\n\
\t\t\tcase SafeModeReportType.TargetOrFieldMissing:\n\
\t\t\t\ttotMissingTargetOrFieldErrors++;\n\
\t\t\t\tbreak;\n\
\t\t\tcase SafeModeReportType.Callback:\n\
\t\t\t\ttotCallbackErrors++;\n\
\t\t\t\tbreak;\n\
\t\t\tcase SafeModeReportType.StartupFailure:\n\
\t\t\t\ttotStartupErrors++;\n\
\t\t\t\tbreak;\n\
\t\t\tdefault:\n\
\t\t\t\ttotUnsetErrors++;\n\
\t\t\t\tbreak;\n\
\t\t\t}}\n\
\t\t}}\n"
        ),
        "125: SafeModeReport.Add",
    )?;
    tree.set(p, s);

    // ControlPoint
    let p = format!("{TW}/Plugins/Core/PathCore/ControlPoint.cs");
    let s = tree
        .get(&p)
        .with_context(|| format!("125: missing {p}"))?
        .to_string();
    let s = replace_method(
        &s,
        r"public override string ToString\(\)",
        &format!(
            "\t\tpublic override string ToString()\n\
\t\t{{\n\
\t\t\t{TAG}\n\
\t\t\treturn \"[\" + a.ToString() + \" | \" + b.ToString() + \"]\";\n\
\t\t}}\n"
        ),
    )?;
    tree.set(p, s);

    Ok((
        0,
        "125: DOTween: GetDefaultPlugin / GetCustomPlugin, PathPlugin.SetChangeValue, SetWaypointsLengths, EaseCurve.Evaluate, SafeModeReport.Add, ControlPoint.ToString".to_string(),
    ))
}
