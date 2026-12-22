use crate::lib_helpers::replace_once;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::Result;

const TAG: &str = "// REPAIRED (port/REPAIRS.md #382)";
const P: &str = "I2.Runtime/I2/Loc/HindiFixer.cs";
const I: &str = "\t\t\t\t\t";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let Some(s) = tree.get(P) else {
        return Ok((0, "382: I2.Runtime not in this tree".to_string()));
    };
    if s.contains(TAG) {
        return Ok((0, "382: already applied".to_string()));
    }
    let old = format!(
        "{I}array[num2] = (char)num9;\n\
{I}char reference3Init = '\\0';\n\
{I}ref char reference3 = ref reference3Init;\n"
    );
    let new = format!(
        "{I}array[num2] = (char)num9;\n\
{I}reference3 = '\\0'; {TAG}: strh wzr, [x9] (0x86C9A40)\n"
    );
    let s = replace_once(s, &old, &new, "382: the IL_0354 tail")?;

    let decl = format!(
        "{I}ref char reference2 = ref reference2__unset; // REPAIRED (port/REPAIRS.md #040)\n"
    );
    let decl_new = format!(
        "{decl}{I}char reference3__unset = default;\n\
{I}ref char reference3 = ref reference3__unset; {TAG}\n"
    );
    let out = replace_once(&s, &decl, &decl_new, "382: reference2 declaration")?;
    tree.set(P.to_string(), out);
    Ok((
        0,
        "382: HindiFixer clears the nukta in the U+0940 / U+0964 cases".to_string(),
    ))
}
