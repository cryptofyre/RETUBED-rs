use crate::lib_helpers::{replace_once, resolve_or_literal};
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Result};

const TAG: &str = "// REPAIRED (port/REPAIRS.md #430)";
const P: &str = "Footlong/Footlong/AI/SosigLink.cs";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let Some(s) = tree.get(P) else {
        return Ok((0, "430: Footlong not in this tree".to_string()));
    };
    if s.contains(TAG) {
        return Ok((0, "430: already applied".to_string()));
    }
    let old = "A1:1404:4:0:93:412b9e53c2b972d8:0878b3904f3cf2ee699d2392:a66e53581c8d4081954fe29e";
    let needle = resolve_or_literal(s, old)?;
    let count = s.matches(&needle).count();
    if count != 1 {
        bail!("430: anchor x{count} (SosigLink.StartCut blade sound)");
    }
    let a_needle = resolve_or_literal(
        s,
        "A1:1190:1:2:40:f759136679b6769a:f759136679b6769ae493773a:c15a97ebdbc170bc9664386c",
    )?;
    let b_needle = resolve_or_literal(
        s,
        "A1:1440:1:2:38:5f74b76a1c8fd6a6:5f74b76a1c8fd6a6200a8b3d:b0c8016864db7ff050579f3e",
    )?;
    let (Some(a), Some(pos), Some(b)) = (s.find(&a_needle), s.find(&needle), s.find(&b_needle)) else {
        bail!("430: anchor is not inside SosigLink.StartCut");
    };
    if !(a < pos && pos < b) {
        bail!("430: anchor is not inside SosigLink.StartCut");
    }
    let new = format!(
        "\t\t\t\tint data6 = reference.Guid.Data1;\n\
\t\t\t\tint data7 = reference.Guid.Data2;\n\
\t\t\t\tnum2 = (long)((uint)data | ((ulong)(uint)reference.Guid.Data4 << 32)); {TAG}: was Data3 alone, sign-extended (Data4 lost)\n"
    );
    let out = replace_once(s, old, &new, "430: SosigLink.StartCut blade sound")?;
    tree.set(P.to_string(), out);
    Ok((
        0,
        "430: SosigLink.StartCut blade stab/slash sound - whole GUID".to_string(),
    ))
}
