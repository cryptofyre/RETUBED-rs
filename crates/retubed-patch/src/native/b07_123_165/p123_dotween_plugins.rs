use crate::lib_helpers::{
    replace_method, replace_method_anchored, replace_once, resolve_or_literal,
};
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{Context, Result};
use regex::{NoExpand, Regex};

const TAG: &str = "// REPAIRED (port/REPAIRS.md #123)";
const PL: &str = "DOTween/DG/Tweening/Plugins";
const TC: &str = "TweenerCore<Quaternion, Vector3, QuaternionOptions>";

const INCR: &str = "\t\t\tif (t.loopType == LoopType.Incremental)\n\
\t\t\t{\n\
\t\t\t\tstartValue += changeValue * (float)(t.isComplete ? (t.completedLoops - 1) : t.completedLoops);\n\
\t\t\t}\n\
\t\t\tif (t.isSequenced && t.sequenceParent.loopType == LoopType.Incremental)\n\
\t\t\t{\n\
\t\t\t\tstartValue += changeValue * (float)((t.loopType == LoopType.Incremental) ? t.loops : 1) * (float)(t.sequenceParent.isComplete ? (t.sequenceParent.completedLoops - 1) : t.sequenceParent.completedLoops);\n\
\t\t\t}\n\
\t\t\tfloat easeVal = EaseManager.Evaluate(t.easeType, t.customEase, elapsed, duration, t.easeOvershootOrAmplitude, t.easePeriod);\n";

fn vector_plugin(tree: &mut SourceTree, cls: &str, vt: &str, comps: &[&str]) -> Result<String> {
    let mut axis_cases = String::new();
    let mut adds = String::new();
    let mut rounds = String::new();
    for c in comps {
        let cu = c.to_ascii_uppercase();
        axis_cases.push_str(&format!(
            "\t\t\tcase AxisConstraint.{cu}:\n\
\t\t\t{{\n\
\t\t\t\t{vt} res = getter();\n\
\t\t\t\tres.{c} = startValue.{c} + changeValue.{c} * easeVal;\n\
\t\t\t\tif (options.snapping)\n\
\t\t\t\t{{\n\
\t\t\t\t\tres.{c} = (float)Math.Round(res.{c});\n\
\t\t\t\t}}\n\
\t\t\t\tsetter(res);\n\
\t\t\t\tbreak;\n\
\t\t\t}}\n"
        ));
        adds.push_str(&format!(
            "\t\t\t\tstartValue.{c} += changeValue.{c} * easeVal;\n"
        ));
        rounds.push_str(&format!(
            "\t\t\t\t\tstartValue.{c} = (float)Math.Round(startValue.{c});\n"
        ));
    }
    let sig = format!(
        "public override void EvaluateAndApply(VectorOptions options, Tween t, bool isRelative, DOGetter<{vt}> getter, DOSetter<{vt}> setter, float elapsed, {vt} startValue, {vt} changeValue, float duration, bool usingInversePosition, int newCompletedSteps, UpdateNotice updateNotice)"
    );
    let body = format!(
        "\t\t{sig}\n\
\t\t{{\n\
\t\t\t{TAG}\n\
{INCR}\t\t\tswitch (options.axisConstraint)\n\
\t\t\t{{\n\
{axis_cases}\t\t\tdefault:\n\
{adds}\t\t\t\tif (options.snapping)\n\
\t\t\t\t{{\n\
{rounds}\t\t\t\t}}\n\
\t\t\t\tsetter(startValue);\n\
\t\t\t\tbreak;\n\
\t\t\t}}\n\
\t\t}}\n"
    );
    let p = format!("{PL}/{cls}.cs");
    let s = tree
        .get(&p)
        .with_context(|| format!("123: missing {p}"))?
        .to_string();
    let mut s = replace_method(&s, &regex::escape(&sig), &body)?;
    let using_sys = resolve_or_literal(
        &s,
        "A1:1:1:0:13:f622329f717c750f:f622329f717c750ffc8fe0c4:f622329f717c750ffc8fe0c4",
    )?;
    if !s.contains(&using_sys) {
        s = format!("using System;\n{s}");
    }
    tree.set(p, s);
    Ok(format!("{cls}.EvaluateAndApply"))
}

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    if !tree.has_assembly("DOTween") {
        return Ok((0, "123: no DOTween in the tree".to_string()));
    }

    let mut done: Vec<String> = Vec::new();
    done.push(vector_plugin(tree, "Vector2Plugin", "Vector2", &["x", "y"])?);
    done.push(vector_plugin(
        tree,
        "Vector3Plugin",
        "Vector3",
        &["x", "y", "z"],
    )?);
    done.push(vector_plugin(
        tree,
        "Vector4Plugin",
        "Vector4",
        &["x", "y", "z", "w"],
    )?);

    // QuaternionPlugin
    let p = format!("{PL}/QuaternionPlugin.cs");
    let s = tree
        .get(&p)
        .with_context(|| format!("123: missing {p}"))?
        .to_string();
    let s = replace_method_anchored(
        &s,
        "A1:18:1:2:100:b6d990746e5cdc55:b6d990746e5cdc558c65f1cc:da081b1b46baff90a4989d63",
        &format!(
            "\t\tpublic override void SetFrom({TC} t, bool isRelative)\n\
\t\t{{\n\
\t\t\t{TAG}\n\
\t\t\tVector3 prevEndVal = t.endValue;\n\
\t\t\tt.endValue = t.getter().eulerAngles;\n\
\t\t\tif (t.plugOptions.rotateMode == RotateMode.FastBeyond360)\n\
\t\t\t{{\n\
\t\t\t\tt.startValue = GetEulerValForCalculations(t, prevEndVal + t.endValue, t.endValue);\n\
\t\t\t}}\n\
\t\t\telse if (t.plugOptions.rotateMode == RotateMode.Fast && !t.isRelative)\n\
\t\t\t{{\n\
\t\t\t\tt.startValue = GetEulerValForCalculations(t, prevEndVal, t.endValue);\n\
\t\t\t}}\n\
\t\t\telse\n\
\t\t\t{{\n\
\t\t\t\tQuaternion rot = t.getter();\n\
\t\t\t\tif (t.plugOptions.rotateMode == RotateMode.WorldAxisAdd)\n\
\t\t\t\t{{\n\
\t\t\t\t\tt.startValue = (rot * Quaternion.Inverse(rot) * Quaternion.Euler(prevEndVal) * rot).eulerAngles;\n\
\t\t\t\t}}\n\
\t\t\t\telse\n\
\t\t\t\t{{\n\
\t\t\t\t\tt.startValue = (rot * Quaternion.Euler(prevEndVal)).eulerAngles;\n\
\t\t\t\t}}\n\
\t\t\t\tt.endValue = -prevEndVal;\n\
\t\t\t}}\n\
\t\t\tt.setter(Quaternion.Euler(t.startValue));\n\
\t\t}}\n"
        ),
        "123: QuaternionPlugin.SetFrom",
    )?;
    let s = replace_method_anchored(
        &s,
        "A1:123:1:2:147:41d688e6149d0a35:41d688e6149d0a353077c4c0:6afe4da77760b2ad3b5cabc9",
        &format!(
            "\t\tpublic override void SetFrom({TC} t, Vector3 fromValue, bool setImmediately, bool isRelative)\n\
\t\t{{\n\
\t\t\t{TAG}\n\
\t\t\tif (isRelative)\n\
\t\t\t{{\n\
\t\t\t\tVector3 currVal = t.getter().eulerAngles;\n\
\t\t\t\tfromValue += currVal;\n\
\t\t\t\tt.endValue = currVal + t.endValue;\n\
\t\t\t}}\n\
\t\t\tt.startValue = GetEulerValForCalculations(t, fromValue, t.endValue);\n\
\t\t\tif (setImmediately)\n\
\t\t\t{{\n\
\t\t\t\tt.setter(Quaternion.Euler(fromValue));\n\
\t\t\t}}\n\
\t\t}}\n"
        ),
        "123: QuaternionPlugin.SetFrom(fromValue)",
    )?;
    let s = replace_method_anchored(
        &s,
        "A1:181:1:2:116:0a2b9c5ac372bfeb:0a2b9c5ac372bfeb5a1cdd87:3ac60cb38505225553365bd2",
        &format!(
            "\t\tpublic override Vector3 ConvertToStartValue({TC} t, Quaternion value)\n\
\t\t{{\n\
\t\t\t{TAG}\n\
\t\t\treturn value.eulerAngles;\n\
\t\t}}\n"
        ),
        "123: QuaternionPlugin.ConvertToStartValue",
    )?;
    let s = replace_method_anchored(
        &s,
        "A1:298:1:2:80:d8a0f2cb78de7a33:d8a0f2cb78de7a33873d324b:14a8eb471964c6ca1d14ae75",
        &format!(
            "\t\tpublic override void EvaluateAndApply(QuaternionOptions options, Tween t, bool isRelative, DOGetter<Quaternion> getter, DOSetter<Quaternion> setter, float elapsed, Vector3 startValue, Vector3 changeValue, float duration, bool usingInversePosition, int newCompletedSteps, UpdateNotice updateNotice)\n\
\t\t{{\n\
\t\t\t{TAG}\n\
\t\t\tif (options.dynamicLookAt)\n\
\t\t\t{{\n\
\t\t\t\t{TC} lookAt = ({TC})t;\n\
\t\t\t\tlookAt.endValue = options.dynamicLookAtWorldPosition;\n\
\t\t\t\tSpecialPluginsUtils.SetLookAt(lookAt);\n\
\t\t\t\tSetChangeValue(lookAt);\n\
\t\t\t\tchangeValue = lookAt.changeValue;\n\
\t\t\t}}\n\
\t\t\tVector3 endValue = startValue;\n\
\t\t\tif (t.loopType == LoopType.Incremental)\n\
\t\t\t{{\n\
\t\t\t\tendValue += changeValue * (float)(t.isComplete ? (t.completedLoops - 1) : t.completedLoops);\n\
\t\t\t}}\n\
\t\t\tif (t.isSequenced && t.sequenceParent.loopType == LoopType.Incremental)\n\
\t\t\t{{\n\
\t\t\t\tendValue += changeValue * (float)((t.loopType == LoopType.Incremental) ? t.loops : 1) * (float)(t.sequenceParent.isComplete ? (t.sequenceParent.completedLoops - 1) : t.sequenceParent.completedLoops);\n\
\t\t\t}}\n\
\t\t\tfloat easeVal = EaseManager.Evaluate(t.easeType, t.customEase, elapsed, duration, t.easeOvershootOrAmplitude, t.easePeriod);\n\
\t\t\tswitch (options.rotateMode)\n\
\t\t\t{{\n\
\t\t\tcase RotateMode.WorldAxisAdd:\n\
\t\t\tcase RotateMode.LocalAxisAdd:\n\
\t\t\t{{\n\
\t\t\t\tQuaternion startRot = Quaternion.Euler(startValue);\n\
\t\t\t\tVector3 addVal = changeValue * easeVal;\n\
\t\t\t\tif (options.rotateMode == RotateMode.WorldAxisAdd)\n\
\t\t\t\t{{\n\
\t\t\t\t\tsetter(startRot * Quaternion.Inverse(startRot) * Quaternion.Euler(addVal) * startRot);\n\
\t\t\t\t}}\n\
\t\t\t\telse\n\
\t\t\t\t{{\n\
\t\t\t\t\tsetter(startRot * Quaternion.Euler(addVal));\n\
\t\t\t\t}}\n\
\t\t\t\tbreak;\n\
\t\t\t}}\n\
\t\t\tdefault:\n\
\t\t\t\tsetter(Quaternion.Euler(endValue.x + changeValue.x * easeVal, endValue.y + changeValue.y * easeVal, endValue.z + changeValue.z * easeVal));\n\
\t\t\t\tbreak;\n\
\t\t\t}}\n\
\t\t}}\n"
        ),
        "123: QuaternionPlugin.EvaluateAndApply",
    )?;
    tree.set(p, s);
    done.push("QuaternionPlugin.SetFrom x2".to_string());
    done.push("QuaternionPlugin.ConvertToStartValue".to_string());
    done.push("QuaternionPlugin.EvaluateAndApply".to_string());

    // PureQuaternionPlugin
    let p = "DOTween/DG/Tweening/CustomPlugins/PureQuaternionPlugin.cs";
    let s = tree
        .get(p)
        .with_context(|| format!("123: missing {p}"))?
        .to_string();
    let s = replace_method_anchored(
        &s,
        "A1:146:1:2:106:2a835b88efe71a51:2a835b88efe71a51fa44de33:22c91f7a3a2b6114beb962da",
        &format!(
            "\t\tpublic override float GetSpeedBasedDuration(NoOptions options, float unitsXSecond, Quaternion changeValue)\n\
\t\t{{\n\
\t\t\t{TAG}\n\
\t\t\treturn changeValue.eulerAngles.magnitude / unitsXSecond;\n\
\t\t}}\n"
        ),
        "123: PureQuaternionPlugin.GetSpeedBasedDuration",
    )?;
    done.push("PureQuaternionPlugin.GetSpeedBasedDuration".to_string());
    let s = replace_method_anchored(
        &s,
        "A1:159:1:2:118:c514be8e8ecbfae6:c514be8e8ecbfae6b180e1bc:bbafca8b203939767c4096e6",
        &format!(
            "\t\tpublic override void EvaluateAndApply(NoOptions options, Tween t, bool isRelative, DOGetter<Quaternion> getter, DOSetter<Quaternion> setter, float elapsed, Quaternion startValue, Quaternion changeValue, float duration, bool usingInversePosition, int newCompletedSteps, UpdateNotice updateNotice)\n\
\t\t{{\n\
\t\t\t{TAG}: Slerp(startValue, changeValue) (was read through pairs of longs the JIT need not keep adjacent)\n\
\t\t\tfloat easeVal = EaseManager.Evaluate(t.easeType, t.customEase, elapsed, duration, t.easeOvershootOrAmplitude, t.easePeriod);\n\
\t\t\tsetter(Quaternion.Slerp(startValue, changeValue, easeVal));\n\
\t\t}}\n"
        ),
        "123: PureQuaternionPlugin.EvaluateAndApply",
    )?;
    tree.set(p, s);
    done.push("PureQuaternionPlugin.EvaluateAndApply".to_string());

    // SpecialPluginsUtils
    let p = format!("{PL}/Core/SpecialPluginsUtils.cs");
    let s = tree
        .get(&p)
        .with_context(|| format!("123: missing {p}"))?
        .to_string();
    let set_look_at_body = [
        format!("\t\tinternal static bool SetLookAt({TC} t)"),
        "\t\t{".to_string(),
        format!("\t\t\t{TAG}: re-lifted from the machine code (0x4B55B78)"),
        "\t\t\tTransform trans = t.target as Transform;".to_string(),
        "\t\t\tVector3 towards = t.endValue;".to_string(),
        "\t\t\ttowards -= trans.position;".to_string(),
        "\t\t\tswitch (t.plugOptions.axisConstraint)".to_string(),
        "\t\t\t{".to_string(),
        "\t\t\tcase AxisConstraint.X:".to_string(),
        "\t\t\t\ttowards.x = 0f;".to_string(),
        "\t\t\t\tbreak;".to_string(),
        "\t\t\tcase AxisConstraint.Y:".to_string(),
        "\t\t\t\ttowards.y = 0f;".to_string(),
        "\t\t\t\tbreak;".to_string(),
        "\t\t\tcase AxisConstraint.Z:".to_string(),
        "\t\t\t\ttowards.z = 0f;".to_string(),
        "\t\t\t\tbreak;".to_string(),
        "\t\t\t}".to_string(),
        "\t\t\tt.endValue = Quaternion.LookRotation(towards, t.plugOptions.up).eulerAngles;".to_string(),
        "\t\t\treturn true;".to_string(),
        "\t\t}".to_string(),
        String::new(),
    ]
    .join("\n");
    let s = replace_method_anchored(
        &s,
        "A1:11:1:2:92:46b1d2ac0c1e606e:46b1d2ac0c1e606eab90fc33:5847444921cb6cec3a753655",
        &set_look_at_body,
        "123: SpecialPluginsUtils.SetLookAt",
    )?;
    tree.set(p, s);
    done.push("SpecialPluginsUtils.SetLookAt".to_string());

    // Tween.Reset
    let p = "DOTween/DG/Tweening/Tween.cs";
    let s = tree
        .get(p)
        .with_context(|| format!("123: missing {p}"))?
        .to_string();
    let s = replace_once(
        &s,
        "A1:165:2:0:85:b43fc2ffb6de1226:386993ae0e025c85830528c1:db06b7e2f66a93cbe591e2ff",
        "\t\t\tcreationLocked = false;\n\t\t\tstartupDone = false;\n\t\t\tplayedOnce = false;\n",
        "123: Tween.Reset merged store not found",
    )?;
    let re_tween_note = Regex::new(
        r#"\n\t+__Rewind\.Note\("3 part\(s\) of this method were not recovered: store: offset 0xFF is inside field specialStartupMode[^\n]*"#,
    )?;
    let s = re_tween_note.replace_all(&s, NoExpand("")).into_owned();
    tree.set(p, s);
    done.push("Tween.Reset".to_string());

    // Color2Plugin
    let p = format!("{PL}/Color2Plugin.cs");
    let s = tree
        .get(&p)
        .with_context(|| format!("123: missing {p}"))?
        .to_string();
    let s = replace_method_anchored(
        &s,
        "A1:198:1:2:110:48481280f66193b4:48481280f66193b43da68338:3967f0d860fa20e6d85a5e84",
        &format!(
            "\t\tpublic override void EvaluateAndApply(ColorOptions options, Tween t, bool isRelative, DOGetter<Color2> getter, DOSetter<Color2> setter, float elapsed, Color2 startValue, Color2 changeValue, float duration, bool usingInversePosition, int newCompletedSteps, UpdateNotice updateNotice)\n\
\t\t{{\n\
\t\t\t{TAG}: re-lifted from the machine code (0x4B50F60)\n\
{INCR}\t\t\tif (!options.alphaOnly)\n\
\t\t\t{{\n\
\t\t\t\tstartValue.ca.r += changeValue.ca.r * easeVal;\n\
\t\t\t\tstartValue.ca.g += changeValue.ca.g * easeVal;\n\
\t\t\t\tstartValue.ca.b += changeValue.ca.b * easeVal;\n\
\t\t\t\tstartValue.ca.a += changeValue.ca.a * easeVal;\n\
\t\t\t\tstartValue.cb.r += changeValue.cb.r * easeVal;\n\
\t\t\t\tstartValue.cb.g += changeValue.cb.g * easeVal;\n\
\t\t\t\tstartValue.cb.b += changeValue.cb.b * easeVal;\n\
\t\t\t\tstartValue.cb.a += changeValue.cb.a * easeVal;\n\
\t\t\t\tsetter(startValue);\n\
\t\t\t}}\n\
\t\t\telse\n\
\t\t\t{{\n\
\t\t\t\tColor2 res = getter();\n\
\t\t\t\tres.ca.a = startValue.ca.a + changeValue.ca.a * easeVal;\n\
\t\t\t\tres.cb.a = startValue.cb.a + changeValue.cb.a * easeVal;\n\
\t\t\t\tsetter(res);\n\
\t\t\t}}\n\
\t\t}}\n"
        ),
        "123: Color2Plugin.EvaluateAndApply",
    )?;
    tree.set(p, s);
    done.push("Color2Plugin.EvaluateAndApply".to_string());

    // PathPlugin
    let p = format!("{PL}/PathPlugin.cs");
    let s = tree
        .get(&p)
        .with_context(|| format!("123: missing {p}"))?
        .to_string();
    let s = replace_once(
        &s,
        "A1:260:1:4:104:c0587634017fbf46:c0587634017fbf4690d592e7:4ae2d10e0c10168698c8b2bb",
        &format!(
            "SetOrientation(options2, t, path2, num2, vector, updateNotice); {TAG}: on this"
        ),
        "123: PathPlugin.EvaluateAndApply SetOrientation receiver not found",
    )?;
    let re_path_note = Regex::new(
        r#"\n\t+__Rewind\.Note\("1 part\(s\) of this method were not recovered: Frame value used as data \(%1109 Proj\)"\);"#,
    )?;
    let s = re_path_note.replace_all(&s, NoExpand("")).into_owned();
    let s = replace_method_anchored(
        &s,
        "A1:344:1:2:131:2a00b481ed7b887d:2a00b481ed7b887da66690b5:3f561d39bea4dffb8d7dfbe1",
        &format!(
            "\t\tpublic void SetOrientation(PathOptions options, Tween t, Path path, float pathPerc, Vector3 tPos, UpdateNotice updateNotice)\n\
\t\t{{\n\
\t\t\t{TAG}: re-lifted from the machine code (0x4B539AC)\n\
\t\t\tTransform trans = ((t.target is GameObject) ? ((GameObject)t.target).transform : ((Component)t.target).transform);\n\
\t\t\tQuaternion newRot = Quaternion.identity;\n\
\t\t\tVector3 transPosition = trans.position;\n\
\t\t\tif (updateNotice == UpdateNotice.RewindStep)\n\
\t\t\t{{\n\
\t\t\t\ttrans.rotation = options.startupRot;\n\
\t\t\t}}\n\
\t\t\tswitch (options.orientType)\n\
\t\t\t{{\n\
\t\t\tcase OrientType.LookAtPosition:\n\
\t\t\t\tpath.lookAtPosition = options.lookAtPosition;\n\
\t\t\t\tnewRot = Quaternion.LookRotation(options.lookAtPosition - transPosition, options.stableZRotation ? Vector3.up : trans.up);\n\
\t\t\t\tbreak;\n\
\t\t\tcase OrientType.LookAtTransform:\n\
\t\t\t\tif (options.lookAtTransform != null)\n\
\t\t\t\t{{\n\
\t\t\t\t\tpath.lookAtPosition = options.lookAtTransform.position;\n\
\t\t\t\t\tnewRot = Quaternion.LookRotation(options.lookAtTransform.position - transPosition, options.stableZRotation ? Vector3.up : trans.up);\n\
\t\t\t\t}}\n\
\t\t\t\tbreak;\n\
\t\t\tcase OrientType.ToPath:\n\
\t\t\t{{\n\
\t\t\t\tVector3 lookAtP;\n\
\t\t\t\tif (path.type == PathType.Linear && options.lookAhead <= 0.0001f)\n\
\t\t\t\t{{\n\
\t\t\t\t\tlookAtP = tPos + path.wps[path.linearWPIndex] - path.wps[path.linearWPIndex - 1];\n\
\t\t\t\t}}\n\
\t\t\t\telse\n\
\t\t\t\t{{\n\
\t\t\t\t\tfloat lookAheadPerc = pathPerc + options.lookAhead;\n\
\t\t\t\t\tif (lookAheadPerc > 1f)\n\
\t\t\t\t\t{{\n\
\t\t\t\t\t\tlookAheadPerc = (options.isClosedPath ? (lookAheadPerc - 1f) : ((path.type == PathType.Linear) ? 1f : 1.00001f));\n\
\t\t\t\t\t}}\n\
\t\t\t\t\tlookAtP = path.GetPoint(lookAheadPerc);\n\
\t\t\t\t}}\n\
\t\t\t\tif (path.type == PathType.Linear)\n\
\t\t\t\t{{\n\
\t\t\t\t\tVector3 lastWp = path.wps[path.wps.Length - 1];\n\
\t\t\t\t\tif (lookAtP == lastWp)\n\
\t\t\t\t\t{{\n\
\t\t\t\t\t\tlookAtP = ((tPos == lastWp) ? (lastWp + (lastWp - path.wps[path.wps.Length - 2])) : lastWp);\n\
\t\t\t\t\t}}\n\
\t\t\t\t}}\n\
\t\t\t\tVector3 transUp = trans.up;\n\
\t\t\t\tbool hasParent = options.parent != null;\n\
\t\t\t\tbool useLocal = hasParent & options.useLocalPosition;\n\
\t\t\t\tif (useLocal)\n\
\t\t\t\t{{\n\
\t\t\t\t\tlookAtP = options.parent.TransformPoint(lookAtP);\n\
\t\t\t\t}}\n\
\t\t\t\tif (options.lockRotationAxis != AxisConstraint.None)\n\
\t\t\t\t{{\n\
\t\t\t\t\tif ((options.lockRotationAxis & AxisConstraint.X) == AxisConstraint.X)\n\
\t\t\t\t\t{{\n\
\t\t\t\t\t\tVector3 v0 = trans.InverseTransformPoint(lookAtP);\n\
\t\t\t\t\t\tv0.y = 0f;\n\
\t\t\t\t\t\tlookAtP = trans.TransformPoint(v0);\n\
\t\t\t\t\t\ttransUp = (useLocal ? options.parent.up : Vector3.up);\n\
\t\t\t\t\t}}\n\
\t\t\t\t\tif ((options.lockRotationAxis & AxisConstraint.Y) == AxisConstraint.Y)\n\
\t\t\t\t\t{{\n\
\t\t\t\t\t\tVector3 v1 = trans.InverseTransformPoint(lookAtP);\n\
\t\t\t\t\t\tif (v1.z < 0f)\n\
\t\t\t\t\t\t{{\n\
\t\t\t\t\t\t\tv1.z = -v1.z;\n\
\t\t\t\t\t\t}}\n\
\t\t\t\t\t\tv1.x = 0f;\n\
\t\t\t\t\t\tlookAtP = trans.TransformPoint(v1);\n\
\t\t\t\t\t}}\n\
\t\t\t\t\tif ((options.lockRotationAxis & AxisConstraint.Z) == AxisConstraint.Z)\n\
\t\t\t\t\t{{\n\
\t\t\t\t\t\ttransUp = (useLocal ? options.parent : trans).TransformDirection(Vector3.up);\n\
\t\t\t\t\t\ttransUp.z = options.startupZRot;\n\
\t\t\t\t\t}}\n\
\t\t\t\t}}\n\
\t\t\t\tif (options.mode == PathMode.Full3D)\n\
\t\t\t\t{{\n\
\t\t\t\t\tVector3 diff = lookAtP - transPosition;\n\
\t\t\t\t\tif (diff == Vector3.zero)\n\
\t\t\t\t\t{{\n\
\t\t\t\t\t\tdiff = trans.forward;\n\
\t\t\t\t\t}}\n\
\t\t\t\t\tif (hasParent)\n\
\t\t\t\t\t{{\n\
\t\t\t\t\t\tdiff = DivideVectorByVector(diff, options.parent.localScale);\n\
\t\t\t\t\t}}\n\
\t\t\t\t\tnewRot = Quaternion.LookRotation(diff, transUp);\n\
\t\t\t\t}}\n\
\t\t\t\telse\n\
\t\t\t\t{{\n\
\t\t\t\t\tif (hasParent)\n\
\t\t\t\t\t{{\n\
\t\t\t\t\t\tlookAtP = transPosition + DivideVectorByVector(lookAtP - transPosition, options.parent.localScale);\n\
\t\t\t\t\t}}\n\
\t\t\t\t\tfloat rotY = 0f;\n\
\t\t\t\t\tfloat rotZ = DOTweenUtils.Angle2D(transPosition, lookAtP);\n\
\t\t\t\t\tif (rotZ < 0f)\n\
\t\t\t\t\t{{\n\
\t\t\t\t\t\trotZ += 360f;\n\
\t\t\t\t\t}}\n\
\t\t\t\t\tif (options.mode == PathMode.Sidescroller2D)\n\
\t\t\t\t\t{{\n\
\t\t\t\t\t\trotY = ((lookAtP.x < transPosition.x) ? 180f : 0f);\n\
\t\t\t\t\t\tif (rotZ > 90f && rotZ < 270f)\n\
\t\t\t\t\t\t{{\n\
\t\t\t\t\t\t\trotZ = 180f - rotZ;\n\
\t\t\t\t\t\t}}\n\
\t\t\t\t\t}}\n\
\t\t\t\t\tnewRot = Quaternion.Euler(0f, rotY, rotZ);\n\
\t\t\t\t}}\n\
\t\t\t\tbreak;\n\
\t\t\t}}\n\
\t\t\t}}\n\
\t\t\tif (options.hasCustomForwardDirection)\n\
\t\t\t{{\n\
\t\t\t\tnewRot *= options.forward;\n\
\t\t\t}}\n\
\t\t\tDOTweenExternalCommand.Dispatch_SetOrientationOnPath(options, t, newRot, trans);\n\
\t\t}}\n"
        ),
        "123: PathPlugin.SetOrientation",
    )?;
    tree.set(p, s);
    done.push("PathPlugin.EvaluateAndApply (SetOrientation receiver)".to_string());
    done.push("PathPlugin.SetOrientation".to_string());

    Ok((
        0,
        format!(
            "123: DOTween plugins: {} re-lifted: {}",
            done.len(),
            done.join(", ")
        ),
    ))
}
