use crate::lib_helpers::resolve_or_literal;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Result};

const TAG: &str = "// REPAIRED (port/REPAIRS.md #501): cmp x8, #0 / csel lt @0x4CB4B58 (signed row test)";
const REL: &str = "Footlong/Footlong/GridStorage.cs";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let Some(s) = tree.get(REL) else {
        return Ok((0, "501: Footlong not in this tree".to_string()));
    };
    if s.contains(TAG) {
        return Ok((0, "501: already applied".to_string()));
    }
    let head = resolve_or_literal(
        s,
        "A1:1142:1:0:113:9b09b4fdd478905c:9b09b4fdd478905cd1ac3d4c:e277aaae9a23db68bd04f09d",
    )?;
    let count = s.matches(&head).count();
    let Some(i) = s.find(&head) else {
        bail!("501: WorldToGrid return anchor x{count}");
    };
    if count != 1 {
        bail!("501: WorldToGrid return anchor x{count}");
    }
    let Some(j_rel) = s[i..].find('\n') else {
        bail!("501: WorldToGrid return line has no newline");
    };
    let j = i + j_rel;
    let line = &s[i..j];
    let tests = line.matches("(num15 >= 0L)").count();
    if tests != 2 {
        bail!("501: expected 2 sign tests on the line, found {tests}");
    }
    let new_line = format!("{} {TAG}", line.replace("(num15 >= 0L)", "((long)num15 >= 0L)"));
    let out = format!("{}{}{}", &s[..i], new_line, &s[j..]);
    tree.set(REL.to_string(), out);
    Ok((
        0,
        "501: GridStorage.WorldToGrid clamps a negative row to 0".to_string(),
    ))
}
