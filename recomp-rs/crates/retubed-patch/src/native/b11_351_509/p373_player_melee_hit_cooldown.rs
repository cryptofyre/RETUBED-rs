use crate::lib_helpers::resolve_or_literal;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Result};

const TAG: &str = "// REPAIRED (port/REPAIRS.md #373)";
const P: &str = "Footlong/Footlong/Player.cs";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let Some(s) = tree.get(P) else {
        return Ok((0, "373: Footlong not in this tree".to_string()));
    };
    if s.contains(TAG) {
        return Ok((0, "373: already applied".to_string()));
    }
    let mh = resolve_or_literal(
        s,
        "A1:3733:1:2:86:cca5654078eac2ec:cca5654078eac2ec9cf8f368:c24d17c44e00d02446afa7a5",
    )?;
    let Some(i) = s.find(&mh) else {
        bail!("373: MeleeHit not found");
    };
    let Some(end_rel) = s[i..].find("\n\t\t}\n") else {
        bail!("373: the IL_041f declaration is not there");
    };
    let end = i + end_rel;

    let decl = "\t\t\tBoolTimer reference__unset = default;\n\
\t\t\tref BoolTimer reference = ref reference__unset; // REPAIRED (port/REPAIRS.md #040)\n";
    let Some(j_rel) = s[i..].find(decl) else {
        bail!("373: the IL_041f declaration is not there");
    };
    let j = i + j_rel;
    if j > end || !s[i..j].contains("IL_041f:") {
        bail!("373: the IL_041f declaration is not there");
    }
    let s = format!("{}{}", &s[..j], &s[j + decl.len()..]);

    let head = "\t\t\tEventReference evt = default;\n";
    let Some(k_rel) = s[i..].find(head) else {
        bail!("373: method head not as expected");
    };
    let k = i + k_rel;
    if k > i + 400 {
        bail!("373: method head not as expected");
    }
    let k = k + head.len();
    let out = format!(
        "{}\t\t\tBoolTimer reference__unset = default;\n\
\t\t\tref BoolTimer reference = ref reference__unset; {TAG}: declared once, before the jumps to IL_041f\n{}",
        &s[..k],
        &s[k..]
    );
    tree.set(P.to_string(), out);
    Ok((
        0,
        "373: Player.MeleeHit sets the selected hurt-sound timer".to_string(),
    ))
}
