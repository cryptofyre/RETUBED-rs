use crate::lib_helpers::replace_once;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::Result;

const P: &str = "Footlong/Footlong/OpticAnimatedComponent.cs";
const TAG: &str = "// REPAIRED (port/REPAIRS.md #239)";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    if !tree.exists(P) {
        return Ok((0, "239: Footlong not in this tree".into()));
    }
    let mut s = tree.get(P).unwrap().to_string();
    if s.contains(TAG) {
        return Ok((0, "239: already applied".into()));
    }

    s = replace_once(
        &s,
        "A1:292:2:0:152:a67424ea3207cd02:451445a077d7a5277130a8df:81709bba984b3d4fe02a2745",
        &format!(
            "\t\t\tComponentPosition noTargetPosition = default; {TAG}: no target -> Vector3.zero (statics of slot 0xA5C3628, offset 0)\n\
\t\t\tnoTargetPosition.Position = Vector3.zero; {TAG}\n\
\t\t\tref ComponentPosition reference = ref targetIndex < 0 ? ref noTargetPosition : ref _positions[targetIndex]; {TAG}\n"
        ),
        "239: statics reference",
    )?;
    s = replace_once(
        &s,
        "A1:283:2:0:105:746adbb521f63d84:4b2992a884985e9423b33943:1b2938ce117236e57cdafeeb",
        "",
        "239: note",
    )?;

    tree.set(P, s);
    Ok((0,
        "239: OpticAnimatedComponent.UpdatePosition zero offset".into(),
    ))
}
