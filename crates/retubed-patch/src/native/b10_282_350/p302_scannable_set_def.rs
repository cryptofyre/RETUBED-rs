use crate::lib_helpers::{replace_method, resolve_or_literal};
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Result};

const P: &str = "Footlong.Content.Definitions/Footlong/Content/ScannableSetDef.cs";
const TAG: &str = "// REPAIRED (port/REPAIRS.md #302)";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let Some(orig) = tree.get(P) else {
        return Ok((
            0,
            "302: no Footlong.Content.Definitions in the tree - nothing to do".into(),
        ));
    };
    if orig.contains(TAG) {
        return Ok((0, "302: already applied".into()));
    }
    let chk = resolve_or_literal(
        orig,
        "A1:64:1:5:31:4af8e260ff080142:4af8e260ff080142ed26595e:da643ae327cd41639b050e34",
    )?;
    if orig.matches(&chk).count() != 1 {
        bail!("302: the broken iterator body is not there as expected");
    }
    let new_method = format!(
        "\t\tpublic IEnumerable<ScannableDef> GetScannables()\n\
\t\t{{\n\
\t\t\t{TAG}: re-lifted from <GetScannables>d__5.MoveNext (0x4BF054C)\n\
\t\t\tExternalReference<ScannableDef>[] array = scannables;\n\
\t\t\tforeach (ExternalReference<ScannableDef> externalReference in array)\n\
\t\t\t{{\n\
\t\t\t\tScannableDef scannableDef = externalReference;\n\
\t\t\t\tif (!(scannableDef == null))\n\
\t\t\t\t{{\n\
\t\t\t\t\tyield return scannableDef;\n\
\t\t\t\t}}\n\
\t\t\t}}\n\
\t\t}}\n"
    );
    let s = replace_method(
        orig,
        r"public IEnumerable<ScannableDef> GetScannables\(\)",
        &new_method,
    )?;
    tree.set(P, s);
    Ok((0,
        "302: ScannableSetDef.GetScannables - foreach over the scannables, skipping unresolved assets"
            .into(),
    ))
}
