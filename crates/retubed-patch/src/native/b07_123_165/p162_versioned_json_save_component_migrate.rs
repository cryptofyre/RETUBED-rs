use crate::lib_helpers::replace_once;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{Context, Result};
use regex::{NoExpand, Regex};

const P: &str = "Footlong.Save/Footlong/Save/VersionedJsonSaveComponent.cs";
const TAG: &str = "// REPAIRED (port/REPAIRS.md #162)";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    if !tree.exists(P) {
        return Ok((0, "162: Footlong.Save not in tree".to_string()));
    }
    let s = tree
        .get(P)
        .with_context(|| format!("162: missing {P}"))?
        .to_string();
    if s.contains(TAG) {
        return Ok((0, "162: already applied".to_string()));
    }
    let s = replace_once(
        &s,
        "A1:107:13:0:472:f54aad4cd75509f7:289f59629fed7869514e1227:125435d345767521bc3f2f00",
        &format!(
            "\t\t\t\t\t\tdata.Data = current.Delegate?.Invoke(data.Data); {TAG}: the inlined MigrateDelegate.Invoke; null for a null delegate\n"
        ),
        "162: migration call",
    )?;
    let re_note = Regex::new(
        r#"\n\t+__Rewind\.Note\("7 part\(s\) of this method were not recovered: load: address without a typed base; a reference used as a number; indirect call through Val"\);"#,
    )?;
    let s = re_note.replace_all(&s, NoExpand("")).into_owned();
    let re_left = Regex::new(r"__Rewind\.(?:Opaque|Effect|Reference)")?;
    let left = re_left.find_iter(&s).count();
    tree.set(P, s);

    Ok((
        0,
        format!(
            "162: VersionedJsonSaveComponent.MigrateForward delegate call; placeholders left: {left}"
        ),
    ))
}
