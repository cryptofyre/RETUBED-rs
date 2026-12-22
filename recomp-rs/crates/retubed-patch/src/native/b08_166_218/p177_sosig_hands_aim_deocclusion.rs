use crate::lib_helpers::replace_once;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::Result;

const P: &str = "Footlong/Footlong/SosigHands.cs";
const TAG: &str = "// REPAIRED (port/REPAIRS.md #177)";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let Some(s) = tree.get(P) else {
        return Ok((0, "177: Footlong not in this tree".into()));
    };
    let mut s = s.to_string();
    if s.contains(TAG) {
        return Ok((0, "177: already applied".into()));
    }

    s = replace_once(
        &s,
        "A1:633:13:0:376:0aad5ed3e216a730:691323e4c64e3760d5857db2:5f2f0c86119be59b627abe53",
        &format!(
            "\t\t\t\tcase Posture.HipFire:\n\
\t\t\t\t\tEvaluateDeocclusion(ref hipFireDeocclusionScan, hipFireDeocclusionOffsets, ref pos, ref rot); {TAG}: ref this+0x74, not a copy\n\
\t\t\t\t\tbreak;\n\
\t\t\t\tcase Posture.Aimed:\n\
\t\t\t\t\tEvaluateDeocclusion(ref aimingDeocclusionScan, aimingDeocclusionOffsets, ref pos, ref rot); {TAG}: ref this+0xA4, not a copy\n\
\t\t\t\t\tbreak;\n"
        ),
        "177: de-occlusion calls",
    )?;

    s = replace_once(
        &s,
        "A1:725:22:0:1012:321730f5591263c1:f2ad612cb3c85de36a950433:29f3c9aa61a91fdd28d757ad",
        &format!(
            "\t\t\t\t\t\t\tVector3 aimVector; {TAG}: the vector at [x20] that the inlined get_normalized (0x4D41994) reads\n\
\t\t\t\t\t\t\tif ((bool)Holding.Gun)\n\
\t\t\t\t\t\t\t{{\n\
\t\t\t\t\t\t\t\tVector3 position = Holding.Gun.Muzzle.position;\n\
\t\t\t\t\t\t\t\tVector3 aimTarget = hands.GetAimTarget();\n\
\t\t\t\t\t\t\t\tfloat muzzleVelocity = Holding.Gun.MuzzleVelocity;\n\
\t\t\t\t\t\t\t\tVector3 gravity = Physics.gravity;\n\
\t\t\t\t\t\t\t\tMath.GetTrajectoryWithSpeed(position, aimTarget, muzzleVelocity, gravity, out trajectory);\n\
\t\t\t\t\t\t\t\taimVector = trajectory; {TAG}: x20 = &trajectory (sp+0xC0)\n\
\t\t\t\t\t\t\t}}\n\
\t\t\t\t\t\t\telse\n\
\t\t\t\t\t\t\t{{\n\
\t\t\t\t\t\t\t\tVector3 aimTarget2 = hands.GetAimTarget();\n\
\t\t\t\t\t\t\t\tVector3 position2 = Holding.transform.position;\n\
\t\t\t\t\t\t\t\taimVector = new Vector3(aimTarget2.x - position2.x, aimTarget2.y - position2.y, aimTarget2.z - position2.z); {TAG}: x20 = sp+0xB0, three fsub\n\
\t\t\t\t\t\t\t}}\n\
\t\t\t\t\t\t\tVector3 normalized = aimVector.normalized; {TAG}\n"
        ),
        "177: aim vector",
    )?;

    s = replace_once(
        &s,
        "A1:1011:2:0:67:5e98d054b3e9fd47:0f8907b245cef706921d8a0d:0b423471b4a722ed03da3599",
        &format!(
            "\t\t\t\t\treference__unset.position = Vector3.zero; {TAG}: no index -> Vector3.zero (statics of slot 0xA5C3628), y and z read below\n\
\t\t\t\t\treference = ref reference__unset; {TAG}\n"
        ),
        "177: de-occlusion zero offset",
    )?;

    tree.set(P, s);
    Ok((0,
        "177: SosigHands.Hand de-occlusion state, aim vector, zero offset".into(),
    ))
}
