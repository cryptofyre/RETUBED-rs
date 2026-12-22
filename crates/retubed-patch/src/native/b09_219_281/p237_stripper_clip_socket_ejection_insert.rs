use crate::lib_helpers::{replace_once, resolve_or_literal};
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::Result;

const P: &str = "Footlong/Footlong/StripperClipSocket.cs";
const TAG: &str = "// REPAIRED (port/REPAIRS.md #237)";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    if !tree.exists(P) {
        return Ok((0, "237: Footlong not in this tree".into()));
    }
    let mut s = tree.get(P).unwrap().to_string();
    if s.contains(TAG) {
        return Ok((0, "237: already applied".into()));
    }

    let eff_needle = resolve_or_literal(
        &s,
        "A1:725:1:0:42:5d2b63c9fe7034fb:5d2b63c9fe7034fb833d33d1:0c9d42d033dcbf2c3b3ca055",
    )?;
    let i = s
        .find(&eff_needle)
        .ok_or_else(|| anyhow::anyhow!("237: ejection Min effect not found"))?;
    let nl = s[i..]
        .find('\n')
        .ok_or_else(|| anyhow::anyhow!("237: ejection Min newline not found"))?;
    let j = i + nl + 1;
    s = format!("{}{}", &s[..i], &s[j..]);

    s = replace_once(
        &s,
        "A1:726:2:0:91:134d2e9277b8aad7:e1bad962cb266997b5712cc0:d9d2193b472ab4a735ca6c97",
        &format!(
            "\t\t\t\t\t\t_clipVelNrm = System.Math.Min((num16 - clipPosNrm2) / dt, _clipVelNrm); {TAG}: 0x4EAA8B4 -> System.Math.Min(float, float)\n"
        ),
        "237: ejection Min result",
    )?;
    s = replace_once(
        &s,
        "A1:662:2:0:113:5abadf7f66040bb2:a3a20fbca0665f66e4fb2d52:506fbf2850d733568679279b",
        "",
        "237: ejection note",
    )?;

    let loop_needle = resolve_or_literal(
        &s,
        "A1:958:18:0:340:38e93e6bb43cee91:e7b52c1f727641fa37a9b8ac:8f4452514c046092232e3583",
    )?;
    let i = s
        .find(&loop_needle)
        .ok_or_else(|| anyhow::anyhow!("237: trigger foreach not found"))?;
    let end_needle = resolve_or_literal(
        &s,
        "A1:975:1:3:36:7026585add38a57c:7026585add38a57c850abd11:385765d8142b45cd1ca80e42",
    )?;
    let j = s[i..]
        .find(&end_needle)
        .map(|off| i + off)
        .ok_or_else(|| anyhow::anyhow!("237: trigger foreach end not found"))?;
    let j = j + s[j..]
        .find('\n')
        .ok_or_else(|| anyhow::anyhow!("237: trigger foreach end newline not found"))?
        + 1;
    let new_loop = format!(
        "\t\t\tforeach (StripperClipSocketTrigger trigger in triggers) {TAG}: foreach; the finally (0x410D028) is Enumerator.Dispose + rethrow\n\
\t\t\t{{\n\
\t\t\t\ttrigger.HoveringClips.Clear();\n\
\t\t\t}}\n"
    );
    s = format!("{}{}{}", &s[..i], new_loop, &s[j..]);

    s = replace_once(
        &s,
        "A1:823:2:0:259:3c1583909a0ab58c:3048095c6d104b8644af0084:6dd499d2e87b17d7e71c1942",
        "",
        "237: TryInsertClip note",
    )?;

    tree.set(P, s);
    Ok((0,
        "237: StripperClipSocket ejection velocity Min, TryInsertClip trigger foreach".into(),
    ))
}
