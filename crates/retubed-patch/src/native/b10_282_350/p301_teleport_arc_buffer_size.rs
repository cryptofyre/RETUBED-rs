use crate::lib_helpers::replace_once;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::Result;

const P: &str = "Footlong/Footlong/TeleportArc.cs";
const TAG: &str = "// REPAIRED (port/REPAIRS.md #301)";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let Some(orig) = tree.get(P) else {
        return Ok((0, "301: no Footlong in the tree - nothing to do".into()));
    };
    if orig.contains(TAG) {
        return Ok((0, "301: already applied".into()));
    }
    let s = replace_once(
        orig,
        "A1:710:6:0:147:05ada9fd770df453:a3737138addd0a1d6e350a22:a3737138addd0a1d6e350a22",
        &format!(
            "\t\t\t\tVector3[] array = subdivisionBuffer;\n\
\t\t\t\tint num3 = num2 << 1;\n\
\t\t\t\tnum = num3 + -1; {TAG}: 2n - 1 on the null-buffer path too (0x4CEE510)\n\
\t\t\t\tif (array != null)\n\
\t\t\t\t{{\n\
\t\t\t\t\tif (num == array.Length)"
        ),
        "301: Subdivide buffer-size block",
    )?;
    tree.set(P, s);
    Ok((0,
        "301: TeleportArc.Subdivide - buffer length 2n - 1 on the first call".into(),
    ))
}
