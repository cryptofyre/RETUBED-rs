use crate::lib_helpers::replace_once;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::Result;

const P: &str = "Footlong/Footlong/AI/ThreatSortMap.cs";
const TAG: &str = "// REPAIRED (port/REPAIRS.md #179)";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let Some(s) = tree.get(P) else {
        return Ok((0, "179: Footlong not in this tree".into()));
    };
    let s = s.to_string();
    if s.contains(TAG) {
        return Ok((0, "179: already applied".into()));
    }
    let old = "A1:28:2:0:121:169bcdf8001a52d5:4fb71f7f0d0b1023cc601b21:21e94d0de68df1a0d64f26cc";
    let new_text = format!(
        "\t\t\tif (!entityManager.GetComponentData<CombatTargetableComp>(entity).neutralized) {TAG}: tbnz x0, #32 (bool at offset 4)\n"
    );
    let out = replace_once(&s, old, &new_text, "179: neutralized test")?;
    tree.set(P, out);
    Ok((0, "179: ThreatSortMap.Value neutralized test".into()))
}
