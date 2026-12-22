use crate::lib_helpers::resolve_or_literal;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Result};

const P: &str = "Footlong/Footlong/AI/SosigLink.cs";
const TAG: &str = "// REPAIRED (port/REPAIRS.md #217)";

fn sub_line(s: &str, prefix_spec: &str, new_line: &str, what: &str) -> Result<String> {
    let prefix = resolve_or_literal(s, prefix_spec)?;
    let cnt = s.matches(&prefix).count();
    if cnt != 1 {
        bail!("217: {what} x{cnt}");
    }
    let i = s.find(&prefix).unwrap();
    let ls = s[..i].rfind('\n').map_or(0, |p| p + 1);
    let le = s[i..].find('\n').map_or(s.len(), |d| i + d);
    let ind = &s[ls..i];
    Ok(format!("{}{ind}{new_line}{}", &s[..ls], &s[le..]))
}

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let Some(s) = tree.get(P) else {
        return Ok((0, "217: Footlong not in this tree".into()));
    };
    let mut s = s.to_string();
    if s.contains(TAG) {
        return Ok((0, "217: already applied".into()));
    }

    s = sub_line(
        &s,
        "A1:1544:1:23:40:190e09c373cee18c:190e09c373cee18c6478593f:a4eb90377283c40a97f94d68",
        &format!(
            "playingCutStartSound.SetParameterByName(\"Stop_Allow_Fadeout\", 1f); {TAG}: IPlayingSound slot 5 via 0x4112F3C"
        ),
        "fade-out",
    )?;
    s = sub_line(
        &s,
        "A1:1555:1:24:67:394495d3c1990018:394495d3c199001842aa3b5b:405cf47059dc74919d5bc997",
        &format!("array[0] = tuple; {TAG}: element store 0x4112F18, i = 0"),
        "array[0]",
    )?;
    s = sub_line(
        &s,
        "A1:1558:1:24:49:250070b31e617002:250070b31e6170028c96a9d5:d6dd1216d879a6114c30b83f",
        &format!("array[1] = tuple2; {TAG}: element store 0x4112F18, i = 1"),
        "array[1]",
    )?;

    tree.set(P, s);
    Ok((0, "217: SosigLink.EndCut sound parameters".into()))
}
