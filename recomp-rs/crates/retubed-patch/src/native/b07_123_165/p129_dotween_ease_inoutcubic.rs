use crate::lib_helpers::{replace_once, resolve_or_literal};
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Context, Result};

const P: &str = "DOTween/DG/Tweening/Core/Easing/EaseManager.cs";
const P2: &str = "DOTween/DG/Tweening/Plugins/Core/PathCore/Path.cs";
const TAG: &str = "// REPAIRED (port/REPAIRS.md #129)";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    if !tree.exists(P) {
        return Ok((0, "129: no DOTween in the tree".to_string()));
    }
    let s = tree
        .get(P)
        .with_context(|| format!("129: missing {P}"))?
        .to_string();
    if s.contains(TAG) {
        return Ok((0, "129: already applied".to_string()));
    }
    let old = "\t\t\t\tfloat num64 = time / (duration * 0.5f);\n\
\t\t\t\tif (!(num64 < 1f))\n\
\t\t\t\t{\n\
\t\t\t\t\tfloat num65 = num64 + -2f;\n\
\t\t\t\t\tnum13 = num65 * num65;\n\
\t\t\t\t\tnum12 = num65;\n\
\t\t\t\t\tgoto IL_07d6;\n\
\t\t\t\t}\n\
\t\t\t\tnum57 = 0.5f;\n\
\t\t\t\tgoto IL_0523;";
    let count = s.matches(old).count();
    if count != 1 {
        bail!("129: InOutCubic case x{count}");
    }
    let inner = resolve_or_literal(
        old,
        "A1:760:2:0:18:ac97b2e379079410:a2b551d005c18560611beeb4:df504c010f0d8a5124b9c9ac",
    )?;
    let new_block = old.replace(
        &inner,
        &format!(
            "\t\t\t\tnum = num64; {TAG}: the half-time the shared block reads (was 0f)\n\
\t\t\t\tnum57 = 0.5f;\n"
        ),
    );
    let s = s.replace(old, &new_block);
    tree.set(P, s);

    let s2 = tree
        .get(P2)
        .with_context(|| format!("129: missing {P2}"))?
        .to_string();
    let old2 = "\t\t\tint num3 = num2 + (num2 << 2) << 1;\n\
\t\t\tif (array != null)\n\
\t\t\t{\n\
\t\t\t\tnum = num3 | 1;";
    let new2 = format!(
        "\t\t\tint num3 = num2 + (num2 << 2) << 1;\n\
\t\t\tnum = num3 | 1; {TAG}: the length on every path (was 0 for the first array)\n\
\t\t\tif (array != null)\n\
\t\t\t{{"
    );
    let s2 = replace_once(
        &s2,
        old2,
        &new2,
        "129: RefreshNonLinearDrawWps length not found",
    )?;
    tree.set(P2, s2);

    Ok((
        0,
        "129: EaseManager.Evaluate InOutCubic first half reads its half-time; RefreshNonLinearDrawWps array length".to_string(),
    ))
}
