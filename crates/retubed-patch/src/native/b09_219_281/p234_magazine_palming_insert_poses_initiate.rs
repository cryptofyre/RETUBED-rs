use crate::lib_helpers::replace_once;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::Result;

const P: &str = "Footlong/Footlong/MagazinePalming.cs";
const TAG: &str = "// REPAIRED (port/REPAIRS.md #234)";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    if !tree.exists(P) {
        return Ok((0, "234: Footlong not in this tree".into()));
    }
    let mut s = tree.get(P).unwrap().to_string();
    if s.contains(TAG) {
        return Ok((0, "234: already applied".into()));
    }

    s = replace_once(
        &s,
        "\t\t\t\t\tlong num19 = __Rewind.Opaque<long>(\"__load8(__address(__reference_arithmetic((t90 + (t111 ? conv.u8(m12) : conv.u8(m13))))))\");\n\
\t\t\t\t\tQuaternion rotation4 = new Quaternion(BitConverter.Int32BitsToSingle(__Rewind.Opaque<int>(\"__load4((t113 + 28L))\")), BitConverter.Int32BitsToSingle(__Rewind.Opaque<int>(\"__load4((t113 + 32L))\")), BitConverter.Int32BitsToSingle(__Rewind.Opaque<int>(\"__load4((t113 + 36L))\")), BitConverter.Int32BitsToSingle(__Rewind.Opaque<int>(\"__load4((t113 + 40L))\")));\n",
        &format!(
            "\t\t\t\t\tQuaternion rotation4 = localPoint3.localRotation; {TAG}: [x9+0x1C], x9 = the same LocalPoint field (+0x70/+0x78/+0x90/+0x98 by hand)\n"
        ),
        "234: start rotation",
    )?;
    s = replace_once(
        &s,
        "\t\t\t\t\tlong num22 = __Rewind.Opaque<long>(\"__load8(__address(__reference_arithmetic((t90 + (t116 ? conv.u8(m15) : conv.u8(m16))))))\");\n\
\t\t\t\t\tQuaternion rotation5 = new Quaternion(BitConverter.Int32BitsToSingle(__Rewind.Opaque<int>(\"__load4((t118 + 28L))\")), BitConverter.Int32BitsToSingle(__Rewind.Opaque<int>(\"__load4((t118 + 32L))\")), BitConverter.Int32BitsToSingle(__Rewind.Opaque<int>(\"__load4((t118 + 36L))\")), BitConverter.Int32BitsToSingle(__Rewind.Opaque<int>(\"__load4((t118 + 40L))\")));\n",
        &format!(
            "\t\t\t\t\tQuaternion rotation5 = localPoint4.localRotation; {TAG}: [x9+0x1C], x9 = the same LocalPoint field (+0x80/+0x88/+0xA0/+0xA8 by hand)\n"
        ),
        "234: end rotation",
    )?;
    s = replace_once(
        &s,
        "\t\t\t__Rewind.Note(\"18 part(s) of this method were not recovered: load: indexed access into Footlong.MagazinePalming.MagPalmInteraction; address computation: indexed access into Footlong.MagazinePalming.MagPalmInteraction; a reference used as a number; load: address without a typed base\");\n",
        "",
        "234: Update note",
    )?;

    s = replace_once(
        &s,
        "\t\t\tInteractable interactable;\n\
\t\t\tif (reverseGrab)\n\
\t\t\t{\n\
\t\t\t\tInteractable root = secondaryMagazine._magazine.VirtualRigidbody.interactable.Root;\n\
\t\t\t\tref MagPalmInteraction reference = ref secondaryMagazine._magPalmingInteractions[secondaryInteractionIndex + -4];\n\
\t\t\t\tinteractable = root;\n\
\t\t\t}\n\
\t\t\telse\n\
\t\t\t{\n\
\t\t\t\tInteractable root2 = _magazine.VirtualRigidbody.interactable.Root;\n\
\t\t\t\tref MagPalmInteraction reference = ref _magPalmingInteractions[interactionIndex + -4];\n\
\t\t\t\tinteractable = root2;\n\
\t\t\t}\n\
\t\t\tlong num = __Rewind.Opaque<long>(\"__load8((m0 + 32L))\");\n\
\t\t\tint count = _magPalmingTransitionGrabs[transitionGrabPointIndex].TransitionGrabPoint.holdingHands.Count;\n\
\t\t\tif (count + -1 >= 0)\n\
\t\t\t{\n\
\t\t\t\tlong bits = __Rewind.Opaque<long>(\"__load8((t6 + 48L))\");\n\
\t\t\t\tint num2 = count;\n",
        &format!(
            "\t\t\tInteractable interactable;\n\
\t\t\tGrabPoint magazinePalmGrabPoint; {TAG}: [element + 0x30] of the interaction (element at +0x20 + 8 * index)\n\
\t\t\tif (reverseGrab)\n\
\t\t\t{{\n\
\t\t\t\tinteractable = secondaryMagazine._magazine.VirtualRigidbody.interactable.Root;\n\
\t\t\t\tmagazinePalmGrabPoint = secondaryMagazine._magPalmingInteractions[secondaryInteractionIndex].MagazinePalmGrabPoint; {TAG}\n\
\t\t\t}}\n\
\t\t\telse\n\
\t\t\t{{\n\
\t\t\t\tinteractable = _magazine.VirtualRigidbody.interactable.Root;\n\
\t\t\t\tmagazinePalmGrabPoint = _magPalmingInteractions[interactionIndex].MagazinePalmGrabPoint; {TAG}\n\
\t\t\t}}\n\
\t\t\tint count = _magPalmingTransitionGrabs[transitionGrabPointIndex].TransitionGrabPoint.holdingHands.Count;\n\
\t\t\tif (count + -1 >= 0)\n\
\t\t\t{{\n\
\t\t\t\tint num2 = count;\n"
        ),
        "234: InitiateMagPalm grab point",
    )?;
    s = replace_once(
        &s,
        "\t\t\t\t\t_magPalmingTransitionGrabs[transitionGrabPointIndex].TransitionGrabPoint.holdingHands[num3].ForceGrab(interactable, __Rewind.Reference<GrabPoint>(bits));\n",
        &format!(
            "\t\t\t\t\t_magPalmingTransitionGrabs[transitionGrabPointIndex].TransitionGrabPoint.holdingHands[num3].ForceGrab(interactable, magazinePalmGrabPoint); {TAG}\n"
        ),
        "234: ForceGrab",
    )?;
    s = replace_once(
        &s,
        "\t\t\t__Rewind.Note(\"3 part(s) of this method were not recovered: load: indexed access through a ref; address computation: indexed access through a ref; load: address without a typed base\");\n\t\t\tif (0 <= ActiveMagPalmIndex || secondaryMagazine.ActiveMagPalmIndex >= 0)\n",
        "\t\t\tif (0 <= ActiveMagPalmIndex || secondaryMagazine.ActiveMagPalmIndex >= 0)\n",
        "234: InitiateMagPalm note",
    )?;

    tree.set(P, s);
    Ok((0,
        "234: MagazinePalming insertion pose rotations, InitiateMagPalm grab point".into(),
    ))
}
