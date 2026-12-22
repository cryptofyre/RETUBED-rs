use crate::lib_helpers::regex_replace_once_literal;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{anyhow, Context, Result};

const TAG: &str = "/* REPAIRED (port/REPAIRS.md #118): rodata table */";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let p = tree
        .find_by_filename("DoorSlidingPhysical.cs")
        .ok_or_else(|| anyhow!("118: DoorSlidingPhysical.cs not found in tree"))?;
    let s = tree
        .get(&p)
        .with_context(|| format!("118: missing {p}"))?
        .to_string();
    if s.contains(TAG) {
        return Ok((0, "118: already applied".to_string()));
    }

    let pat = r#"BitConverter\.Int32BitsToSingle\(__Rewind\.Opaque<int>\("__load4\(\(\(conv\.u8\(!\(this\.targetOpen\)\) << 2\) \+ \d+L\)\)"\)\)"#;
    let repl = format!("(targetOpen ? 0.00625f : 0.0001f) {TAG}");
    let s = regex_replace_once_literal(&s, pat, &repl, "118: DoorSlidingPhysical")?;
    tree.set(p, s);
    Ok((0, "118: DoorSlidingPhysical arrival tolerance".to_string()))
}
