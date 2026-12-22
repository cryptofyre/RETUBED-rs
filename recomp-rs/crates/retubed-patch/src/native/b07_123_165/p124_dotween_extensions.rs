use crate::lib_helpers::{replace_exact, replace_method, replace_once, resolve_or_literal};
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Context, Result};
use fancy_regex::Captures;
use regex::{NoExpand, Regex};

const TAG: &str = "// REPAIRED (port/REPAIRS.md #124)";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    if !tree.has_assembly("DOTween") {
        return Ok((0, "124: no DOTween in the tree".to_string()));
    }

    let p = "DOTween/DG/Tweening/ShortcutExtensions.cs";
    let s = tree
        .get(p)
        .with_context(|| format!("124: missing {p}"))?
        .to_string();

    let euler_re = crate::lib_helpers::compile_fancy(
        r"Footlong\.PortCompat\.PortCompat\.QuaternionFromEulerRad\(System\.Runtime\.CompilerServices\.Unsafe\.As<long, Vector3>\(ref \(long\)\(\(uint\)BitConverter\.SingleToInt32Bits\((\w+)\.x \* \(\(float\)Math\.PI / 180f\)\) \| \(\(ulong\)\(uint\)BitConverter\.SingleToInt32Bits\(\1\.y \* \(\(float\)Math\.PI / 180f\)\) << 32\)\)\)\)",
    )?;
    let block_tag = TAG.replace("//", "/*");
    let mut n = 0usize;
    let s = euler_re
        .replace_all(&s, |caps: &Captures| {
            n += 1;
            format!("Quaternion.Euler({}) {} */", &caps[1], block_tag)
        })
        .into_owned();
    if n != 5 {
        bail!("124: rotation setters x{n}, expected 5");
    }

    let re_ilspy = Regex::new(
        r"\n\t+static ref readonly T ILSpyHelper_AsRefReadOnly<T>\(in T temp\)\n\t+\{\n\t+//ILSpy[^\n]*\n\t+return ref temp;\n\t+\}",
    )?;
    let s = re_ilspy.replace_all(&s, NoExpand("")).into_owned();

    let s = replace_method(
        &s,
        r"public unsafe static Tweener DOBlendablePunchRotation\(this Transform target, Vector3 punch, float duration, int vibrato = 10, float elasticity = 1f\)",
        &format!(
            "\t\tpublic static Tweener DOBlendablePunchRotation(this Transform target, Vector3 punch, float duration, int vibrato = 10, float elasticity = 1f)\n\
\t\t{{\n\
\t\t\t{TAG}\n\
\t\t\tif (!(duration <= 0f))\n\
\t\t\t{{\n\
\t\t\t\tVector3 to = Vector3.zero;\n\
\t\t\t\tDOGetter<Vector3> getter = () => to;\n\
\t\t\t\tDOSetter<Vector3> setter = (Vector3 v) =>\n\
\t\t\t\t{{\n\
\t\t\t\t\tQuaternion qto = Quaternion.Euler(to.x, to.y, to.z);\n\
\t\t\t\t\tQuaternion qnew = Quaternion.Euler(v.x, v.y, v.z);\n\
\t\t\t\t\tQuaternion diff = qnew * Quaternion.Inverse(qto);\n\
\t\t\t\t\tto = v;\n\
\t\t\t\t\tQuaternion currRot = target.rotation;\n\
\t\t\t\t\ttarget.rotation = currRot * Quaternion.Inverse(currRot) * diff * currRot;\n\
\t\t\t\t}};\n\
\t\t\t\treturn DOTween.Punch(getter, setter, punch, duration, vibrato, elasticity).Blendable().SetTarget(target);\n\
\t\t\t}}\n\
\t\t\tif (Debugger.logPriority >= 1)\n\
\t\t\t{{\n\
\t\t\t\tDebug.LogWarning(\"DOBlendablePunchRotation: duration can't be 0, returning NULL without creating a tween\");\n\
\t\t\t}}\n\
\t\t\treturn null;\n\
\t\t}}\n"
        ),
    )?;

    let old_look_up = "\t\t\tif ((((up.HasValue ? 1uL : 0uL) | ((ulong)(uint)BitConverter.SingleToInt32Bits(up.GetValueOrDefault().x) << 32)) & 0xFFL) != 0L)\n\
\t\t\t{\n\
\t\t\t\tVector3 value = ((Vector3?*)(&num))->Value;\n\
\t\t\t\tx = value.x;\n\
\t\t\t\ty = value.y;\n\
\t\t\t\tz = value.z;\n\
\t\t\t}";
    let s = replace_once(
        &s,
        old_look_up,
        &format!(
            "\t\t\tif (up.HasValue) {TAG}: up.Value (was read through an 8-byte long)\n\
\t\t\t{{\n\
\t\t\t\tVector3 value = up.Value;\n\
\t\t\t\tx = value.x;\n\
\t\t\t\ty = value.y;\n\
\t\t\t\tz = value.z;\n\
\t\t\t}}"
        ),
        "124: LookAt up read not found",
    )?;

    let s = replace_once(
        &s,
        "\t\t\tlong num = (up.HasValue ? 1L : 0L) | (long)((ulong)(uint)BitConverter.SingleToInt32Bits(up.GetValueOrDefault().x) << 32);\n",
        "",
        "124: LookAt packed up not found",
    )?;

    let lookat_sig = resolve_or_literal(
        &s,
        "A1:800:1:2:59:39b0530f3d669203:39b0530f3d669203c47c35fa:afd044db5e36fa346cd715e0",
    )?;
    let s = s.replacen(
        &lookat_sig,
        "private static Tweener LookAt(this Transform target,",
        1,
    );

    let s = replace_exact(
        &s,
        "\t\t\tlong num = (gizmoColor.HasValue ? 1L : 0L) | (long)((ulong)(uint)BitConverter.SingleToInt32Bits(gizmoColor.GetValueOrDefault().r) << 32);\n",
        "",
        2,
        "124: DOPath packed gizmoColor",
    )?;

    let dopath_gizmo = resolve_or_literal(
        &s,
        "A1:1220:1:44:57:2ccab09a035ac448:2ccab09a035ac44828260529:fd63c4b5bc261b70efd0d0fc",
    )?;
    let s = s.replace(
        &dopath_gizmo,
        &format!(
            "(1 >= resolution) ? 1 : resolution, gizmoColor); {TAG}: the parameter (was a long unboxed as Color?)"
        ),
    );

    let re_il0067 = Regex::new(r"\n\t+//IL_0067: Expected VT, but got I8")?;
    let mut s = re_il0067.replace_all(&s, NoExpand("")).into_owned();

    for (name, prop) in [
        ("DOBlendableRotateBy", "rotation"),
        ("DOBlendableLocalRotateBy", "localRotation"),
    ] {
        let rx = format!(
            r"public unsafe static Tweener {name}\(this Transform target, Vector3 byValue, float duration, RotateMode mode = RotateMode\.Fast\)"
        );
        s = replace_method(
            &s,
            &rx,
            &format!(
                "\t\tpublic static Tweener {name}(this Transform target, Vector3 byValue, float duration, RotateMode mode = RotateMode.Fast)\n\
\t\t{{\n\
\t\t\t{TAG}\n\
\t\t\tQuaternion to = Quaternion.identity;\n\
\t\t\tDOGetter<Quaternion> getter = () => to;\n\
\t\t\tDOSetter<Quaternion> setter = (Quaternion x) =>\n\
\t\t\t{{\n\
\t\t\t\tQuaternion diff = x * Quaternion.Inverse(to);\n\
\t\t\t\tto = x;\n\
\t\t\t\tQuaternion currRot = target.{prop};\n\
\t\t\t\ttarget.{prop} = currRot * Quaternion.Inverse(currRot) * diff * currRot;\n\
\t\t\t}};\n\
\t\t\tTweenerCore<Quaternion, Vector3, QuaternionOptions> tweenerCore = DOTween.To(getter, setter, byValue, duration).Blendable().SetTarget(target);\n\
\t\t\ttweenerCore.plugOptions.rotateMode = mode;\n\
\t\t\treturn tweenerCore;\n\
\t\t}}\n"
            ),
        )?;
    }
    tree.set(p, s);

    let p = "DOTween/DG/Tweening/TweenSettingsExtensions.cs";
    let s = tree
        .get(p)
        .with_context(|| format!("124: missing {p}"))?
        .to_string();
    let s = replace_method(
        &s,
        r"public static T From<T>\(this T t, bool isRelative\) where T : Tweener",
        &format!(
            "\t\tpublic static T From<T>(this T t, bool isRelative) where T : Tweener\n\
\t\t{{\n\
\t\t\t{TAG}\n\
\t\t\treturn t.From(setImmediately: true, isRelative);\n\
\t\t}}\n"
        ),
    )?;
    let s = replace_method(
        &s,
        r"public static TweenerCore<T1, T2, TPlugOptions> From<T1, T2, TPlugOptions>\(this TweenerCore<T1, T2, TPlugOptions> t, T2 fromValue,",
        &format!(
            "\t\tpublic static TweenerCore<T1, T2, TPlugOptions> From<T1, T2, TPlugOptions>(this TweenerCore<T1, T2, TPlugOptions> t, T2 fromValue, bool setImmediately = true, bool isRelative = false) where TPlugOptions : struct, IPlugOptions\n\
\t\t{{\n\
\t\t\t{TAG}\n\
\t\t\tif (t != null && t.active && !t.creationLocked && t.isFromAllowed)\n\
\t\t\t{{\n\
\t\t\t\tt.isFrom = true;\n\
\t\t\t\tt.SetFrom(fromValue, setImmediately, isRelative);\n\
\t\t\t}}\n\
\t\t\treturn t;\n\
\t\t}}\n"
        ),
    )?;
    let s = replace_method(
        &s,
        r"private unsafe static void SetPathForwardDirection\(this TweenerCore<Vector3, Path, PathOptions> t, Vector3\? forwardDirection = null, Vector3\? up = null\)",
        &format!(
            "\t\tprivate static void SetPathForwardDirection(this TweenerCore<Vector3, Path, PathOptions> t, Vector3? forwardDirection = null, Vector3? up = null)\n\
\t\t{{\n\
\t\t\t{TAG}\n\
\t\t\tif (t == null || !t.active)\n\
\t\t\t{{\n\
\t\t\t\treturn;\n\
\t\t\t}}\n\
\t\t\tt.plugOptions.hasCustomForwardDirection = (forwardDirection.HasValue && forwardDirection != Vector3.zero) || (up.HasValue && up != Vector3.zero);\n\
\t\t\tif (t.plugOptions.hasCustomForwardDirection)\n\
\t\t\t{{\n\
\t\t\t\tif (forwardDirection == Vector3.zero)\n\
\t\t\t\t{{\n\
\t\t\t\t\tforwardDirection = Vector3.forward;\n\
\t\t\t\t}}\n\
\t\t\t\tt.plugOptions.forward = Quaternion.LookRotation((!forwardDirection.HasValue) ? Vector3.forward : forwardDirection.Value, (!up.HasValue) ? Vector3.up : up.Value);\n\
\t\t\t}}\n\
\t\t}}\n"
        ),
    )?;
    tree.set(p, s);

    Ok((
        0,
        "124: DOTween extensions: 5 rotation setters, DOBlendablePunchRotation, LookAt up, DOPath / DOLocalPath gizmoColor, DOBlendable(Local)RotateBy, From x2, SetPathForwardDirection".to_string(),
    ))
}
