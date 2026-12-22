use crate::lib_helpers::{replace_once, resolve_or_literal};
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Result};

const P: &str = "Footlong/Footlong/PCG/LevelLayoutCreatorBunkerFinale.cs";
const TAG: &str = "// REPAIRED (port/REPAIRS.md #202)";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let Some(s) = tree.get(P) else {
        return Ok((
            0,
            "202: LevelLayoutCreatorBunkerFinale not in the tree".into(),
        ));
    };
    let mut s = s.to_string();
    if s.contains(TAG) {
        return Ok((0, "202: already applied".into()));
    }

    s = replace_once(
        &s,
        r#"levelLayoutCreatorBunkerFinale.endRoom = LevelLayoutUtils.CreateRoomPlan(profile3, worldPosition2, level, __Rewind.Opaque<int>("__load4((__load8(__address((__address(__reference_arithmetic((t165 + (((conv.u8(t165.Length) << 32) + -4294967296L) >> 29)))) + 32L))) + 24L))"), 2);"#,
        &format!(
            "levelLayoutCreatorBunkerFinale.endRoom = LevelLayoutUtils.CreateRoomPlan(profile3, worldPosition2, level, layers[layers.Length - 1].verticalPosition, 2); {TAG}: the last layer's verticalPosition"
        ),
        "202: end room vertical position",
    )?;

    // CreateHall's completion (inside the display class's nested state machine)
    let ad = resolve_or_literal(
        &s,
        "A1:37:1:3:57:0e20d8f6defaf4db:0e20d8f6defaf4db4742936b:6ad0072fb03255481a5e2fe8",
    )?;
    let Some(d) = s.find(&ad) else {
        bail!("202: CreateHall state machine not found");
    };
    let old_catch = "\t\t\t\t\tcatch (System.Exception)\n\
\t\t\t\t\t{\n\
\t\t\t\t\t\tCG__1__state = -2;\n\
\t\t\t\t\t\t__Rewind.Effect(\"__native_0x4BDFA50(&this.<>t__builder, 0d, e26, 0d, 0L, 0d, 0L, 0d)\");\n\
\t\t\t\t\t\treturn;\n\
\t\t\t\t\t}\n\
\t\t\t\t\tCG__1__state = -2;\n\
\t\t\t\t\t__Rewind.Effect(\"__native_0x4BDFB20(&this.<>t__builder, ";
    let i = s[d..].find(old_catch).map(|x| d + x);
    let Some(i) = i else {
        bail!("202: CreateHall completion not found");
    };
    if s.matches(old_catch).count() != 1 {
        bail!("202: CreateHall completion not found");
    }
    let j = s[i + old_catch.len()..]
        .find('\n')
        .map(|x| i + old_catch.len() + x + 1)
        .ok_or_else(|| anyhow::anyhow!("202: CreateHall completion missing newline"))?;
    let repl = format!(
        "\t\t\t\t\tcatch (System.Exception CG_ex)\n\
\t\t\t\t\t{{\n\
\t\t\t\t\t\tCG__1__state = -2;\n\
\t\t\t\t\t\tCG__t__builder.SetException(CG_ex); {TAG}: 0x4BEFAE0 (Rewind __native_0x4BDFA50)\n\
\t\t\t\t\t\treturn;\n\
\t\t\t\t\t}}\n\
\t\t\t\t\tCG__1__state = -2;\n\
\t\t\t\t\tCG__t__builder.SetResult(); {TAG}: 0x4BEFBB0 (Rewind __native_0x4BDFB20)\n"
    );
    s = format!("{}{}{}", &s[..i], repl, &s[j..]);

    tree.set(P, s);
    Ok((0,
        "202: LevelLayoutCreatorBunkerFinale.CreateLevelLayout (end room layer, CreateHall completion)".into(),
    ))
}
