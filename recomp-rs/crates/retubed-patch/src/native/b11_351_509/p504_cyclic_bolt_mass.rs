use crate::lib_helpers::replace_once;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::Result;

const TAG: &str = "// REPAIRED (port/REPAIRS.md #504)";
const REL: &str = "Footlong/Footlong/FirearmModules/CyclicBoltHandle.cs";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let Some(s) = tree.get(REL) else {
        return Ok((0, "504: Footlong not in this tree".to_string()));
    };
    if s.contains(TAG) {
        return Ok((0, "504: already applied".to_string()));
    }
    let a_old = "A1:2117:4:0:158:c6572f2c42160163:6b3235c4fb6d0f03b554a140:338637d718cec572c2fb127b";
    let a_new = format!(
        "\t\t\tfloat compoundItemMassKg = firearm.virtualRigidbody.CompoundItemMassKg;\n\
\t\t\tFirearmBase firearmBase = firearm;\n\
\t\t\tnum = firearmBase.GetCyclicBolt(boltIndex).MassKg; {TAG}: get_MassKg @0x4F0640C on every path\n\
\t\t\tQuaternion rotation = transform.rotation;\n"
    );
    let b_old = "A1:2146:4:0:83:73fedc282c2d1912:164273706e0a2b506337f44c:257fc4e54e00cadf48e05fef";
    let b_new = format!(
        "\t\t\tif (inertialMoving)\n\
\t\t\t{{\n\
\t\t\t\t{TAG}: the mass is read above (q3 at the join 0x4F065CC on both paths)\n"
    );
    let s = replace_once(s, a_old, &a_new, "504: mass read anchor")?;
    let out = replace_once(&s, b_old, &b_new, "504: inertialMoving branch anchor")?;
    tree.set(REL.to_string(), out);
    Ok((
        0,
        "504: CyclicBoltHandle.BoltInertialCycle reads the bolt mass on every path".to_string(),
    ))
}
