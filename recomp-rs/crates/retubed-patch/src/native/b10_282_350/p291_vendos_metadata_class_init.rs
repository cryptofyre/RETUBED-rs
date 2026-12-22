use crate::lib_helpers::{replace_exact, replace_once};
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::Result;

const P: &str = "Footlong/Footlong/VendOS/Extensions.cs";
const TAG: &str = "// REPAIRED (port/REPAIRS.md #291)";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let Some(orig) = tree.get(P) else {
        return Ok((0, "291: Footlong not in this tree".into()));
    };
    if orig.contains(TAG) {
        return Ok((0, "291: already applied".into()));
    }
    let mut s = replace_exact(
        orig,
        "if (__Rewind.Opaque<int>(\"__undefined()\") == 0)",
        &format!(
            "if (true) {TAG}: klass+0xE4 class-init test (both arms read the same static array)"
        ),
        4,
        "291: class-init tests",
    )?;
    s = replace_once(
        &s,
        "\t\t\t__Rewind.Note(\"1 part(s) of this method were not recovered: native operation left in the code (undefined)\");\n\
\t\t\tint num = 0;\n",
        "\t\t\tint num = 0;\n",
        "291: note",
    )?;
    tree.set(P, s);
    Ok((0, "291: Extensions.GetMetadata class-init tests".into()))
}
