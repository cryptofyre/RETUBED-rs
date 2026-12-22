use crate::lib_helpers::{replace_once, resolve_or_literal};
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Result};

const TAG: &str = "// REPAIRED (port/REPAIRS.md #440)";
const P: &str = "Footlong/Footlong/GrabPoint.cs";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let Some(s) = tree.get(P) else {
        return Ok((
            0,
            "440: no Footlong in the tree - nothing to do".to_string(),
        ));
    };
    if s.contains(TAG) {
        return Ok((0, "440: already applied".to_string()));
    }

    let call1 = resolve_or_literal(
        s,
        "A1:1720:1:8:42:87c815d7c75d2135:87c815d7c75d213569659e97:7fbcbe2d9d042ff390186e43",
    )?;
    let call2 = "num4 = GetHoldPoseOffset(hand); // REPAIRED (port/REPAIRS.md #069, v200584): the Pose came back through the frame";
    let c1 = s.matches(&call1).count();
    let c2 = s.matches(call2).count();
    let c3 = s.matches("GetHoldPoseOffset(hand)").count();
    if c1 != 1 || c2 != 2 || c3 != 3 {
        bail!("440: call-site anchors x{c1} / x{c2} / GetHoldPoseOffset(hand) x{c3}");
    }

    let s = s.replace(
        &call1,
        &format!("holdPoseOffset2 = GetHoldPoseOffset_69_0(); {TAG}: the local function, bl 0x4C79E00 at 0x4C79924"),
    );
    let s = s.replace(
        call2,
        &format!(
            "num4 = GetHoldPoseOffset_69_0(); {TAG}: the local function (0x4C79E00), not the public GetHoldPoseOffset(hand); the Pose came back through the frame (#069)"
        ),
    );

    let anchor = "\t\t\tstatic void BlendHoldPose(BlendBehaviour blendBehaviour7, ref Pose holdPose, Pose holdPoseToBlendIn)\n";
    let local = format!(
        "\t\t\tPose GetHoldPoseOffset_69_0() {TAG}: <RecursiveBlendPose>g__GetHoldPoseOffset|69_0, 0x4C79E00 (dropped by Rewind's C# writer)\n\
\t\t\t{{ {TAG}\n\
\t\t\t\tHandPose fromPose = (CS_CG__8__locals16.hand != Input.XRHand.Left) ? mainPose.rightHandPose : mainPose.leftHandPose; {TAG}\n\
\t\t\t\tHandPoseAsset toAsset = alternatePoses[CS_CG__8__locals16.poseIndex].poseAsset; {TAG}\n\
\t\t\t\tHandPose toPose = (CS_CG__8__locals16.hand != Input.XRHand.Left) ? toAsset.rightHandPose : toAsset.leftHandPose; {TAG}\n\
\t\t\t\tVector3 fromPalmPosition = fromPose.GetPalmPosition(); {TAG}\n\
\t\t\t\tQuaternion fromPalmRotation = fromPose.GetPalmRotation(); {TAG}\n\
\t\t\t\tVector3 toPalmPosition = toPose.GetPalmPosition(); {TAG}\n\
\t\t\t\tQuaternion toPalmRotation = toPose.GetPalmRotation(); {TAG}\n\
\t\t\t\tQuaternion inverse = Quaternion.Inverse(fromPalmRotation); {TAG}\n\
\t\t\t\treturn new Pose(inverse * (toPalmPosition - fromPalmPosition), inverse * toPalmRotation); {TAG}\n\
\t\t\t}} {TAG}\n\
{anchor}"
    );
    let out = replace_once(&s, anchor, &local, "440: BlendHoldPose anchor")?;
    tree.set(P.to_string(), out);
    Ok((
        0,
        "440: GrabPoint.RecursiveBlendPose calls its GetHoldPoseOffset local function again (3 sites)".to_string(),
    ))
}
