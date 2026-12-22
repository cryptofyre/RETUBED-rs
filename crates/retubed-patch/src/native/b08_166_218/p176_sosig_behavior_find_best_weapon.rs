use crate::lib_helpers::replace_once;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::Result;

const P: &str = "Footlong/Footlong/AI/SosigBehavior.cs";
const TAG: &str = "// REPAIRED (port/REPAIRS.md #176)";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let Some(s) = tree.get(P) else {
        return Ok((0, "176: Footlong not in this tree".into()));
    };
    let s = s.to_string();
    if s.contains(TAG) {
        return Ok((0, "176: already applied".into()));
    }
    let old = "A1:232:2:0:98:cbd24a580c738c74:3f31834b621e17f05f9c5ae1:792bc3efe38eef6084004f3f";
    let new_text = format!(
        "\t\t\t\t\t\t\tfloat num3 = WeaponPriority(weapon, context2); {TAG}: the chooser itself (x20)\n"
    );
    let out = replace_once(&s, old, &new_text, "176: receiver")?;
    tree.set(P, out);
    Ok((0,
        "176: SosigBehavior.WeaponChooser.FindBestWeapon WeaponPriority receiver".into(),
    ))
}
