use crate::lib_helpers::{replace_method, replace_once, resolve_or_literal};
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{Context, Result};
use regex::Regex;

const TAG: &str = "// REPAIRED (port/REPAIRS.md #121)";

const ANCHOR_COLOR: &str =
    "A1:26:1:0:26:9ea6bf8e7267440c:9ea6bf8e7267440ca660afcb:9ea6bf8e7267440ca660afcb";
const ANCHOR_COLOR32: &str =
    "A1:28:1:0:28:53d44fd6da3a3909:53d44fd6da3a3909d734be63:53d44fd6da3a3909d734be63";
const ANCHOR_USING_UNITY: &str =
    "A1:6:1:0:18:7d92dad20ad9de56:7d92dad20ad9de5603ac0f39:7d92dad20ad9de5603ac0f39";
const ANCHOR_TWEENER_CTOR: &str =
    "A1:22:2:0:36:d5cfa0d30d7f0dd3:bc1d31fab3d131e39f0be448:0bfe71c90a3cc82d009633b4";

const SEQ: &str = "\
\t\t\tif (isSequenced)\n\
\t\t\t{\n\
\t\t\t\tDebugger.LogError(\"You cannot change the values of a tween contained inside a Sequence\", this);\n\
\t\t\t\treturn this;\n\
\t\t\t}\n";

fn change_object(name: &str, valname: &str, call: &str, extra_args: &str) -> String {
    let snap = if extra_args.contains("snap") {
        ", bool snapStartValue = false"
    } else {
        ""
    };
    format!(
        "\t\tpublic override Tweener {name}(object {valname}, float newDuration = -1f{snap})\n\
\t\t{{\n\
\t\t\t{TAG}\n\
\t\t\tif (isSequenced)\n\
\t\t\t{{\n\
\t\t\t\tDebugger.LogError(\"You cannot change the values of a tween contained inside a Sequence\", this);\n\
\t\t\t\treturn this;\n\
\t\t\t}}\n\
\t\t\tType type = {valname}.GetType();\n\
\t\t\tbool isColor32ToColor;\n\
\t\t\tif (!ValidateChangeValueType(type, out isColor32ToColor))\n\
\t\t\t{{\n\
\t\t\t\tDebugger.LogError(\"{name}: incorrect {valname} type (is \" + type + \", should be \" + typeofT2 + \")\", this);\n\
\t\t\t\treturn this;\n\
\t\t\t}}\n\
\t\t\tif (isColor32ToColor)\n\
\t\t\t{{\n\
\t\t\t\treturn Tweener.{call}(this, (T2)(object)(Color)(Color32){valname}, newDuration{extra_args});\n\
\t\t\t}}\n\
\t\t\treturn Tweener.{call}(this, (T2){valname}, newDuration{extra_args});\n\
\t\t}}\n"
    )
}

fn relift_method(s: String, sig: &str, body: &str, tag: &str, done: &mut Vec<String>) -> Result<String> {
    done.push(tag.to_string());
    replace_method(&s, sig, body)
}

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    if !tree.has_assembly("DOTween") {
        return Ok((0, "121: no DOTween in the tree".to_string()));
    }

    let mut done = Vec::new();

    // --- TweenerCore_3.cs ---------------------------------------------------
    let p_core = "DOTween/DG/Tweening/Core/TweenerCore_3.cs";
    let s = tree
        .get(p_core)
        .with_context(|| format!("121: missing {p_core}"))?
        .to_string();
    let s = replace_once(
        &s,
        ANCHOR_COLOR,
        "\t\tprivate Type _colorType = typeof(Color);",
        "121: _colorType",
    )?;
    let mut s = replace_once(
        &s,
        ANCHOR_COLOR32,
        "\t\tprivate Type _color32Type = typeof(Color32);",
        "121: _color32Type",
    )?;
    let u_unity = resolve_or_literal(&s, ANCHOR_USING_UNITY)?;
    if !s.contains(&u_unity) {
        s = s.replacen("using System;\n", "using System;\nusing UnityEngine;\n", 1);
    }

    let s = relift_method(
        s,
        r"internal TweenerCore\(\)",
        "\
\t\tinternal TweenerCore()\n\
\t\t{\n\
\t\t\t// REPAIRED (port/REPAIRS.md #121): _colorType / _color32Type are the field initializers\n\
\t\t\ttypeofT1 = typeof(T1);\n\
\t\t\ttypeofT2 = typeof(T2);\n\
\t\t\ttypeofTPlugOptions = typeof(TPlugOptions);\n\
\t\t\ttweenType = TweenType.Tweener;\n\
\t\t\tReset();\n\
\t\t}\n",
        "ctor",
        &mut done,
    )?;

    let m_csv_obj = change_object("ChangeStartValue", "newStartValue", "DoChangeStartValue", "");
    let s = relift_method(
        s,
        r"public override Tweener ChangeStartValue\(object newStartValue, float newDuration = -1f\)",
        &m_csv_obj,
        "ChangeStartValue(object)",
        &mut done,
    )?;

    let m_cev_obj = change_object(
        "ChangeEndValue",
        "newEndValue",
        "DoChangeEndValue",
        ", snapStartValue",
    );
    let s = relift_method(
        s,
        r"public override Tweener ChangeEndValue\(object newEndValue, float newDuration = -1f, bool snapStartValue = false\)",
        &m_cev_obj,
        "ChangeEndValue(object)",
        &mut done,
    )?;

    let s = relift_method(
        s,
        r"public override Tweener ChangeValues\(object newStartValue, object newEndValue, float newDuration = -1f\)",
        "\
\t\tpublic override Tweener ChangeValues(object newStartValue, object newEndValue, float newDuration = -1f)\n\
\t\t{\n\
\t\t\t// REPAIRED (port/REPAIRS.md #121)\n\
\t\t\tif (isSequenced)\n\
\t\t\t{\n\
\t\t\t\tDebugger.LogError(\"You cannot change the values of a tween contained inside a Sequence\", this);\n\
\t\t\t\treturn this;\n\
\t\t\t}\n\
\t\t\tType type = newStartValue.GetType();\n\
\t\t\tType type2 = newEndValue.GetType();\n\
\t\t\tbool isColor32ToColor;\n\
\t\t\tif (!ValidateChangeValueType(type, out isColor32ToColor))\n\
\t\t\t{\n\
\t\t\t\tDebugger.LogError(\"ChangeValues: incorrect value type (is \" + type + \", should be \" + typeofT2 + \")\", this);\n\
\t\t\t\treturn this;\n\
\t\t\t}\n\
\t\t\tif (!ValidateChangeValueType(type2, out isColor32ToColor))\n\
\t\t\t{\n\
\t\t\t\tDebugger.LogError(\"ChangeValues: incorrect value type (is \" + type2 + \", should be \" + typeofT2 + \")\", this);\n\
\t\t\t\treturn this;\n\
\t\t\t}\n\
\t\t\tif (isColor32ToColor)\n\
\t\t\t{\n\
\t\t\t\treturn Tweener.DoChangeValues(this, (T2)(object)(Color)(Color32)newStartValue, (T2)(object)(Color)(Color32)newEndValue, newDuration);\n\
\t\t\t}\n\
\t\t\treturn Tweener.DoChangeValues(this, (T2)newStartValue, (T2)newEndValue, newDuration);\n\
\t\t}\n",
        "ChangeValues(object)",
        &mut done,
    )?;

    let m_csv_t2 = format!(
        "\t\tpublic TweenerCore<T1, T2, TPlugOptions> ChangeStartValue(T2 newStartValue, float newDuration = -1f)\n\
\t\t{{\n\
\t\t\t{TAG}\n\
{SEQ}\t\t\treturn Tweener.DoChangeStartValue(this, newStartValue, newDuration);\n\
\t\t}}\n"
    );
    let s = relift_method(
        s,
        r"public TweenerCore<T1, T2, TPlugOptions> ChangeStartValue\(T2 newStartValue, float newDuration = -1f\)",
        &m_csv_t2,
        "ChangeStartValue(T2)",
        &mut done,
    )?;

    let s = relift_method(
        s,
        r"public TweenerCore<T1, T2, TPlugOptions> ChangeEndValue\(T2 newEndValue, bool snapStartValue\)",
        "\
\t\tpublic TweenerCore<T1, T2, TPlugOptions> ChangeEndValue(T2 newEndValue, bool snapStartValue)\n\
\t\t{\n\
\t\t\t// REPAIRED (port/REPAIRS.md #121)\n\
\t\t\treturn ChangeEndValue(newEndValue, -1f, snapStartValue);\n\
\t\t}\n",
        "ChangeEndValue(T2, bool)",
        &mut done,
    )?;

    let m_cev_t2 = format!(
        "\t\tpublic TweenerCore<T1, T2, TPlugOptions> ChangeEndValue(T2 newEndValue, float newDuration = -1f, bool snapStartValue = false)\n\
\t\t{{\n\
\t\t\t{TAG}\n\
{SEQ}\t\t\treturn Tweener.DoChangeEndValue(this, newEndValue, newDuration, snapStartValue);\n\
\t\t}}\n"
    );
    let s = relift_method(
        s,
        r"public TweenerCore<T1, T2, TPlugOptions> ChangeEndValue\(T2 newEndValue, float newDuration = -1f, bool snapStartValue = false\)",
        &m_cev_t2,
        "ChangeEndValue(T2)",
        &mut done,
    )?;

    let m_cv_t2 = format!(
        "\t\tpublic TweenerCore<T1, T2, TPlugOptions> ChangeValues(T2 newStartValue, T2 newEndValue, float newDuration = -1f)\n\
\t\t{{\n\
\t\t\t{TAG}\n\
{SEQ}\t\t\treturn Tweener.DoChangeValues(this, newStartValue, newEndValue, newDuration);\n\
\t\t}}\n"
    );
    let s = relift_method(
        s,
        r"public TweenerCore<T1, T2, TPlugOptions> ChangeValues\(T2 newStartValue, T2 newEndValue, float newDuration = -1f\)",
        &m_cv_t2,
        "ChangeValues(T2)",
        &mut done,
    )?;

    let s = relift_method(
        s,
        r"internal override Tweener SetFrom\(bool relative\)",
        "\
\t\tinternal override Tweener SetFrom(bool relative)\n\
\t\t{\n\
\t\t\t// REPAIRED (port/REPAIRS.md #121)\n\
\t\t\ttweenPlugin.SetFrom(this, relative);\n\
\t\t\thasManuallySetStartValue = true;\n\
\t\t\treturn this;\n\
\t\t}\n",
        "SetFrom(bool)",
        &mut done,
    )?;

    let s = relift_method(
        s,
        r"internal Tweener SetFrom\(T2 fromValue, bool setImmediately, bool relative\)",
        "\
\t\tinternal Tweener SetFrom(T2 fromValue, bool setImmediately, bool relative)\n\
\t\t{\n\
\t\t\t// REPAIRED (port/REPAIRS.md #121)\n\
\t\t\ttweenPlugin.SetFrom(this, fromValue, setImmediately, relative);\n\
\t\t\thasManuallySetStartValue = true;\n\
\t\t\treturn this;\n\
\t\t}\n",
        "SetFrom(T2)",
        &mut done,
    )?;

    let s = relift_method(
        s,
        r"internal sealed override void Reset\(\)",
        "\
\t\tinternal sealed override void Reset()\n\
\t\t{\n\
\t\t\t// REPAIRED (port/REPAIRS.md #121)\n\
\t\t\tbase.Reset();\n\
\t\t\tif (tweenPlugin != null)\n\
\t\t\t{\n\
\t\t\t\ttweenPlugin.Reset(this);\n\
\t\t\t}\n\
\t\t\tplugOptions.Reset();\n\
\t\t\tgetter = null;\n\
\t\t\tsetter = null;\n\
\t\t\thasManuallySetStartValue = false;\n\
\t\t\tisFromAllowed = true;\n\
\t\t}\n",
        "Reset",
        &mut done,
    )?;

    let s = relift_method(
        s,
        r"internal override bool Validate\(\)",
        "\
\t\tinternal override bool Validate()\n\
\t\t{\n\
\t\t\t// REPAIRED (port/REPAIRS.md #121)\n\
\t\t\ttry\n\
\t\t\t{\n\
\t\t\t\tgetter();\n\
\t\t\t}\n\
\t\t\tcatch (Exception)\n\
\t\t\t{\n\
\t\t\t\treturn false;\n\
\t\t\t}\n\
\t\t\treturn true;\n\
\t\t}\n",
        "Validate",
        &mut done,
    )?;

    let s = relift_method(
        s,
        r"private bool ValidateChangeValueType\(Type newType, out bool isColor32ToColor\)",
        "\
\t\tprivate bool ValidateChangeValueType(Type newType, out bool isColor32ToColor)\n\
\t\t{\n\
\t\t\t// REPAIRED (port/REPAIRS.md #121)\n\
\t\t\tif (newType == typeofT2)\n\
\t\t\t{\n\
\t\t\t\tisColor32ToColor = false;\n\
\t\t\t\treturn true;\n\
\t\t\t}\n\
\t\t\tif (typeofT2 == _colorType && newType == _color32Type)\n\
\t\t\t{\n\
\t\t\t\tisColor32ToColor = true;\n\
\t\t\t\treturn true;\n\
\t\t\t}\n\
\t\t\tisColor32ToColor = false;\n\
\t\t\treturn false;\n\
\t\t}\n",
        "ValidateChangeValueType",
        &mut done,
    )?;

    let s = relift_method(
        s,
        r"internal override bool ApplyTween\(float prevPosition, int prevCompletedLoops, int newCompletedSteps, bool useInversePosition, UpdateMode updateMode, UpdateNotice updateNotice\)",
        "\
\t\tinternal override bool ApplyTween(float prevPosition, int prevCompletedLoops, int newCompletedSteps, bool useInversePosition, UpdateMode updateMode, UpdateNotice updateNotice)\n\
\t\t{\n\
\t\t\t// REPAIRED (port/REPAIRS.md #121)\n\
\t\t\tif (isInverted)\n\
\t\t\t{\n\
\t\t\t\tuseInversePosition = !useInversePosition;\n\
\t\t\t}\n\
\t\t\tfloat elapsed = (useInversePosition ? (duration - position) : position);\n\
\t\t\tif (DOTween.useSafeMode)\n\
\t\t\t{\n\
\t\t\t\ttry\n\
\t\t\t\t{\n\
\t\t\t\t\ttweenPlugin.EvaluateAndApply(plugOptions, this, isRelative, getter, setter, elapsed, startValue, changeValue, duration, useInversePosition, newCompletedSteps, updateNotice);\n\
\t\t\t\t}\n\
\t\t\t\tcatch (Exception ex)\n\
\t\t\t\t{\n\
\t\t\t\t\tif (Debugger.ShouldLogSafeModeCapturedError())\n\
\t\t\t\t\t{\n\
\t\t\t\t\t\tDebugger.LogSafeModeCapturedError(string.Format(\"Target or field is missing/null ({0}) \\u25ba {1}\\n\\n{2}\\n\\n\", ex.TargetSite, ex.Message, ex.StackTrace), this);\n\
\t\t\t\t\t}\n\
\t\t\t\t\tDOTween.safeModeReport.Add(SafeModeReport.SafeModeReportType.TargetOrFieldMissing);\n\
\t\t\t\t\treturn true;\n\
\t\t\t\t}\n\
\t\t\t}\n\
\t\t\telse\n\
\t\t\t{\n\
\t\t\t\ttweenPlugin.EvaluateAndApply(plugOptions, this, isRelative, getter, setter, elapsed, startValue, changeValue, duration, useInversePosition, newCompletedSteps, updateNotice);\n\
\t\t\t}\n\
\t\t\treturn false;\n\
\t\t}\n",
        "ApplyTween",
        &mut done,
    )?;
    tree.set(p_core, s);

    // --- Tweener.cs ---------------------------------------------------------
    let p_tweener = "DOTween/DG/Tweening/Tweener.cs";
    let s = tree
        .get(p_tweener)
        .with_context(|| format!("121: missing {p_tweener}"))?
        .to_string();
    let s = replace_once(&s, ANCHOR_TWEENER_CTOR, "", "121: Tweener ctor artifact")?;
    done.push("Tweener ctor".to_string());

    let s = relift_method(
        s,
        r"internal static bool Setup<T1, T2, TPlugOptions>\(",
        "\
\t\tinternal static bool Setup<T1, T2, TPlugOptions>(TweenerCore<T1, T2, TPlugOptions> t, DOGetter<T1> getter, DOSetter<T1> setter, T2 endValue, float duration, ABSTweenPlugin<T1, T2, TPlugOptions> plugin = null) where TPlugOptions : struct, IPlugOptions\n\
\t\t{\n\
\t\t\t// REPAIRED (port/REPAIRS.md #121)\n\
\t\t\tif (plugin != null)\n\
\t\t\t{\n\
\t\t\t\tt.tweenPlugin = plugin;\n\
\t\t\t}\n\
\t\t\telse\n\
\t\t\t{\n\
\t\t\t\tif (t.tweenPlugin == null)\n\
\t\t\t\t{\n\
\t\t\t\t\tt.tweenPlugin = PluginsManager.GetDefaultPlugin<T1, T2, TPlugOptions>();\n\
\t\t\t\t}\n\
\t\t\t\tif (t.tweenPlugin == null)\n\
\t\t\t\t{\n\
\t\t\t\t\tDebugger.LogError(\"No suitable plugin found for this type\");\n\
\t\t\t\t\treturn false;\n\
\t\t\t\t}\n\
\t\t\t}\n\
\t\t\tt.getter = getter;\n\
\t\t\tt.setter = setter;\n\
\t\t\tt.endValue = endValue;\n\
\t\t\tt.duration = duration;\n\
\t\t\tt.autoKill = DOTween.defaultAutoKill;\n\
\t\t\tt.isRecyclable = DOTween.defaultRecyclable;\n\
\t\t\tt.easeType = DOTween.defaultEaseType;\n\
\t\t\tt.easeOvershootOrAmplitude = DOTween.defaultEaseOvershootOrAmplitude;\n\
\t\t\tt.easePeriod = DOTween.defaultEasePeriod;\n\
\t\t\tt.loopType = DOTween.defaultLoopType;\n\
\t\t\tt.isPlaying = DOTween.defaultAutoPlay == AutoPlay.All || DOTween.defaultAutoPlay == AutoPlay.AutoPlayTweeners;\n\
\t\t\treturn true;\n\
\t\t}\n",
        "Setup",
        &mut done,
    )?;

    let s = relift_method(
        s,
        r"internal static bool DoStartup<T1, T2, TPlugOptions>\(",
        "\
\t\tinternal static bool DoStartup<T1, T2, TPlugOptions>(TweenerCore<T1, T2, TPlugOptions> t) where TPlugOptions : struct, IPlugOptions\n\
\t\t{\n\
\t\t\t// REPAIRED (port/REPAIRS.md #121)\n\
\t\t\tt.startupDone = true;\n\
\t\t\tif (t.specialStartupMode != SpecialStartupMode.None && !DOStartupSpecials(t))\n\
\t\t\t{\n\
\t\t\t\treturn false;\n\
\t\t\t}\n\
\t\t\tif (!t.hasManuallySetStartValue)\n\
\t\t\t{\n\
\t\t\t\tif (DOTween.useSafeMode)\n\
\t\t\t\t{\n\
\t\t\t\t\ttry\n\
\t\t\t\t\t{\n\
\t\t\t\t\t\tif (t.isFrom)\n\
\t\t\t\t\t\t{\n\
\t\t\t\t\t\t\tt.SetFrom(t.isRelative && !t.isBlendable);\n\
\t\t\t\t\t\t\tt.isRelative = false;\n\
\t\t\t\t\t\t}\n\
\t\t\t\t\t\telse\n\
\t\t\t\t\t\t{\n\
\t\t\t\t\t\t\tt.startValue = t.tweenPlugin.ConvertToStartValue(t, t.getter());\n\
\t\t\t\t\t\t}\n\
\t\t\t\t\t}\n\
\t\t\t\t\tcatch (Exception ex)\n\
\t\t\t\t\t{\n\
\t\t\t\t\t\tif (Debugger.ShouldLogSafeModeCapturedError())\n\
\t\t\t\t\t\t{\n\
\t\t\t\t\t\t\tDebugger.LogSafeModeCapturedError(string.Format(\"Tween startup failed (NULL target/property - {0}): the tween will now be killed \\u25ba {1}\", ex.TargetSite, ex.Message), t);\n\
\t\t\t\t\t\t}\n\
\t\t\t\t\t\tDOTween.safeModeReport.Add(SafeModeReport.SafeModeReportType.StartupFailure);\n\
\t\t\t\t\t\treturn false;\n\
\t\t\t\t\t}\n\
\t\t\t\t}\n\
\t\t\t\telse if (t.isFrom)\n\
\t\t\t\t{\n\
\t\t\t\t\tt.SetFrom(t.isRelative && !t.isBlendable);\n\
\t\t\t\t\tt.isRelative = false;\n\
\t\t\t\t}\n\
\t\t\t\telse\n\
\t\t\t\t{\n\
\t\t\t\t\tt.startValue = t.tweenPlugin.ConvertToStartValue(t, t.getter());\n\
\t\t\t\t}\n\
\t\t\t}\n\
\t\t\tif (t.isRelative)\n\
\t\t\t{\n\
\t\t\t\tt.tweenPlugin.SetRelativeEndValue(t);\n\
\t\t\t}\n\
\t\t\tt.tweenPlugin.SetChangeValue(t);\n\
\t\t\tDOStartupDurationBased(t);\n\
\t\t\tif (t.duration <= 0f)\n\
\t\t\t{\n\
\t\t\t\tt.easeType = Ease.INTERNAL_Zero;\n\
\t\t\t}\n\
\t\t\treturn true;\n\
\t\t}\n",
        "DoStartup",
        &mut done,
    )?;

    let s = relift_method(
        s,
        r"internal static TweenerCore<T1, T2, TPlugOptions> DoChangeStartValue<T1, T2, TPlugOptions>\(",
        "\
\t\tinternal static TweenerCore<T1, T2, TPlugOptions> DoChangeStartValue<T1, T2, TPlugOptions>(TweenerCore<T1, T2, TPlugOptions> t, T2 newStartValue, float newDuration) where TPlugOptions : struct, IPlugOptions\n\
\t\t{\n\
\t\t\t// REPAIRED (port/REPAIRS.md #121)\n\
\t\t\tt.hasManuallySetStartValue = true;\n\
\t\t\tt.startValue = newStartValue;\n\
\t\t\tif (t.startupDone)\n\
\t\t\t{\n\
\t\t\t\tif (t.specialStartupMode != SpecialStartupMode.None && !DOStartupSpecials(t))\n\
\t\t\t\t{\n\
\t\t\t\t\treturn null;\n\
\t\t\t\t}\n\
\t\t\t\tt.tweenPlugin.SetChangeValue(t);\n\
\t\t\t}\n\
\t\t\tif (newDuration > 0f)\n\
\t\t\t{\n\
\t\t\t\tt.duration = newDuration;\n\
\t\t\t\tif (t.startupDone)\n\
\t\t\t\t{\n\
\t\t\t\t\tDOStartupDurationBased(t);\n\
\t\t\t\t}\n\
\t\t\t}\n\
\t\t\tTween.DoGoto(t, 0f, 0, UpdateMode.IgnoreOnUpdate);\n\
\t\t\treturn t;\n\
\t\t}\n",
        "DoChangeStartValue",
        &mut done,
    )?;

    let s = relift_method(
        s,
        r"internal static TweenerCore<T1, T2, TPlugOptions> DoChangeEndValue<T1, T2, TPlugOptions>\(",
        "\
\t\tinternal static TweenerCore<T1, T2, TPlugOptions> DoChangeEndValue<T1, T2, TPlugOptions>(TweenerCore<T1, T2, TPlugOptions> t, T2 newEndValue, float newDuration, bool snapStartValue) where TPlugOptions : struct, IPlugOptions\n\
\t\t{\n\
\t\t\t// REPAIRED (port/REPAIRS.md #121)\n\
\t\t\tt.endValue = newEndValue;\n\
\t\t\tt.isRelative = false;\n\
\t\t\tif (t.startupDone)\n\
\t\t\t{\n\
\t\t\t\tif (t.specialStartupMode != SpecialStartupMode.None && !DOStartupSpecials(t))\n\
\t\t\t\t{\n\
\t\t\t\t\treturn null;\n\
\t\t\t\t}\n\
\t\t\t\tif (snapStartValue)\n\
\t\t\t\t{\n\
\t\t\t\t\tif (DOTween.useSafeMode)\n\
\t\t\t\t\t{\n\
\t\t\t\t\t\ttry\n\
\t\t\t\t\t\t{\n\
\t\t\t\t\t\t\tt.startValue = t.tweenPlugin.ConvertToStartValue(t, t.getter());\n\
\t\t\t\t\t\t}\n\
\t\t\t\t\t\tcatch (Exception ex)\n\
\t\t\t\t\t\t{\n\
\t\t\t\t\t\t\tif (Debugger.ShouldLogSafeModeCapturedError())\n\
\t\t\t\t\t\t\t{\n\
\t\t\t\t\t\t\t\tDebugger.LogSafeModeCapturedError(string.Format(\"Target or field is missing/null ({0}) \\u25ba {1}\\n\\n{2}\\n\\n\", ex.TargetSite, ex.Message, ex.StackTrace), t);\n\
\t\t\t\t\t\t\t}\n\
\t\t\t\t\t\t\tTweenManager.Despawn(t);\n\
\t\t\t\t\t\t\tDOTween.safeModeReport.Add(SafeModeReport.SafeModeReportType.TargetOrFieldMissing);\n\
\t\t\t\t\t\t\treturn null;\n\
\t\t\t\t\t\t}\n\
\t\t\t\t\t}\n\
\t\t\t\t\telse\n\
\t\t\t\t\t{\n\
\t\t\t\t\t\tt.startValue = t.tweenPlugin.ConvertToStartValue(t, t.getter());\n\
\t\t\t\t\t}\n\
\t\t\t\t}\n\
\t\t\t\tt.tweenPlugin.SetChangeValue(t);\n\
\t\t\t}\n\
\t\t\tif (newDuration > 0f)\n\
\t\t\t{\n\
\t\t\t\tt.duration = newDuration;\n\
\t\t\t\tif (t.startupDone)\n\
\t\t\t\t{\n\
\t\t\t\t\tDOStartupDurationBased(t);\n\
\t\t\t\t}\n\
\t\t\t}\n\
\t\t\tTween.DoGoto(t, 0f, 0, UpdateMode.IgnoreOnUpdate);\n\
\t\t\treturn t;\n\
\t\t}\n",
        "DoChangeEndValue",
        &mut done,
    )?;

    let s = relift_method(
        s,
        r"internal static TweenerCore<T1, T2, TPlugOptions> DoChangeValues<T1, T2, TPlugOptions>\(",
        "\
\t\tinternal static TweenerCore<T1, T2, TPlugOptions> DoChangeValues<T1, T2, TPlugOptions>(TweenerCore<T1, T2, TPlugOptions> t, T2 newStartValue, T2 newEndValue, float newDuration) where TPlugOptions : struct, IPlugOptions\n\
\t\t{\n\
\t\t\t// REPAIRED (port/REPAIRS.md #121)\n\
\t\t\tt.isFrom = false;\n\
\t\t\tt.hasManuallySetStartValue = true;\n\
\t\t\tt.isRelative = false;\n\
\t\t\tt.startValue = newStartValue;\n\
\t\t\tt.endValue = newEndValue;\n\
\t\t\tif (t.startupDone)\n\
\t\t\t{\n\
\t\t\t\tif (t.specialStartupMode != SpecialStartupMode.None && !DOStartupSpecials(t))\n\
\t\t\t\t{\n\
\t\t\t\t\treturn null;\n\
\t\t\t\t}\n\
\t\t\t\tt.tweenPlugin.SetChangeValue(t);\n\
\t\t\t}\n\
\t\t\tif (newDuration > 0f)\n\
\t\t\t{\n\
\t\t\t\tt.duration = newDuration;\n\
\t\t\t\tif (t.startupDone)\n\
\t\t\t\t{\n\
\t\t\t\t\tDOStartupDurationBased(t);\n\
\t\t\t\t}\n\
\t\t\t}\n\
\t\t\tTween.DoGoto(t, 0f, 0, UpdateMode.IgnoreOnUpdate);\n\
\t\t\treturn t;\n\
\t\t}\n",
        "DoChangeValues",
        &mut done,
    )?;

    let s = relift_method(
        s,
        r"private static void DOStartupDurationBased<T1, T2, TPlugOptions>\(",
        "\
\t\tprivate static void DOStartupDurationBased<T1, T2, TPlugOptions>(TweenerCore<T1, T2, TPlugOptions> t) where TPlugOptions : struct, IPlugOptions\n\
\t\t{\n\
\t\t\t// REPAIRED (port/REPAIRS.md #121)\n\
\t\t\tif (t.isSpeedBased)\n\
\t\t\t{\n\
\t\t\t\tt.duration = t.tweenPlugin.GetSpeedBasedDuration(t.plugOptions, t.duration, t.changeValue);\n\
\t\t\t}\n\
\t\t\tt.fullDuration = ((t.loops < 0) ? float.PositiveInfinity : (t.duration * (float)t.loops));\n\
\t\t}\n",
        "DOStartupDurationBased",
        &mut done,
    )?;
    tree.set(p_tweener, s);

    let re_left = Regex::new(r"__Rewind\.(?:Opaque|Effect|Reference)")?;
    let mut left = 0usize;
    for rel in [p_core, p_tweener] {
        if let Some(txt) = tree.get(rel) {
            left += re_left.find_iter(txt).count();
        }
    }
    Ok((0,
        format!(
            "121: DOTween generic core: {} methods re-lifted; placeholders left in TweenerCore / Tweener: {left}",
            done.len()
        ),
    ))
}
