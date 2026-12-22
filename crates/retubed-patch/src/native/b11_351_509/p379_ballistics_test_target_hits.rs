use crate::lib_helpers::replace_exact;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::Result;

const TAG: &str = "// REPAIRED (port/REPAIRS.md #379)";
const P: &str = "Footlong/Footlong/BallisticsTestTarget.cs";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let Some(s) = tree.get(P) else {
        return Ok((0, "379: Footlong not in this tree".to_string()));
    };
    if s.contains(TAG) {
        return Ok((0, "379: already applied".to_string()));
    }
    let old = "__Rewind.Effect(\"__Memcpy(__frame(), (*hit.Hits.m_Buffer + m0), 120L)\");";
    let new = format!("hit2 = hit.Hits[(int)(num2 / 120uL)]; {TAG}: memcpy(frame, Hits.m_Buffer + offset, 0x78)");
    let out = replace_exact(s, old, &new, 2, "379: expected the two event copies")?;
    tree.set(P.to_string(), out);
    Ok((
        0,
        "379: BallisticsTestTarget OnHit / OnExit copy each event".to_string(),
    ))
}
