use crate::lib_helpers::replace_once;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::Result;

const P: &str = "Footlong/Footlong/AI/SosigBody.cs";
const TAG: &str = "// REPAIRED (port/REPAIRS.md #218)";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let Some(s) = tree.get(P) else {
        return Ok((0, "218: Footlong not in this tree".into()));
    };
    let mut s = s.to_string();
    if s.contains(TAG) {
        return Ok((0, "218: already applied".into()));
    }

    s = replace_once(
        &s,
        "A1:3052:2:0:129:6b1515fc9aae71d1:e509955c38b3d5d3cc8d28fb:bcd4fcb0d6ed1d40635ca545",
        &format!(
            "\t\t\t\t\t\t\tif (num49 != 2 || !PlayerHasMuscleMeat || (bool)muscleMeatRipCooldown) {TAG}: get_PlayerHasMuscleMeat on this body (0x500E5A0)\n"
        ),
        "218: muscle meat receiver",
    )?;
    s = replace_once(
        &s,
        "A1:3142:2:0:33:cb2398a8db655619:d50cd83492b3a1f3b15b953f:48c7bcf0ff1d39f9535cba91",
        &format!(
            "\t\t\t\t\t\t\t\t\t\t\t\tDamageSource ripSource = i.GetDamageSource(); {TAG}: sret sp+0x220 (0x500E724)\n"
        ),
        "218: GetDamageSource",
    )?;
    s = replace_once(
        &s,
        "A1:3176:3:0:110:fbfe63fae40bac6f:6ee4a4422c36dd8a01eebb0d:8246727bf91e18e8ad9808e9",
        &format!(
            "\t\t\t\t\t\t\t\t\t\t\t\tdamage.amount = 100f;\n\
\t\t\t\t\t\t\t\t\t\t\t\tdamage.source = ripSource; {TAG}: memcpy(damage + 4, source, 0x108) (0x500E7B0)\n"
        ),
        "218: damage source",
    )?;

    tree.set(P, s);
    Ok((0, "218: SosigBody.BodyPhysics muscle-meat rip".into()))
}
