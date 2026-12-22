use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Result};

const TAG: &str = "/* REPAIRED (port/REPAIRS.md #392): stack guard re-load = saved guard */";
const LOAD: &str = "__Rewind.Opaque<long>(\"__load8((__undefined() + 40L))\")";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let mut done = 0usize;
    for &(rel, n_expect) in &[
        ("Footlong/Footlong/Ballistics/ProjectileCbHitSend.cs", 9usize),
        ("Footlong/Footlong/TurretBase.cs", 2usize),
    ] {
        let Some(s) = tree.get(rel) else {
            continue;
        };
        if s.contains("REPAIRED (port/REPAIRS.md #392)") {
            continue;
        }
        let n = s.matches(LOAD).count();
        if n != n_expect {
            bail!("392: {rel} canary re-loads x{n} (expected {n_expect})");
        }
        if !s.contains("6004495994766836050L") {
            bail!("392: {rel} has no saved-guard constant");
        }
        let out = s.replace(LOAD, &format!("6004495994766836050L {TAG}"));
        tree.set(rel.to_string(), out);
        done += 1;
    }
    Ok((0, format!("392: stack guard re-loads ({done} file(s))")))
}
