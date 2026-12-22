use crate::lib_helpers::replace_once;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Result};

const P: &str = "Footlong/Footlong/MagazineWell.cs";
const TAG: &str = "// REPAIRED (port/REPAIRS.md #233)";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    if !tree.exists(P) {
        return Ok((0, "233: Footlong not in this tree".into()));
    }
    let mut s = tree.get(P).unwrap().to_string();
    if s.contains(TAG) {
        return Ok((0, "233: already applied".into()));
    }

    s = replace_once(
        &s,
        "\t\t\t__Rewind.Note(\"1 part(s) of this method were not recovered: call to unidentified native function 0x40FD0C0\");\n\t\t\tGrabPoint grabPoint = null;\n",
        "\t\t\tGrabPoint grabPoint = null;\n",
        "233: Update note",
    )?;
    s = replace_once(
        &s,
        "\t\t\t\t\t\t\t\t__Rewind.Effect(\"__native_0x40FD0C0(t327.boneRotations, 0d, 1L, 0d, 0L, 0d, 0L, 0d)\");\n\t\t\t\t\t\t\t\tQuaternion quaternion2 = new Quaternion(BitConverter.Int32BitsToSingle(__Rewind.Opaque<int>(\"__undefined()\")), BitConverter.Int32BitsToSingle(__Rewind.Opaque<int>(\"__undefined()\")), BitConverter.Int32BitsToSingle(__Rewind.Opaque<int>(\"__undefined()\")), BitConverter.Int32BitsToSingle(__Rewind.Opaque<int>(\"__undefined()\")));\n",
        &format!(
            "\t\t\t\t\t\t\t\tQuaternion quaternion2 = handPose.boneRotations[1]; {TAG}: 0x410C2C0 = the Quaternion[] element getter, index 1\n"
        ),
        "233: bone rotation",
    )?;

    let old_loop_start = "\t\t\t\tList<Magazine>.Enumerator enumerator = _currentMagazine.Parent.Magazines.GetEnumerator();\n\
\t\t\t\twhile (true)\n\
\t\t\t\t{\n\
\t\t\t\t\ttry\n\
\t\t\t\t\t{\n\
\t\t\t\t\t\tif (!enumerator.MoveNext())\n\
\t\t\t\t\t\t{\n\
\t\t\t\t\t\t\tbreak;\n\
\t\t\t\t\t\t}\n\
\t\t\t\t\t\tRemoveMagazineFromTriggerHovering(enumerator.Current);\n\
\t\t\t\t\t\tcontinue;\n\
\t\t\t\t\t}\n\
\t\t\t\t\tcatch (Exception)\n\
\t\t\t\t\t{\n\
\t\t\t\t\t}\n\
\t\t\t\t\tbreak;\n\
\t\t\t\t}\n\
\t\t\t\t__Rewind.Effect(\"__native_0x40FB1F4(";

    let cnt = s.matches(old_loop_start).count();
    if cnt != 1 {
        bail!("233: compound foreach x{cnt}");
    }
    let i = s.find(old_loop_start).unwrap();
    let nl = s[i + old_loop_start.len()..]
        .find('\n')
        .ok_or_else(|| anyhow::anyhow!("233: newline after effect not found"))?;
    let j = i + old_loop_start.len() + nl + 1;
    let new_loop = format!(
        "\t\t\t\tforeach (Magazine magazine2 in _currentMagazine.Parent.Magazines) {TAG}: foreach; the finally (0x410AA28) is Enumerator.Dispose + rethrow\n\
\t\t\t\t{{\n\
\t\t\t\t\tRemoveMagazineFromTriggerHovering(magazine2);\n\
\t\t\t\t}}\n"
    );
    s = format!("{}{}{}", &s[..i], new_loop, &s[j..]);

    s = replace_once(
        &s,
        "\t\t\t__Rewind.Note(\"4 part(s) of this method were not recovered: a reference stored over the fields of a struct; call to unidentified native function 0x40FB1F4; Frame value used as data (%13319 Add); stack memory seen as two different objects (long and long)\");\n",
        "",
        "233: TryInsertMagazine note",
    )?;

    tree.set(P, s);
    Ok((0,
        "233: MagazineWell hinge wrist pose rotation, compound insert foreach".into(),
    ))
}
