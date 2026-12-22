use crate::lib_helpers::replace_once;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::Result;

const P: &str = "Footlong/Footlong/RetractableLever.cs";
const TAG: &str = "// REPAIRED (port/REPAIRS.md #171)";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let Some(s) = tree.get(P) else {
        return Ok((0, "171: Footlong not in this tree".into()));
    };
    let s = s.to_string();
    if s.contains(TAG) {
        return Ok((0, "171: already applied".into()));
    }
    let old = "A1:93:7:0:384:b5ebf9be346afd92:ba5ff19501e2ee637429d142:6b518d13d27762f243ca9f96";
    let new_text = format!(
        "\t\t\t\tevt = ((!flag3) ? extendSound : retractSound); {TAG}: csel 0x44 / 0x54 on `retracted`, 16 bytes\n"
    );
    let out = replace_once(&s, old, &new_text, "171: sound select")?;
    tree.set(P, out);
    Ok((0, "171: RetractableLever.Update extend / retract sound".into()))
}
