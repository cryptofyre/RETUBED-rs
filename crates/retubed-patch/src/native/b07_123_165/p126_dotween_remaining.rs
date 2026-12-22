use crate::lib_helpers::{replace_exact, replace_method, replace_once, resolve_or_literal};
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{Context, Result};
use regex::{NoExpand, Regex};

const TAG: &str = "// REPAIRED (port/REPAIRS.md #126)";
const TW: &str = "DOTween/DG/Tweening";
const NOTE_THIS: &str = r#"\n\t+__Rewind\.Note\("\d part\(s\) of this method were not recovered: an instance method called on an object the code did not keep"\);"#;

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    if !tree.has_assembly("DOTween") {
        return Ok((0, "126: no DOTween in the tree".to_string()));
    }

    let re_note_this = Regex::new(NOTE_THIS)?;

    // Tween.OnTweenCallback<T>
    let p = format!("{TW}/Tween.cs");
    let s = tree
        .get(&p)
        .with_context(|| format!("126: missing {p}"))?
        .to_string();
    let s = replace_method(
        &s,
        r"internal static bool OnTweenCallback<T>\(TweenCallback<T> callback, Tween t, T param\)",
        &format!(
            "\t\tinternal static bool OnTweenCallback<T>(TweenCallback<T> callback, Tween t, T param)\n\
\t\t{{\n\
\t\t\t{TAG}: re-lifted from the machine code (0x52D78EC)\n\
\t\t\tif (DOTween.useSafeMode)\n\
\t\t\t{{\n\
\t\t\t\ttry\n\
\t\t\t\t{{\n\
\t\t\t\t\tcallback(param);\n\
\t\t\t\t}}\n\
\t\t\t\tcatch (Exception ex)\n\
\t\t\t\t{{\n\
\t\t\t\t\tif (Debugger.ShouldLogSafeModeCapturedError())\n\
\t\t\t\t\t{{\n\
\t\t\t\t\t\tDebugger.LogSafeModeCapturedError(string.Format(\"An error inside a tween callback was taken care of ({{0}}) \\u25ba {{1}}\", ex.TargetSite, ex.Message), t);\n\
\t\t\t\t\t}}\n\
\t\t\t\t\tDOTween.safeModeReport.Add(SafeModeReport.SafeModeReportType.Callback);\n\
\t\t\t\t\treturn false;\n\
\t\t\t\t}}\n\
\t\t\t}}\n\
\t\t\telse\n\
\t\t\t{{\n\
\t\t\t\tcallback(param);\n\
\t\t\t}}\n\
\t\t\treturn true;\n\
\t\t}}\n"
        ),
    )?;
    tree.set(p, s);

    // Vector3ArrayPlugin
    let p = format!("{TW}/Plugins/Vector3ArrayPlugin.cs");
    let s = tree
        .get(&p)
        .with_context(|| format!("126: missing {p}"))?
        .to_string();
    let s = replace_method(
        &s,
        r"public override float GetSpeedBasedDuration\(Vector3ArrayOptions options, float unitsXSecond, Vector3\[\] changeValue\)",
        &format!(
            "\t\tpublic override float GetSpeedBasedDuration(Vector3ArrayOptions options, float unitsXSecond, Vector3[] changeValue)\n\
\t\t{{\n\
\t\t\t{TAG}\n\
\t\t\tfloat totDuration = 0f;\n\
\t\t\tint len = changeValue.Length;\n\
\t\t\tfor (int i = 0; i < len; i++)\n\
\t\t\t{{\n\
\t\t\t\tfloat duration = changeValue[i].magnitude / options.durations[i];\n\
\t\t\t\toptions.durations[i] = duration;\n\
\t\t\t\ttotDuration += duration;\n\
\t\t\t}}\n\
\t\t\treturn totDuration;\n\
\t\t}}\n"
        ),
    )?;
    let mut axis = String::new();
    for c in ['x', 'y', 'z'] {
        let cu = c.to_ascii_uppercase();
        axis.push_str(&format!(
            "\t\t\tcase AxisConstraint.{cu}:\n\
\t\t\t{{\n\
\t\t\t\tVector3 res = getter();\n\
\t\t\t\tres.{c} = startValue[index].{c} + incrementValue.{c} + changeValue[index].{c} * easeVal;\n\
\t\t\t\tif (options.snapping)\n\
\t\t\t\t{{\n\
\t\t\t\t\tres.{c} = (float)Math.Round(res.{c});\n\
\t\t\t\t}}\n\
\t\t\t\tsetter(res);\n\
\t\t\t\tbreak;\n\
\t\t\t}}\n"
        ));
    }
    let mut s = replace_method(
        &s,
        r"public override void EvaluateAndApply\(Vector3ArrayOptions options, Tween t,",
        &format!(
            "\t\tpublic override void EvaluateAndApply(Vector3ArrayOptions options, Tween t, bool isRelative, DOGetter<Vector3> getter, DOSetter<Vector3> setter, float elapsed, Vector3[] startValue, Vector3[] changeValue, float duration, bool usingInversePosition, int newCompletedSteps, UpdateNotice updateNotice)\n\
\t\t{{\n\
\t\t\t{TAG}\n\
\t\t\tVector3 incrementValue = Vector3.zero;\n\
\t\t\tif (t.loopType == LoopType.Incremental)\n\
\t\t\t{{\n\
\t\t\t\tint iterations = (t.isComplete ? (t.completedLoops - 1) : t.completedLoops);\n\
\t\t\t\tif (iterations > 0)\n\
\t\t\t\t{{\n\
\t\t\t\t\tint end = startValue.Length - 1;\n\
\t\t\t\t\tincrementValue = (startValue[end] + changeValue[end] - startValue[0]) * (float)iterations;\n\
\t\t\t\t}}\n\
\t\t\t}}\n\
\t\t\tif (t.isSequenced && t.sequenceParent.loopType == LoopType.Incremental)\n\
\t\t\t{{\n\
\t\t\t\tint iterations2 = ((t.loopType == LoopType.Incremental) ? t.loops : 1) * (t.sequenceParent.isComplete ? (t.sequenceParent.completedLoops - 1) : t.sequenceParent.completedLoops);\n\
\t\t\t\tif (iterations2 > 0)\n\
\t\t\t\t{{\n\
\t\t\t\t\tint end2 = startValue.Length - 1;\n\
\t\t\t\t\tincrementValue += (startValue[end2] + changeValue[end2] - startValue[0]) * (float)iterations2;\n\
\t\t\t\t}}\n\
\t\t\t}}\n\
\t\t\tint index = 0;\n\
\t\t\tfloat segmentElapsed = 0f;\n\
\t\t\tfloat segmentDuration = 0f;\n\
\t\t\tint len = options.durations.Length;\n\
\t\t\tfloat count = 0f;\n\
\t\t\tfor (int i = 0; i < len; i++)\n\
\t\t\t{{\n\
\t\t\t\tsegmentDuration = options.durations[i];\n\
\t\t\t\tcount += segmentDuration;\n\
\t\t\t\tif (elapsed > count)\n\
\t\t\t\t{{\n\
\t\t\t\t\tsegmentElapsed += segmentDuration;\n\
\t\t\t\t\tcontinue;\n\
\t\t\t\t}}\n\
\t\t\t\tindex = i;\n\
\t\t\t\tsegmentElapsed = elapsed - segmentElapsed;\n\
\t\t\t\tbreak;\n\
\t\t\t}}\n\
\t\t\tfloat easeVal = EaseManager.Evaluate(t.easeType, t.customEase, segmentElapsed, segmentDuration, t.easeOvershootOrAmplitude, t.easePeriod);\n\
\t\t\tswitch (options.axisConstraint)\n\
\t\t\t{{\n\
{axis}\t\t\tdefault:\n\
\t\t\t{{\n\
\t\t\t\tVector3 res = default(Vector3);\n\
\t\t\t\tres.x = startValue[index].x + incrementValue.x + changeValue[index].x * easeVal;\n\
\t\t\t\tres.y = startValue[index].y + incrementValue.y + changeValue[index].y * easeVal;\n\
\t\t\t\tres.z = startValue[index].z + incrementValue.z + changeValue[index].z * easeVal;\n\
\t\t\t\tif (options.snapping)\n\
\t\t\t\t{{\n\
\t\t\t\t\tres.x = (float)Math.Round(res.x);\n\
\t\t\t\t\tres.y = (float)Math.Round(res.y);\n\
\t\t\t\t\tres.z = (float)Math.Round(res.z);\n\
\t\t\t\t}}\n\
\t\t\t\tsetter(res);\n\
\t\t\t\tbreak;\n\
\t\t\t}}\n\
\t\t\t}}\n\
\t\t}}\n"
        ),
    )?;
    let using_sys = resolve_or_literal(
        &s,
        "A1:1:1:0:13:f622329f717c750f:f622329f717c750ffc8fe0c4:f622329f717c750ffc8fe0c4",
    )?;
    if !s.contains(&using_sys) {
        s = format!("using System;\n{s}");
    }
    tree.set(p, s);

    // StringPlugin
    let p = format!("{TW}/Plugins/StringPlugin.cs");
    let s = tree
        .get(&p)
        .with_context(|| format!("126: missing {p}"))?
        .to_string();
    let tag_body = &TAG[3..];
    let s = replace_once(
        &s,
        r#"__Rewind.Opaque<string>("__load8(174275280L)")"#,
        &format!(r#""<.*?(>)" /* {tag_body} */"#),
        "126: StringPlugin.Append pattern load not found",
    )?;
    let s = re_note_this.replace_all(&s, NoExpand("")).into_owned();
    let re_str_note = Regex::new(
        r#"\n\t+__Rewind\.Note\("1 part\(s\) of this method were not recovered: load: absolute address 0xA633AD0"\);"#,
    )?;
    let s = re_str_note.replace_all(&s, NoExpand("")).into_owned();
    tree.set(p, s);

    // DOTweenComponent
    let p = format!("{TW}/Core/DOTweenComponent.cs");
    let mut s = tree
        .get(&p)
        .with_context(|| format!("126: missing {p}"))?
        .to_string();
    for f in ["totCallbackErrors", "totUnsetErrors"] {
        let old = format!(r#"((__Rewind.Opaque<int>("__undefined()") != 0) ? {f} : DOTween.safeModeReport.{f})"#);
        s = replace_once(
            &s,
            &old,
            &format!("DOTween.safeModeReport.{f}"),
            &format!("126: OnDestroy {f} choice not found"),
        )?;
    }
    let re_dt_note = Regex::new(
        r#"\n\t+__Rewind\.Note\("1 part\(s\) of this method were not recovered: native operation left in the code \(undefined\)"\);"#,
    )?;
    let s = re_dt_note.replace_all(&s, NoExpand("")).into_owned();
    tree.set(p, s);

    // CirclePlugin
    let p = format!("{TW}/Plugins/CirclePlugin.cs");
    let mut s = tree
        .get(&p)
        .with_context(|| format!("126: missing {p}"))?
        .to_string();
    for recv in ["circlePlugin", "circlePlugin2"] {
        let old = format!("{recv}.GetPositionOnCircle(options, num)");
        s = replace_once(
            &s,
            &old,
            &format!("GetPositionOnCircle(options, num) /* {tag_body}: on this */"),
            &format!("126: CirclePlugin {recv} receiver not found"),
        )?;
    }
    tree.set(p, s);

    for rel in [
        format!("{TW}/Plugins/CirclePlugin.cs"),
        format!("{TW}/Plugins/Core/PathCore/LinearDecoder.cs"),
    ] {
        let s = tree
            .get(&rel)
            .with_context(|| format!("126: missing {rel}"))?
            .to_string();
        let s = re_note_this.replace_all(&s, NoExpand("")).into_owned();
        tree.set(rel, s);
    }

    if tree.has_assembly("DOTween.Modules") {
        let p = "DOTween.Modules/DG/Tweening/DOTweenModulePhysics2D.cs";
        let s = tree
            .get(p)
            .with_context(|| format!("126: missing {p}"))?
            .to_string();
        let old = "\t\t\t\t\tarray[num3].x = BitConverter.Int32BitsToSingle(BitConverter.SingleToInt32Bits(path.x)[num3]);\n\
\t\t\t\t\tarray[num3].y = BitConverter.Int32BitsToSingle(path[num3] >> 32);\n\
\t\t\t\t\tarray[num3].z = 0f;";
        let s = replace_exact(
            &s,
            old,
            &format!("\t\t\t\t\tarray[num3] = path[num3]; {TAG}: Vector2 -> Vector3"),
            2,
            "126: Physics2D path copies",
        )?;
        tree.set(p, s);
    }

    Ok((
        0,
        "126: DOTween: OnTweenCallback<T>, Vector3ArrayPlugin x2, StringPlugin.Append pattern, OnDestroy; Modules: Rigidbody2D DOPath / DOLocalPath".to_string(),
    ))
}
