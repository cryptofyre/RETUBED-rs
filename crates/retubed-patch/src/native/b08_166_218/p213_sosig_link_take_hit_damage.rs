use crate::lib_helpers::resolve_or_literal;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Result};

const P: &str = "Footlong/Footlong/AI/SosigLink.cs";
const TAG: &str = "// REPAIRED (port/REPAIRS.md #213)";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let Some(s) = tree.get(P) else {
        return Ok((0, "213: Footlong not in this tree".into()));
    };
    let s = s.to_string();
    if s.contains(TAG) {
        return Ok((0, "213: already applied".into()));
    }

    let start = resolve_or_literal(
        &s,
        "A1:329:2:0:36:67851569b017f61a:976304ef9f6e3d2f3e2b3ada:8be7e753f87a34aaece35941",
    )?;
    let end_marker = resolve_or_literal(
        &s,
        "A1:363:1:4:104:49be2a399402f2c0:49be2a399402f2c02dd9056b:5b4194ff456df86b6e593ef0",
    )?;
    if s.matches(&start).count() != 1 || s.matches(&end_marker).count() != 1 {
        bail!("213: anchors not found");
    }
    let i = s.find(&start).unwrap();
    let em_pos = s.find(&end_marker).unwrap();
    let j = s[em_pos..]
        .find('\n')
        .map(|d| em_pos + d + 1)
        .ok_or_else(|| anyhow::anyhow!("213: missing newline after end_marker"))?;
    let old = &s[i..j];
    for must in [
        r#"__Rewind.Opaque<long>("__frame()")"#,
        "A1:356:1:4:48:07ca325a38b2b8ff:07ca325a38b2b8ffde8a7ea6:691c6b9f45a71d8aa24d65f9",
        "A1:357:1:4:29:e7f9209686392bd7:e7f9209686392bd751a6bd9a:429b9926d3c0d9cc58ea16af",
    ] {
        let resolved = resolve_or_literal(old, must)?;
        if !old.contains(&resolved) {
            bail!("213: unexpected block ({must} missing)");
        }
    }

    let new_text = format!(
        "\t\t\t\tsosigLinkStats = linkStats.LinkStats(linkIndex); {TAG}: the 0x38-byte struct returned by LinkStats (0x4F694A0)\n\
\t\t\t\tfloat shellPassthrough;\n\
\t\t\t\tfloat shellPassthroughOnPenetration;\n\
\t\t\t\tfloat num13;\n\
\t\t\t\tif (isPassthrough)\n\
\t\t\t\t{{\n\
\t\t\t\t\tshellPassthrough = 1f;\n\
\t\t\t\t\tshellPassthroughOnPenetration = 1f;\n\
\t\t\t\t\tnum13 = passthroughStaggerStrength;\n\
\t\t\t\t}}\n\
\t\t\t\telse\n\
\t\t\t\t{{\n\
\t\t\t\t\tshellPassthrough = shellDamagePassthrough;\n\
\t\t\t\t\tshellPassthroughOnPenetration = shellDamagePassthroughOnPenetration;\n\
\t\t\t\t\tnum13 = shellStaggerStrength;\n\
\t\t\t\t}}\n\
\t\t\t\tHitSummary hit2 = hit; {TAG}: memcpy(frame, hit, 0x48)\n"
    );
    tree.set(P, format!("{}{}{}", &s[..i], new_text, &s[j..]));
    Ok((0,
        "213: SosigLink.TakeHitDamage link stats and hit argument".into(),
    ))
}
