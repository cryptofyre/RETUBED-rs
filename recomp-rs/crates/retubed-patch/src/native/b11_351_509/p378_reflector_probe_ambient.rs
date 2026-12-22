use crate::lib_helpers::replace_once;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::Result;

const TAG: &str = "// REPAIRED (port/REPAIRS.md #378)";
const P: &str = "Footlong/Reflector/ReflectorProbe.cs";
const I: &str = "\t\t\t\t\t\t";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let Some(s) = tree.get(P) else {
        return Ok((0, "378: Footlong not in this tree".to_string()));
    };
    if s.contains(TAG) {
        return Ok((0, "378: already applied".to_string()));
    }
    let old = format!(
        "{I}_ = RenderSettings.ambientProbe;\n\
{I}if (reflectorProbe.overrideAmbient)\n\
{I}{{\n\
{I}\tSphericalHarmonicsL2 overriddenAmbient = reflectorProbe.overriddenAmbient;\n\
{I}\tRenderSettings.ambientProbe = overriddenAmbient;\n\
{I}\tlong num3 = __Rewind.Opaque<long>(\"__frame()\");\n\
{I}}}\n\
{I}else\n\
{I}{{\n\
{I}\tlong num3 = __Rewind.Opaque<long>(\"__frame()\");\n\
{I}}}\n\
{I}__Rewind.Effect(\"__Memcpy(__frame(), m1, 108L)\");\n"
    );
    let new = format!(
        "{I}sphericalHarmonicsL = RenderSettings.ambientProbe; {TAG}: saved (0x4FDA6EC), restored after the render (0x4FDA870)\n\
{I}if (reflectorProbe.overrideAmbient)\n\
{I}{{\n\
{I}\tSphericalHarmonicsL2 overriddenAmbient = reflectorProbe.overriddenAmbient;\n\
{I}\tRenderSettings.ambientProbe = overriddenAmbient;\n\
{I}}}\n"
    );
    let out = replace_once(s, &old, &new, "378: the ambient block")?;
    tree.set(P.to_string(), out);
    Ok((
        0,
        "378: ReflectorProbe.RefreshOvertime restores the saved ambient probe".to_string(),
    ))
}
