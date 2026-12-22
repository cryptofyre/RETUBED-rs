use crate::lib_helpers::{replace_exact, replace_method};
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Context, Result};
use regex::{NoExpand, Regex};

const UNDEF: &str = "__Rewind.Opaque<int>(\"__undefined()\")";
const NOTE_UNDEF: &str =
    "__Rewind.Note(\"1 part(s) of this method were not recovered: native operation left in the code (undefined)\");";

const FILTERED_OP: &str = "\
\t\tinternal static int FilteredOperation(OperationType operationType, FilterType filterType, object id, bool optionalBool, float optionalFloat, object optionalObj = null, object[] optionalArray = null)\n\
\t\t{\n\
\t\t\t// REPAIRED (port/REPAIRS.md #122): re-lifted from the machine code (0x4B6526C)\n\
\t\t\tint totInvolved = 0;\n\
\t\t\tbool hasDespawned = false;\n\
\t\t\tint optionalArrayLen = ((optionalArray != null) ? optionalArray.Length : 0);\n\
\t\t\tbool useStringId = false;\n\
\t\t\tstring stringId = null;\n\
\t\t\tbool useIntId = false;\n\
\t\t\tint intId = 0;\n\
\t\t\tswitch (filterType)\n\
\t\t\t{\n\
\t\t\tcase FilterType.TargetOrId:\n\
\t\t\tcase FilterType.TargetAndId:\n\
\t\t\t\tif (id is string)\n\
\t\t\t\t{\n\
\t\t\t\t\tuseStringId = true;\n\
\t\t\t\t\tstringId = (string)id;\n\
\t\t\t\t}\n\
\t\t\t\telse if (id is int)\n\
\t\t\t\t{\n\
\t\t\t\t\tuseIntId = true;\n\
\t\t\t\t\tintId = (int)id;\n\
\t\t\t\t}\n\
\t\t\t\tbreak;\n\
\t\t\t}\n\
\t\t\tfor (int i = _maxActiveLookupId; i > -1; i--)\n\
\t\t\t{\n\
\t\t\t\tTween t = _activeTweens[i];\n\
\t\t\t\tif (t == null || !t.active)\n\
\t\t\t\t{\n\
\t\t\t\t\tcontinue;\n\
\t\t\t\t}\n\
\t\t\t\tbool isFilterCompliant = false;\n\
\t\t\t\tswitch (filterType)\n\
\t\t\t\t{\n\
\t\t\t\tcase FilterType.All:\n\
\t\t\t\t\tisFilterCompliant = true;\n\
\t\t\t\t\tbreak;\n\
\t\t\t\tcase FilterType.TargetOrId:\n\
\t\t\t\t\tif (useStringId)\n\
\t\t\t\t\t{\n\
\t\t\t\t\t\tisFilterCompliant = t.stringId != null && t.stringId == stringId;\n\
\t\t\t\t\t}\n\
\t\t\t\t\telse if (useIntId)\n\
\t\t\t\t\t{\n\
\t\t\t\t\t\tisFilterCompliant = t.intId == intId;\n\
\t\t\t\t\t}\n\
\t\t\t\t\telse\n\
\t\t\t\t\t{\n\
\t\t\t\t\t\tisFilterCompliant = (t.id != null && id.Equals(t.id)) || (t.target != null && id.Equals(t.target));\n\
\t\t\t\t\t}\n\
\t\t\t\t\tbreak;\n\
\t\t\t\tcase FilterType.TargetAndId:\n\
\t\t\t\t\tif (useStringId)\n\
\t\t\t\t\t{\n\
\t\t\t\t\t\tisFilterCompliant = t.target != null && t.stringId == stringId && optionalObj != null && optionalObj.Equals(t.target);\n\
\t\t\t\t\t}\n\
\t\t\t\t\telse if (useIntId)\n\
\t\t\t\t\t{\n\
\t\t\t\t\t\tisFilterCompliant = t.target != null && optionalObj != null && t.intId == intId && optionalObj.Equals(t.target);\n\
\t\t\t\t\t}\n\
\t\t\t\t\telse\n\
\t\t\t\t\t{\n\
\t\t\t\t\t\tisFilterCompliant = t.id != null && optionalObj != null && t.target != null && id.Equals(t.id) && optionalObj.Equals(t.target);\n\
\t\t\t\t\t}\n\
\t\t\t\t\tbreak;\n\
\t\t\t\tcase FilterType.AllExceptTargetsOrIds:\n\
\t\t\t\t\tisFilterCompliant = true;\n\
\t\t\t\t\tfor (int c = 0; c < optionalArrayLen; c++)\n\
\t\t\t\t\t{\n\
\t\t\t\t\t\tobject objId = optionalArray[c];\n\
\t\t\t\t\t\tif (objId is string)\n\
\t\t\t\t\t\t{\n\
\t\t\t\t\t\t\tuseStringId = true;\n\
\t\t\t\t\t\t\tstringId = (string)objId;\n\
\t\t\t\t\t\t}\n\
\t\t\t\t\t\telse if (objId is int)\n\
\t\t\t\t\t\t{\n\
\t\t\t\t\t\t\tuseIntId = true;\n\
\t\t\t\t\t\t\tintId = (int)objId;\n\
\t\t\t\t\t\t}\n\
\t\t\t\t\t\tif ((useStringId && t.stringId == stringId) || (useIntId && t.intId == intId) || (t.id != null && objId.Equals(t.id)) || (t.target != null && objId.Equals(t.target)))\n\
\t\t\t\t\t\t{\n\
\t\t\t\t\t\t\tisFilterCompliant = false;\n\
\t\t\t\t\t\t\tbreak;\n\
\t\t\t\t\t\t}\n\
\t\t\t\t\t}\n\
\t\t\t\t\tbreak;\n\
\t\t\t\t}\n\
\t\t\t\tif (!isFilterCompliant)\n\
\t\t\t\t{\n\
\t\t\t\t\tcontinue;\n\
\t\t\t\t}\n\
\t\t\t\tswitch (operationType)\n\
\t\t\t\t{\n\
\t\t\t\tcase OperationType.Despawn:\n\
\t\t\t\t\ttotInvolved++;\n\
\t\t\t\t\tt.active = false;\n\
\t\t\t\t\tif (!isUpdateLoop)\n\
\t\t\t\t\t{\n\
\t\t\t\t\t\tDespawn(t, modifyActiveLists: false);\n\
\t\t\t\t\t\thasDespawned = true;\n\
\t\t\t\t\t\t_KillList.Add(t);\n\
\t\t\t\t\t}\n\
\t\t\t\t\tbreak;\n\
\t\t\t\tcase OperationType.Complete:\n\
\t\t\t\t{\n\
\t\t\t\t\tbool hasAutoKill = t.autoKill;\n\
\t\t\t\t\tif (!t.startupDone)\n\
\t\t\t\t\t{\n\
\t\t\t\t\t\tForceInit(t);\n\
\t\t\t\t\t}\n\
\t\t\t\t\tif (!Complete(t, modifyActiveLists: false, (optionalFloat > 0f) ? UpdateMode.Update : UpdateMode.Goto))\n\
\t\t\t\t\t{\n\
\t\t\t\t\t\tbreak;\n\
\t\t\t\t\t}\n\
\t\t\t\t\ttotInvolved += ((!optionalBool) ? 1 : (hasAutoKill ? 1 : 0));\n\
\t\t\t\t\tif (hasAutoKill)\n\
\t\t\t\t\t{\n\
\t\t\t\t\t\tif (isUpdateLoop)\n\
\t\t\t\t\t\t{\n\
\t\t\t\t\t\t\tt.active = false;\n\
\t\t\t\t\t\t}\n\
\t\t\t\t\t\telse\n\
\t\t\t\t\t\t{\n\
\t\t\t\t\t\t\thasDespawned = true;\n\
\t\t\t\t\t\t\t_KillList.Add(t);\n\
\t\t\t\t\t\t}\n\
\t\t\t\t\t}\n\
\t\t\t\t\tbreak;\n\
\t\t\t\t}\n\
\t\t\t\tcase OperationType.Flip:\n\
\t\t\t\t\tif (Flip(t))\n\
\t\t\t\t\t{\n\
\t\t\t\t\t\ttotInvolved++;\n\
\t\t\t\t\t}\n\
\t\t\t\t\tbreak;\n\
\t\t\t\tcase OperationType.Goto:\n\
\t\t\t\t\tif (!t.startupDone)\n\
\t\t\t\t\t{\n\
\t\t\t\t\t\tForceInit(t);\n\
\t\t\t\t\t}\n\
\t\t\t\t\tGoto(t, optionalFloat, optionalBool);\n\
\t\t\t\t\ttotInvolved++;\n\
\t\t\t\t\tbreak;\n\
\t\t\t\tcase OperationType.Pause:\n\
\t\t\t\t\tif (Pause(t))\n\
\t\t\t\t\t{\n\
\t\t\t\t\t\ttotInvolved++;\n\
\t\t\t\t\t}\n\
\t\t\t\t\tbreak;\n\
\t\t\t\tcase OperationType.Play:\n\
\t\t\t\t\tif (Play(t))\n\
\t\t\t\t\t{\n\
\t\t\t\t\t\ttotInvolved++;\n\
\t\t\t\t\t}\n\
\t\t\t\t\tbreak;\n\
\t\t\t\tcase OperationType.PlayBackwards:\n\
\t\t\t\t\tif (PlayBackwards(t))\n\
\t\t\t\t\t{\n\
\t\t\t\t\t\ttotInvolved++;\n\
\t\t\t\t\t}\n\
\t\t\t\t\tbreak;\n\
\t\t\t\tcase OperationType.PlayForward:\n\
\t\t\t\t\tif (PlayForward(t))\n\
\t\t\t\t\t{\n\
\t\t\t\t\t\ttotInvolved++;\n\
\t\t\t\t\t}\n\
\t\t\t\t\tbreak;\n\
\t\t\t\tcase OperationType.Restart:\n\
\t\t\t\t\tif (Restart(t, optionalBool, optionalFloat))\n\
\t\t\t\t\t{\n\
\t\t\t\t\t\ttotInvolved++;\n\
\t\t\t\t\t}\n\
\t\t\t\t\tbreak;\n\
\t\t\t\tcase OperationType.Rewind:\n\
\t\t\t\t\tif (Rewind(t, optionalBool))\n\
\t\t\t\t\t{\n\
\t\t\t\t\t\ttotInvolved++;\n\
\t\t\t\t\t}\n\
\t\t\t\t\tbreak;\n\
\t\t\t\tcase OperationType.SmoothRewind:\n\
\t\t\t\t\tif (SmoothRewind(t))\n\
\t\t\t\t\t{\n\
\t\t\t\t\t\ttotInvolved++;\n\
\t\t\t\t\t}\n\
\t\t\t\t\tbreak;\n\
\t\t\t\tcase OperationType.TogglePause:\n\
\t\t\t\t\tif (TogglePause(t))\n\
\t\t\t\t\t{\n\
\t\t\t\t\t\ttotInvolved++;\n\
\t\t\t\t\t}\n\
\t\t\t\t\tbreak;\n\
\t\t\t\tcase OperationType.IsTweening:\n\
\t\t\t\t\tif ((!t.isComplete || !t.autoKill) && (!optionalBool || t.isPlaying))\n\
\t\t\t\t\t{\n\
\t\t\t\t\t\ttotInvolved++;\n\
\t\t\t\t\t}\n\
\t\t\t\t\tbreak;\n\
\t\t\t\t}\n\
\t\t\t}\n\
\t\t\tif (hasDespawned)\n\
\t\t\t{\n\
\t\t\t\tfor (int j = _KillList.Count - 1; j > -1; j--)\n\
\t\t\t\t{\n\
\t\t\t\t\tTween tween = _KillList[j];\n\
\t\t\t\t\tif (tween.activeId != -1)\n\
\t\t\t\t\t{\n\
\t\t\t\t\t\tRemoveActiveTween(tween);\n\
\t\t\t\t\t}\n\
\t\t\t\t}\n\
\t\t\t\t_KillList.Clear();\n\
\t\t\t}\n\
\t\t\treturn totInvolved;\n\
\t\t}\n";

const TO_METHOD: &str = "\
\t\tpublic static TweenerCore<T1, T2, TPlugOptions> To<T1, T2, TPlugOptions>(ABSTweenPlugin<T1, T2, TPlugOptions> plugin, DOGetter<T1> getter, DOSetter<T1> setter, T2 endValue, float duration) where TPlugOptions : struct, IPlugOptions\n\
\t\t{\n\
\t\t\t// REPAIRED (port/REPAIRS.md #122)\n\
\t\t\treturn ApplyTo(getter, setter, endValue, duration, plugin);\n\
\t\t}\n";

const APPLY_TO_METHOD: &str = "\
\t\tprivate static TweenerCore<T1, T2, TPlugOptions> ApplyTo<T1, T2, TPlugOptions>(DOGetter<T1> getter, DOSetter<T1> setter, T2 endValue, float duration, ABSTweenPlugin<T1, T2, TPlugOptions> plugin = null) where TPlugOptions : struct, IPlugOptions\n\
\t\t{\n\
\t\t\t// REPAIRED (port/REPAIRS.md #122)\n\
\t\t\tInitCheck();\n\
\t\t\tTweenerCore<T1, T2, TPlugOptions> tweener = TweenManager.GetTweener<T1, T2, TPlugOptions>();\n\
\t\t\tif (!Tweener.Setup(tweener, getter, setter, endValue, duration, plugin))\n\
\t\t\t{\n\
\t\t\t\tTweenManager.Despawn(tweener);\n\
\t\t\t\treturn null;\n\
\t\t\t}\n\
\t\t\treturn tweener;\n\
\t\t}\n";

const SHAKE_METHOD: &str = "\
\t\tprivate static TweenerCore<Vector3, Vector3[], Vector3ArrayOptions> Shake(DOGetter<Vector3> getter, DOSetter<Vector3> setter, float duration, Vector3 strength, int vibrato, float randomness, bool ignoreZAxis, bool vectorBased, bool fadeOut, ShakeRandomnessMode randomnessMode)\n\
\t\t{\n\
\t\t\t// REPAIRED (port/REPAIRS.md #122): re-lifted from the machine code (0x4B2DFB4); Unity's Vector3 / Quaternion members were inlined there\n\
\t\t\tfloat shakeMagnitude = (vectorBased ? strength.magnitude : strength.x);\n\
\t\t\tfloat iterations = (float)vibrato * duration;\n\
\t\t\t// IL2CPP's float -> int on ARM64: fcvtzs saturates (NaN -> 0), and +infinity is mapped to the minimum\n\
\t\t\tint totIterations = ((iterations == float.PositiveInfinity) ? 2 : Math.Max(2, (iterations >= 2.1474836E+09f) ? int.MaxValue : (float.IsNaN(iterations) ? 0 : (int)iterations)));\n\
\t\t\tfloat decayXTween = shakeMagnitude / (float)totIterations;\n\
\t\t\tfloat[] tDurations = new float[totIterations];\n\
\t\t\tfloat sum = 0f;\n\
\t\t\tfor (int i = 0; i < totIterations; i++)\n\
\t\t\t{\n\
\t\t\t\tfloat iterationPerc = (float)(i + 1) / (float)totIterations;\n\
\t\t\t\tfloat tDuration = (fadeOut ? (duration * iterationPerc) : (duration / (float)totIterations));\n\
\t\t\t\tsum += tDuration;\n\
\t\t\t\ttDurations[i] = tDuration;\n\
\t\t\t}\n\
\t\t\tfloat tDurationMultiplier = duration / sum;\n\
\t\t\tfor (int j = 0; j < totIterations; j++)\n\
\t\t\t{\n\
\t\t\t\ttDurations[j] = tDurations[j] * tDurationMultiplier;\n\
\t\t\t}\n\
\t\t\tfloat ang = UnityEngine.Random.Range(0f, 360f);\n\
\t\t\tVector3[] tos = new Vector3[totIterations];\n\
\t\t\tfor (int k = 0; k < totIterations; k++)\n\
\t\t\t{\n\
\t\t\t\tif (k < totIterations - 1)\n\
\t\t\t\t{\n\
\t\t\t\t\tQuaternion rndQuaternion = Quaternion.identity;\n\
\t\t\t\t\tif (randomnessMode == ShakeRandomnessMode.Harmonic)\n\
\t\t\t\t\t{\n\
\t\t\t\t\t\tif (k > 0)\n\
\t\t\t\t\t\t{\n\
\t\t\t\t\t\t\tang = ang - 180f + UnityEngine.Random.Range(0f, randomness);\n\
\t\t\t\t\t\t}\n\
\t\t\t\t\t\tif (vectorBased || !ignoreZAxis)\n\
\t\t\t\t\t\t{\n\
\t\t\t\t\t\t\trndQuaternion = Quaternion.AngleAxis(UnityEngine.Random.Range(0f, randomness), Vector3.up);\n\
\t\t\t\t\t\t}\n\
\t\t\t\t\t}\n\
\t\t\t\t\telse\n\
\t\t\t\t\t{\n\
\t\t\t\t\t\tif (k > 0)\n\
\t\t\t\t\t\t{\n\
\t\t\t\t\t\t\tang = ang - 180f + UnityEngine.Random.Range(0f - randomness, randomness);\n\
\t\t\t\t\t\t}\n\
\t\t\t\t\t\tif (vectorBased || !ignoreZAxis)\n\
\t\t\t\t\t\t{\n\
\t\t\t\t\t\t\trndQuaternion = Quaternion.AngleAxis(UnityEngine.Random.Range(0f - randomness, randomness), Vector3.up);\n\
\t\t\t\t\t\t}\n\
\t\t\t\t\t}\n\
\t\t\t\t\tif (vectorBased)\n\
\t\t\t\t\t{\n\
\t\t\t\t\t\tVector3 to = rndQuaternion * DOTweenUtils.Vector3FromAngle(ang, shakeMagnitude);\n\
\t\t\t\t\t\tto.x = Vector3.ClampMagnitude(to, strength.x).x;\n\
\t\t\t\t\t\tto.y = Vector3.ClampMagnitude(to, strength.y).y;\n\
\t\t\t\t\t\tto.z = Vector3.ClampMagnitude(to, strength.z).z;\n\
\t\t\t\t\t\tto = to.normalized * shakeMagnitude;\n\
\t\t\t\t\t\ttos[k] = to;\n\
\t\t\t\t\t\tif (fadeOut)\n\
\t\t\t\t\t\t{\n\
\t\t\t\t\t\t\tshakeMagnitude -= decayXTween;\n\
\t\t\t\t\t\t}\n\
\t\t\t\t\t\tstrength = Vector3.ClampMagnitude(strength, shakeMagnitude);\n\
\t\t\t\t\t}\n\
\t\t\t\t\telse\n\
\t\t\t\t\t{\n\
\t\t\t\t\t\tif (ignoreZAxis)\n\
\t\t\t\t\t\t{\n\
\t\t\t\t\t\t\ttos[k] = DOTweenUtils.Vector3FromAngle(ang, shakeMagnitude);\n\
\t\t\t\t\t\t}\n\
\t\t\t\t\t\telse\n\
\t\t\t\t\t\t{\n\
\t\t\t\t\t\t\ttos[k] = rndQuaternion * DOTweenUtils.Vector3FromAngle(ang, shakeMagnitude);\n\
\t\t\t\t\t\t}\n\
\t\t\t\t\t\tif (fadeOut)\n\
\t\t\t\t\t\t{\n\
\t\t\t\t\t\t\tshakeMagnitude -= decayXTween;\n\
\t\t\t\t\t\t}\n\
\t\t\t\t\t}\n\
\t\t\t\t}\n\
\t\t\t\telse\n\
\t\t\t\t{\n\
\t\t\t\t\ttos[k] = Vector3.zero;\n\
\t\t\t\t}\n\
\t\t\t}\n\
\t\t\treturn ToArray(getter, setter, tos, tDurations).NoFrom().SetSpecialStartupMode(SpecialStartupMode.SetShake);\n\
\t\t}\n";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    if !tree.has_assembly("DOTween") {
        return Ok((0, "122: no DOTween in the tree".to_string()));
    }

    // --- TweenManager.cs ----------------------------------------------------
    let p_tm = "DOTween/DG/Tweening/Core/TweenManager.cs";
    let s = tree
        .get(p_tm)
        .with_context(|| format!("122: missing {p_tm}"))?
        .to_string();

    let re_empty = Regex::new(&format!(
        r"\n\t+if \({} == 0\)\n\t+\{{\n\t+\}}",
        regex::escape(UNDEF)
    ))?;
    let n_empty = re_empty.find_iter(&s).count();
    let s = re_empty.replace_all(&s, NoExpand("")).into_owned();

    let old_pool = format!("Tween[] array = (({UNDEF} != 0) ? pooledTweeners : _pooledTweeners);");
    if s.matches(&old_pool).count() != 1 {
        bail!("122: Despawn pool-array choice not found");
    }
    let s = s.replacen(&old_pool, "Tween[] array = _pooledTweeners;", 1);

    // ReorganizeActiveTweens: fancy_regex for backreference \1
    let re_reorg = crate::lib_helpers::compile_fancy(&format!(
        r"\n(\t+)if \({} != 0\)\n\t+\{{\n(?:.*\n)*?\1\}}\n\1else\n\1\{{\n((?:.*\n)*?)\1\}}\n",
        regex::escape(UNDEF)
    ))?;
    let m = re_reorg
        .captures(&s)?
        .ok_or_else(|| anyhow::anyhow!("122: ReorganizeActiveTweens choice not found"))?;
    let m0 = m.get(0).unwrap();
    if !m0.as_str().contains("tween.activeId = ") {
        bail!("122: ReorganizeActiveTweens choice not found");
    }
    let else_body = m.get(2).unwrap().as_str();
    let re_dedent = Regex::new(r"(?m)^\t")?;
    let body = re_dedent.replace_all(else_body, NoExpand(""));
    let s = format!("{}\n{body}{}", &s[..m0.start()], &s[m0.end()..]);

    let n_notes = s.matches(NOTE_UNDEF).count();
    let re_notes = Regex::new(&format!(r"\n\t+{}", regex::escape(NOTE_UNDEF)))?;
    let s = re_notes.replace_all(&s, NoExpand("")).into_owned();

    let s = replace_method(
        &s,
        r"internal static int FilteredOperation\(OperationType operationType, FilterType filterType, object id, bool optionalBool, float optionalFloat, object optionalObj = null, object\[\] optionalArray = null\)",
        FILTERED_OP,
    )?;
    tree.set(p_tm, s);

    // --- DOTween.cs ---------------------------------------------------------
    let p_dt = "DOTween/DG/Tweening/DOTween.cs";
    let s = tree
        .get(p_dt)
        .with_context(|| format!("122: missing {p_dt}"))?
        .to_string();
    let s = replace_exact(
        &s,
        "(float)withCallbacks",
        "(withCallbacks ? 1f : 0f)",
        2,
        "122: (float)withCallbacks",
    )?;
    let s = replace_method(
        &s,
        r"public static TweenerCore<T1, T2, TPlugOptions> To<T1, T2, TPlugOptions>\(ABSTweenPlugin<T1, T2, TPlugOptions> plugin,",
        TO_METHOD,
    )?;
    let s = replace_method(
        &s,
        r"private static TweenerCore<T1, T2, TPlugOptions> ApplyTo<T1, T2, TPlugOptions>\(",
        APPLY_TO_METHOD,
    )?;
    let s = replace_method(
        &s,
        r"private static TweenerCore<Vector3, Vector3\[\], Vector3ArrayOptions> Shake\(DOGetter<Vector3> getter, DOSetter<Vector3> setter, float duration, Vector3 strength,",
        SHAKE_METHOD,
    )?;
    tree.set(p_dt, s);

    Ok((0,
        format!(
            "122: TweenManager: {n_empty} class-init checks dropped, {n_notes} notes, FilteredOperation re-lifted; DOTween: To / ApplyTo / Shake re-lifted, Complete(All) withCallbacks"
        ),
    ))
}
