use crate::lib_helpers::replace_once;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::Result;

const P: &str = "Footlong/Footlong/Settings.cs";
const TAG: &str = "// REPAIRED (port/REPAIRS.md #320)";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let Some(orig) = tree.get(P) else {
        return Ok((0, "320: no Footlong in the tree - nothing to do".into()));
    };
    if orig.contains(TAG) {
        return Ok((0, "320: already applied".into()));
    }
    let mut s = replace_once(
        orig,
        "A1:44:3:0:100:33320058b637579a:32534f5f9bb60ec48771ffa6:32534f5f9bb60ec48771ffa6",
        &format!(
            "\t\tpublic bool EnglishLocale()\n\
\t\t{{\n\
\t\t\tbool flag = PortApplicationIdentifier().Equals(\"com.rustltd.h3vr2\"); {TAG}: PORT"
        ),
        "320: EnglishLocale identifier",
    )?;
    s = replace_once(
        &s,
        "A1:53:2:0:85:70ecf45b40066f9c:47de92712d772b2899a9d5a3:47de92712d772b2899a9d5a3",
        &format!(
            "\t\t\tlong bits = 0L;\n\
\t\t\tbool flag = PortApplicationIdentifier().Equals(\"com.rustltd.h3vr2\"); {TAG}: PORT"
        ),
        "320: ExitRequested identifier",
    )?;
    s = replace_once(
        &s,
        "A1:69:3:0:80:923ad6e0ca1b2cd9:218ecc9f3b486c371aa67ba2:597d4f83fc1d2bfa76aad176",
        &format!(
            "\t\t// REPAIRED (port/REPAIRS.md #320): PORT - the identity of the genuine Quest install off Android (no Android activity on PC; the PC\n\
\t\t// project's identifier is not the game's). Android is unchanged.\n\
\t\tprivate static string PortApplicationIdentifier()\n\
\t\t{{\n\
\t\t\treturn (Application.platform == RuntimePlatform.Android) ? Application.identifier : \"com.rustltd.h3vr2\";\n\
\t\t}}\n\
\n\
\t\tpublic string GetAndroidPackageName()\n\
\t\t{{\n\
\t\t\tif (Application.platform != RuntimePlatform.Android) {TAG}: PORT\n\
\t\t\t{{\n\
\t\t\t\treturn \"com.rustltd.h3vr2\";\n\
\t\t\t}}\n\
\t\t\tAndroidJavaClass androidJavaClass"
        ),
        "320: GetAndroidPackageName",
    )?;
    tree.set(P, s);
    Ok((0,
        "320: Settings - package identity checks pass on PC as on the Quest install".into(),
    ))
}
