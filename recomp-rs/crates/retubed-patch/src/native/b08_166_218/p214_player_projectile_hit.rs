use crate::lib_helpers::replace_once;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::Result;

const P: &str = "Footlong/Footlong/Player.cs";
const TAG: &str = "// REPAIRED (port/REPAIRS.md #214)";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let Some(s) = tree.get(P) else {
        return Ok((0, "214: Footlong not in this tree".into()));
    };
    let mut s = s.to_string();
    if s.contains(TAG) {
        return Ok((0, "214: already applied".into()));
    }

    s = replace_once(
        &s,
        "A1:3513:4:0:129:7ca08e4e6c5446ee:530ed70992c101c40c30ebf7:d369bb1265d316f38a61d10e",
        &format!(
            "\t\t\tHitSummary hit = hs;\n\
\t\t\tDamageSummary hitDamageSummary = DamageCalculator.HitToDamageSummary(hit); {TAG}: sret sp+0x2E8, its 0x13C bytes after amount kept\n"
        ),
        "214: summary",
    )?;
    s = replace_once(
        &s,
        "A1:3578:3:0:87:d54477f55627464f:c607bdf429763e5a361e2b75:c441d6d84a4f628585f59b44",
        &format!(
            "\t\t\t\tdamage = hitDamageSummary; {TAG}: memcpy(damage + 4, kept, 0x13C)\n\
\t\t\t\tdamage.amount = num9;\n"
        ),
        "214: damage copy",
    )?;
    s = replace_once(
        &s,
        "A1:4606:2:0:72:fc578c0969e85f17:b661a1b9174e6665f2279ee7:717f8b09a2613d515cdb8b07",
        &format!("\t\t\t\t\tAddStatusEffectVfx(statusEffect); {TAG}: tail call b 0x4D115C0 on this player\n"),
        "214: AddStatusEffectVfx",
    )?;

    tree.set(P, s);
    Ok((0,
        "214: Player.ProjectileHit damage summary, StatusEffectAdded call".into(),
    ))
}
