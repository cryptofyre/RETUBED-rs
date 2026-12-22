use crate::lib_helpers::replace_once;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::Result;

const TAG: &str = "// REPAIRED (port/REPAIRS.md #204)";
const P: &str = "Footlong/Footlong/Challenge/ChallengeSelection/ChallengeSelectionButton.cs";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let Some(s) = tree.get(P) else {
        return Ok((0, "204: ChallengeSelectionButton not in the tree".into()));
    };
    let s = s.to_string();
    if s.contains(TAG) {
        return Ok((0, "204: already applied".into()));
    }
    let old = "A1:38:2:0:162:212a90040cf5629a:6eb83e99a115fa135bb07cf0:6eb83e99a115fa135bb07cf0";
    let new_text = format!(
        "\t\t\t\t\t\tAwaitable.Awaiter awaiter = Awaitable.EndOfFrameAsync().GetAwaiter(); {TAG}: 0x4D024B4 = a copy of EndOfFrameAsync"
    );
    let out = replace_once(&s, old, &new_text, "204: Refresh wait")?;
    tree.set(P, out);
    Ok((0,
        "204: ChallengeSelectionButton.Refresh (EndOfFrameAsync)".into(),
    ))
}
