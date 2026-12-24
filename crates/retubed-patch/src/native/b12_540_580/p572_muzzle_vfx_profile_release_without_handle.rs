use crate::lib_helpers::block_end;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Result};
use regex::Regex;

const N: &str = "572";
const P: &str = "Footlong.Content.Definitions/Footlong/Content/MuzzleVFXProfile.cs";
const TAG: &str = "// REPAIRED (port/REPAIRS.md #572)";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let Some(orig) = tree.get(P) else {
        return Ok((0, format!("{N}: MuzzleVFXProfile not in this tree - skipped")));
    };
    if orig.contains(TAG) {
        return Ok((0, format!("{N}: already applied")));
    }

    let nl = if orig.contains("\r\n") { "\r\n" } else { "\n" };
    let re_method = Regex::new(r"public void ReleaseVfxPrefab\(\)\s*\{")?;
    let ms: Vec<_> = re_method.find_iter(orig).collect();
    if ms.len() != 1 {
        bail!("{N}: VFXObject.ReleaseVfxPrefab x{}", ms.len());
    }
    let a = ms[0].end() - 1;
    let b = block_end(orig, a)?;
    let body = &orig[a..b];
    if body.contains(".AbandonAndRelease();") {
        return Ok((
            0,
            format!("{N}: VFXObject.ReleaseVfxPrefab calls AbandonAndRelease() (upstream v200609+)"),
        ));
    }

    let re_call = Regex::new(r"(?m)^(?P<i>[ \t]*)(?P<r>[A-Za-z_]\w*)\.Handle\.Release\(\);[ \t]*\r?$")?;
    let calls: Vec<_> = re_call.captures_iter(body).collect();
    if calls.len() != 1 {
        bail!(
            "{N}: expected one Release of a load request's handle, found {}",
            calls.len()
        );
    }
    let c = &calls[0];
    let cm = c.get(0).unwrap();
    let ind = c.name("i").unwrap().as_str();
    let r = c.name("r").unwrap().as_str();

    let re_read = Regex::new(&format!(r"\b{} = _?\w+;", regex::escape(r)))?;
    if !re_read.is_match(&body[..cm.start()]) {
        bail!("{N}: the request is not read from a field before the Release");
    }

    let h = "releaseHandle";
    let re_h = crate::lib_helpers::compile_fancy(&format!(r"(?<![\w.]){h}\b"))?;
    if re_h.is_match(body)? {
        bail!("{N}: {h} already used");
    }

    let end = if cm.end() > cm.start() && body.as_bytes()[cm.end() - 1] == b'\r' {
        cm.end() - 1
    } else {
        cm.end()
    };
    let new = [
        format!("{ind}var {h} = {r} != null ? {r}.Handle : null; {TAG}: no handle yet (its load not finished, or not found): nothing to release, no exception"),
        format!("{ind}if ({h} != null)"),
        format!("{ind}{{"),
        format!("{ind}\t{h}.Release();"),
        format!("{ind}}}"),
    ]
    .join(nl);

    let new_body = format!("{}{}{}", &body[..cm.start()], new, &body[end..]);
    let s = format!("{}{}{}", &orig[..a], new_body, &orig[b..]);
    tree.set(P.to_string(), s);
    Ok((
        0,
        format!("{N}: MuzzleVFXProfile.VFXObject.ReleaseVfxPrefab releases only a handle that exists (a prefab still loading is skipped)"),
    ))
}
