use crate::lib_helpers::replace_once;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::Result;

const P: &str = "Footlong/Footlong/PCG/GeneratedLevel.cs";
const TAG: &str = "// REPAIRED (port/REPAIRS.md #224)";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    if !tree.exists(P) {
        return Ok((0, "224: GeneratedLevel not in the tree".into()));
    }
    let s = tree.get(P).unwrap().to_string();
    if s.contains(TAG) {
        return Ok((0, "224: already applied".into()));
    }

    let out = replace_once(
        &s,
        "A1:176:2:0:96:ad862217c164d61d:d58474403699292ba93d1097:d58474403699292ba93d1097",
        &format!(
            "\t\t\t\t\t\t((IDisposable)this).Dispose(); {TAG}: fault lambda 0x4110228 = the iterator's Dispose (0x4F796D0), inlined\n\t\t\t\t\t\tthrow;"
        ),
        "224: fault handler",
    )?;
    tree.set(P, out);
    Ok((0, "224: GeneratedLevel.GetPropPoints fault handler".into()))
}
