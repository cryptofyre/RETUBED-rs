use crate::lib_helpers::{replace_exact, replace_method_anchored, replace_once};
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::Result;

const TAG: &str = "// REPAIRED (port/REPAIRS.md #190)";
const P: &str = "Oculus.Haptics/Oculus/Haptics/HapticClipPlayer.cs";
const H: &str = "Oculus.Haptics/Oculus/Haptics/Haptics.cs";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    if !tree.has_assembly("Oculus.Haptics") {
        return Ok((0, "190: no Oculus.Haptics in the tree - nothing to do".into()));
    }
    let mut s = tree
        .get(P)
        .ok_or_else(|| anyhow::anyhow!("190: missing {P}"))?
        .to_string();
    let mut h = tree
        .get(H)
        .ok_or_else(|| anyhow::anyhow!("190: missing {H}"))?
        .to_string();
    if s.contains(TAG) && h.contains(TAG) {
        return Ok((0, "190: already applied".into()));
    }

    // 1. receivers
    s = replace_exact(
        &s,
        "((Haptics)(object)this).",
        "_haptics.",
        15,
        "190: HapticClipPlayer receivers",
    )?;

    // 2. set_clip
    let old_set_clip = "\t\t\t\tint num = _haptics.LoadClip(value.json);\n\
\t\t\t\tif (num != -1)\n\
\t\t\t\t{\n\
\t\t\t\t\t__Rewind.Reference<Haptics>(num).SetHapticPlayerClip(_playerId, num);\n\
\t\t\t\t\tint clipId = _clipId;\n\
\t\t\t\t\tif (clipId != -1)\n\
\t\t\t\t\t{\n\
\t\t\t\t\t\tFfi.release_clip(clipId);\n\
\t\t\t\t\t}\n\
\t\t\t\t\t_clipId = num;\n\
\t\t\t\t}";
    let new_set_clip = format!(
        "\t\t\t\tint num = _haptics.LoadClip(value.json); {TAG}: the receivers are _haptics (null checks on +0x18)\n\
\t\t\t\tif (num != -1)\n\
\t\t\t\t{{\n\
\t\t\t\t\t_haptics.SetHapticPlayerClip(_playerId, num);\n\
\t\t\t\t\tint clipId = _clipId;\n\
\t\t\t\t\tif (clipId != -1)\n\
\t\t\t\t\t{{\n\
\t\t\t\t\t\t_haptics.ReleaseClip(clipId); {TAG}: inlined Haptics.ReleaseClip\n\
\t\t\t\t\t}}\n\
\t\t\t\t\t_clipId = num;\n\
\t\t\t\t}}"
    );
    s = replace_once(&s, old_set_clip, &new_set_clip, "190: set_clip")?;

    // constructors: the inlined _haptics.CreateHapticPlayer()
    s = replace_exact(
        &s,
        "A1:84:6:0:132:59d03cf960476dc6:56672c933b8098bb580e0204:56672c933b8098bb580e0204",
        &format!(
            "\t\t\tSetHaptics();\n\
\t\t\tint player_id = _haptics.CreateHapticPlayer(); {TAG}: inlined, with the _haptics null check\n\
\t\t\tif (player_id != -1)\n\
\t\t\t{{\n\
\t\t\t\t_playerId = player_id;"
        ),
        2,
        "190: constructors",
    )?;

    s = replace_once(
        &s,
        "A1:145:3:0:176:3e23047dd9eafd7b:1059f5bc5bff9457857848c2:1059f5bc5bff9457857848c2",
        &format!(
            "\t\t\t\tbool clipReleased = _haptics.ReleaseClip(_clipId); {TAG}: both inlined Release calls go through _haptics\n\
\t\t\t\tbool playerReleased = _haptics.ReleaseHapticPlayer(_playerId);\n\
\t\t\t\tif (!clipReleased && playerReleased)"
        ),
        "190: HapticClipPlayer.Dispose(bool)",
    )?;

    // 3. finalizers
    s = replace_once(
        &s,
        "A1:156:11:0:114:1680aa12bd9cb19f:d3828517b8e7c3325c28b721:d3828517b8e7c3325c28b721",
        &format!(
            "\t\t~HapticClipPlayer()\n\
\t\t{{\n\
\t\t\tDispose(disposing: false); {TAG}: a destructor (virtual Dispose(false), then object.Finalize)\n\
\t\t}}"
        ),
        "190: HapticClipPlayer finalizer",
    )?;
    h = replace_once(
        &h,
        "A1:514:11:0:105:75acd65b2399baa3:4eb7dd62c8c132efa27973ce:4eb7dd62c8c132efa27973ce",
        &format!(
            "\t\t~Haptics()\n\
\t\t{{\n\
\t\t\tDispose(disposing: false); {TAG}: a destructor (virtual Dispose(false), then object.Finalize)\n\
\t\t}}"
        ),
        "190: Haptics finalizer",
    )?;

    // 4. MapPriority, PlayHapticPlayer
    let map_priority_new = format!(
        "\t\tprivate static uint MapPriority(uint input, int inMin, int inMax, int outMin, int outMax)\n\
\t\t{{\n\
\t\t\t{TAG}: 0x8A68118 - checked((int)input), Utils.Map, Math.Round (half to even), the uint range check;\n\
\t\t\t// a negative result converts to 0 (fcvtzu), as on Quest\n\
\t\t\tdouble rounded;\n\
\t\t\ttry\n\
\t\t\t{{\n\
\t\t\t\tif ((int)input < 0)\n\
\t\t\t\t{{\n\
\t\t\t\t\tthrow new OverflowException();\n\
\t\t\t\t}}\n\
\t\t\t\trounded = Math.Round((double)Utils.Map((int)input, inMin, inMax, outMin, outMax));\n\
\t\t\t\tif (4294967295.0 < rounded)\n\
\t\t\t\t{{\n\
\t\t\t\t\tthrow new OverflowException();\n\
\t\t\t\t}}\n\
\t\t\t}}\n\
\t\t\tcatch (OverflowException)\n\
\t\t\t{{\n\
\t\t\t\tstring paramName = $\"Invalid priority value: {{input}}. \" + \"Make sure the value is within the range 0 to 255 (inclusive).\";\n\
\t\t\t\tArgumentOutOfRangeException ex2 = new ArgumentOutOfRangeException(paramName);\n\
\t\t\t\tthrow ex2;\n\
\t\t\t}}\n\
\t\t\treturn (0.0 < rounded) ? ((uint)rounded) : 0u;\n\
\t\t}}"
    );
    h = replace_method_anchored(
        &h,
        "A1:393:1:2:89:afc38d78b01b327a:afc38d78b01b327a39a9d85d:854050dbef86e7eab17ba727",
        &map_priority_new,
        "190: MapPriority",
    )?;
    h = replace_once(
        &h,
        "A1:150:3:0:137:4f140cc9ae790021:e3f08c59f34c616b7528a0fe:e3f08c59f34c616b7528a0fe",
        &format!(
            "\t\t\tSystemException ex2;\n\
\t\t\tswitch (Ffi.player_play(playerId, Utils.ControllerToFfiController(controller))) {TAG}: the validated value is the argument"
        ),
        "190: PlayHapticPlayer",
    )?;

    tree.set(P, s);
    tree.set(H, h);
    Ok((0,
        "190: Oculus.Haptics - HapticClipPlayer receivers (_haptics), set_clip / constructors / Dispose, finalizers, MapPriority, PlayHapticPlayer".into(),
    ))
}
