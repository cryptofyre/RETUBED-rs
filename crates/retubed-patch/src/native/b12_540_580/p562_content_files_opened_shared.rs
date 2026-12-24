use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Result};
use regex::{Captures, Regex};

const N: &str = "562";
const TAG: &str = "// REPAIRED (port/REPAIRS.md #562)";
const REL: &str = "Footlong.Content.System/Footlong/Content/PackedFile.cs";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let Some(orig) = tree.get(REL) else {
        return Ok((0, format!("{N}: {REL} not in this tree - skipped")));
    };
    if orig.contains(TAG) {
        return Ok((0, format!("{N}: {REL} already repaired")));
    }

    let re_open = Regex::new(r"new FileStream\((?P<name>[A-Za-z_]\w*), FileMode\.Open\)")?;
    let count = re_open.find_iter(orig).count();
    let shared_count = orig
        .matches("FileMode.Open, FileAccess.Read, FileShare.Read")
        .count();
    if count == 0 && shared_count >= 2 {
        return Ok((
            0,
            format!("{N}: {REL} already opens files with FileAccess.Read, FileShare.Read (upstream v200609+ / #025)"),
        ));
    }
    if count == 0 || count > 2 {
        bail!("{N}: {REL}: expected 1 or 2 opens by mode alone, found {count}");
    }

    let lines: Vec<String> = orig
        .split('\n')
        .map(|ln| {
            if re_open.is_match(ln) {
                let replaced = re_open.replace_all(ln, |c: &Captures<'_>| {
                    format!(
                        "new FileStream({}, FileMode.Open, FileAccess.Read, FileShare.Read)",
                        c.name("name").unwrap().as_str()
                    )
                });
                format!("{replaced} {TAG}: read access, other readers allowed")
            } else {
                ln.to_string()
            }
        })
        .collect();

    tree.set(REL.to_string(), lines.join("\n"));
    Ok((
        0,
        format!("{N}: content files are opened for reading, shared: PackedFile.cs (2 opens)"),
    ))
}
