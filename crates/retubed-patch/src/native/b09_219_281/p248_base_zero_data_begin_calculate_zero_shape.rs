use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Result};

const P: &str = "Footlong/Footlong/IMenuLinkableObject.cs";
const TAG: &str = "// REPAIRED (port/REPAIRS.md #248)";

fn lines_sub(s: &str, needle: &str, new_text: &str, what: &str) -> Result<String> {
    let nl: Vec<&str> = needle.split('\n').collect();
    let nw: Vec<&str> = if new_text.is_empty() {
        Vec::new()
    } else {
        new_text.split('\n').collect()
    };
    let mut lines: Vec<String> = s.split('\n').map(str::to_string).collect();
    let max_k = lines.len().saturating_sub(nl.len());
    let mut hits = Vec::new();
    for k in 0..=max_k {
        if lines.len() >= nl.len()
            && nl
                .iter()
                .enumerate()
                .all(|(m, target)| lines[k + m].trim() == *target)
        {
            hits.push(k);
        }
    }
    if hits.len() != 1 {
        bail!("248: {what} x{}", hits.len());
    }
    let k = hits[0];
    let ind_len = lines[k].len() - lines[k].trim_start().len();
    let ind = lines[k][..ind_len].to_string();
    let repl: Vec<String> = nw.into_iter().map(|x| format!("{ind}{x}")).collect();
    lines.splice(k..k + nl.len(), repl);
    Ok(lines.join("\n"))
}

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    if !tree.exists(P) {
        return Ok((0, "248: Footlong not in this tree".into()));
    }
    let mut s = tree.get(P).unwrap().to_string();
    if s.contains(TAG) {
        return Ok((0, "248: already applied".into()));
    }

    s = lines_sub(
        &s,
        "_ = property.ProjectileDef.Shape;",
        &format!(
            "projectileShape = property.ProjectileDef.Shape; {TAG}: memcpy(sp+0xC0, ProjectileDef + 0x50, 0x74), was discarded"
        ),
        "shape",
    )?;
    s = lines_sub(
        &s,
        "Vector3 down2 = Vector3.down;\nlong num70 = __Rewind.Opaque<long>(\"__frame()\");",
        "Vector3 down2 = Vector3.down;",
        "staging copy 1",
    )?;
    s = lines_sub(
        &s,
        "long num70 = __Rewind.Opaque<long>(\"__frame()\");\ny3 = num67;",
        "y3 = num67;",
        "staging copy 2",
    )?;
    s = lines_sub(
        &s,
        "__Rewind.Effect(\"__Memcpy(__frame(), m134, 116L)\");",
        "",
        "memcpy effect",
    )?;
    s = lines_sub(
        &s,
        "__Rewind.Note(\"4 part(s) of this method were not recovered: Frame value used as data (%8257 Add); Frame value used as data (%8562 Add); runtime helper Memcpy not translated; Frame value used as data (%8701 Add)\");",
        "",
        "note",
    )?;

    tree.set(P, s);
    Ok((0,
        "248: BaseZeroData.BeginCalculateZero projectile shape".into(),
    ))
}
