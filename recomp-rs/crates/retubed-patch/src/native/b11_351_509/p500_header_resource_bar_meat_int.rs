use crate::lib_helpers::replace_once;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::Result;

const TAG: &str = "// REPAIRED (port/REPAIRS.md #500): cmp w8, w20 (32-bit Meat) @0x4F51388";
const REL: &str = "Footlong/Footlong/VendOS/Header/HeaderResourceBar.cs";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let Some(s) = tree.get(REL) else {
        return Ok((0, "500: Footlong not in this tree".to_string()));
    };
    if s.contains(TAG) {
        return Ok((0, "500: already applied".to_string()));
    }
    let old = "A1:52:2:0:29:f4c92fdefe7c2067:9f23b3e9f841c2f3fd30e5a0:347807638430a91d64e0ff9a";
    let new = format!("\t\t\tif (_previousMeat != (int)num) {TAG}\n");
    let out = replace_once(s, old, &new, "500: HeaderResourceBar.Update anchor")?;
    tree.set(REL.to_string(), out);
    Ok((
        0,
        "500: HeaderResourceBar.Update compares the 32-bit Meat amount".to_string(),
    ))
}
