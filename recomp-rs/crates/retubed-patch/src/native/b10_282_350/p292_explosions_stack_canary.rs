use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Result};

const TAG_CHECK: &str = "REPAIRED (port/REPAIRS.md #292)";
const TAG: &str = "/* REPAIRED (port/REPAIRS.md #292): stack guard re-load = saved guard */";
const LOAD: &str = "__Rewind.Opaque<long>(\"__load8((__undefined() + 40L))\")";

const FILES: &[(&str, usize)] = &[
    ("Footlong/Footlong/ForceExplosion.cs", 7),
    ("Footlong/Footlong/FragExplosion.cs", 2),
    ("Footlong/Footlong/GravSinkExplosion.cs", 14),
    (
        "Footlong/KinematicCharacterController/KinematicCharacterMotor.cs",
        3,
    ),
    ("Footlong/Footlong/ObjectImpacts.cs", 10),
    ("Footlong/Footlong/FacilityScoreboard.cs", 3),
    ("Footlong/Footlong/SimpleDestructible.cs", 1),
];

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let mut msgs = Vec::new();
    let repl = format!("6004495994766836050L {TAG}");

    for &(p, n_expect) in FILES {
        let Some(orig) = tree.get(p) else {
            msgs.push(format!("292: {p} not in this tree"));
            continue;
        };
        if orig.contains(TAG_CHECK) {
            msgs.push(format!("292: {p} already applied"));
            continue;
        }
        let n = orig.matches(LOAD).count();
        if n != n_expect {
            bail!("292: {p} canary re-loads x{n} (expected {n_expect})");
        }
        let s = orig.replace(LOAD, &repl);
        tree.set(p, s);
        msgs.push(format!("292: {p} {n} canary re-loads"));
    }

    Ok((0, msgs.join("; ")))
}
