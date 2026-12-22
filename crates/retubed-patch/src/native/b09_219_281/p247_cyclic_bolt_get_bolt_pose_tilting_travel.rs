use crate::lib_helpers::replace_once;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::Result;

const P: &str = "Footlong/Footlong/FirearmModules/CyclicBolt.cs";
const TAG: &str = "// REPAIRED (port/REPAIRS.md #247)";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    if !tree.exists(P) {
        return Ok((0, "247: Footlong not in this tree".into()));
    }
    let s = tree.get(P).unwrap().to_string();
    if s.contains(TAG) {
        return Ok((0, "247: already applied".into()));
    }

    let out = replace_once(
        &s,
        "A1:5537:3:0:117:2ea3ca84915ed17c:96103ece4b6c77017b133a9c:c94ddf3e46abf9977664f6ff",
        &format!(
            "\t\t\t\t\tfloat num16 = boltUnlockRotation;\n\
\t\t\t\t\tnum = num2 * num6; {TAG}: z travel on the tilting branch too (fmul s9, s0, s1 at 0x4EE2368)\n\
\t\t\t\t\teuler = new Vector3(num15 * num16 * ((float)System.Math.PI / 180f), 0f);\n"
        ),
        "247: tilting branch",
    )?;
    tree.set(P, out);
    Ok((0,
        "247: CyclicBolt.GetBoltPose tilting bolt travel".into(),
    ))
}
