use crate::lib_helpers::replace_once;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::Result;

const P: &str = "Footlong/Footlong/RaycastCharacterController.cs";
const TAG: &str = "// REPAIRED (port/REPAIRS.md #288)";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let Some(orig) = tree.get(P) else {
        return Ok((0, "288: Footlong not in this tree".into()));
    };
    if orig.contains(TAG) {
        return Ok((0, "288: already applied".into()));
    }
    let mut s = orig.to_string();
    s = replace_once(
        &s,
        "\t\t\tlong num10 = 6004495994766836050L;\n\
\t\t\tgoto IL_04ef;\n\
\t\t\tIL_04ef:\n\
\t\t\tif (num10 == 6004495994766836050L)\n\
\t\t\t{\n\
\t\t\t\tthrow new NullReferenceException();\n\
\t\t\t}\n\
\t\t\tgoto IL_054d;\n\
\t\t\tIL_0509:\n\
\t\t\tlong num11 = __Rewind.Opaque<long>(\"__load8((__undefined() + 40L))\");\n\
\t\t\tgoto IL_0516;\n\
\t\t\tIL_04e2:\n\
\t\t\tnum10 = __Rewind.Opaque<long>(\"__load8((__undefined() + 40L))\");\n\
\t\t\tgoto IL_04ef;\n\
\t\t\tIL_0516:\n\
\t\t\tif (num11 == 6004495994766836050L)\n\
\t\t\t{\n\
\t\t\t\tthrow new IndexOutOfRangeException();\n\
\t\t\t}\n\
\t\t\tgoto IL_054d;\n",
        &format!(
            "\t\t\tthrow new NullReferenceException(); {TAG}: canary intact -> bl 0x48A13D8\n\
\t\t\tIL_0509:\n\
\t\t\tthrow new IndexOutOfRangeException(); {TAG}: canary intact -> bl 0x48A13E0\n\
\t\t\tIL_04e2:\n\
\t\t\tthrow new NullReferenceException(); {TAG}: canary intact -> bl 0x48A13D8\n"
        ),
        "288: failure blocks",
    )?;
    s = replace_once(
        &s,
        "\t\t\t\t\t\t\tif (array4.Length == 0)\n\
\t\t\t\t\t\t\t{\n\
\t\t\t\t\t\t\t\tnum11 = __Rewind.Opaque<long>(\"__load8((__undefined() + 40L))\");\n\
\t\t\t\t\t\t\t\tgoto IL_0516;\n\
\t\t\t\t\t\t\t}\n",
        &format!(
            "\t\t\t\t\t\t\tif (array4.Length == 0)\n\
\t\t\t\t\t\t\t{{\n\
\t\t\t\t\t\t\t\tthrow new IndexOutOfRangeException(); {TAG}: array4[0]\n\
\t\t\t\t\t\t\t}}\n"
        ),
        "288: empty death planes",
    )?;
    s = replace_once(
        &s,
        "\t\t\tnum10 = __Rewind.Opaque<long>(\"__load8((__undefined() + 40L))\");\n\
\t\t\tgoto IL_04ef;\n\
\t\t\tIL_054d:\n\
\t\t\t__Rewind.Effect(\"__StackCheckFail()\");\n\
\t\t\t__Rewind.Effect(\"__noreturn()\");\n\
\t\t}\n",
        &format!(
            "\t\t\tthrow new NullReferenceException(); {TAG}: canary intact -> bl 0x48A13D8\n\
\t\t}}\n"
        ),
        "288: tail",
    )?;
    s = replace_once(
        &s,
        "\t\t\t__Rewind.Note(\"5 part(s) of this method were not recovered: load: address without a typed base; runtime helper StackCheckFail not translated\");\n\
\t\t\tVector3 position = default;\n\
\t\t\tRay ray = default;\n\
\t\t\tKinematicCharacterMotor motor = _motor;\n",
        "\t\t\tVector3 position = default;\n\
\t\t\tRay ray = default;\n\
\t\t\tKinematicCharacterMotor motor = _motor;\n",
        "288: note",
    )?;
    tree.set(P, s);
    Ok((
        0,
        "288: RaycastCharacterController.TeleportFall throw paths".into(),
    ))
}
