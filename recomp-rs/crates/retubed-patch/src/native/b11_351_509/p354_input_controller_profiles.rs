use crate::lib_helpers::{replace_method_anchored, resolve_or_literal};
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Result};

const TAG: &str = "// PORT (port/REPAIRS.md #354)";
const P: &str = "Footlong/Footlong/Input.cs";
const PROFILES: &str = "Footlong/Footlong/PortCompat/ControllerProfiles.cs";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let Some(s) = tree.get(P) else {
        return Ok((
            0,
            "354: no Footlong Input in the tree - nothing to do".to_string(),
        ));
    };
    if !tree.exists(PROFILES) {
        bail!("354: ControllerProfiles.cs missing - apply 353 first");
    }
    if s.contains(TAG) {
        return Ok((0, "354: already applied".to_string()));
    }

    let checks = [
        "A1:527:1:3:63:cfccfd852f9a53c6:cfccfd852f9a53c6d00a812f:fc865b8d23dacbb362848518",
        "A1:538:1:4:83:c11e7067de6bf3d1:c11e7067de6bf3d198e2e81e:40eab78aca08ccecc874a2d1",
        "A1:545:1:4:79:bcc12a4e89f32c30:bcc12a4e89f32c307a90e850:0fb16ff87a6578db66b42238",
    ];
    for anchor in checks {
        let needle = resolve_or_literal(s, anchor)?;
        if !s.contains(&needle) {
            bail!("354: GetInput anchor missing: {anchor}");
        }
    }
    if s.matches("rightHandDevices[0].TryGetFeatureValue(CommonUsages.menuButton")
        .count()
        != 0
    {
        bail!("354: recovered GetInput reads a right-hand menu button - ReadInput would differ");
    }

    let sig = "A1:524:1:2:23:d10501b50b1d5c8c:d10501b50b1d5c8c796ab61b:d60d24188c6cf08d7e65e048";
    let body = format!(
        "\t\tprivate void GetInput()\n\
\t\t{{\n\
\t\t\t{TAG}: the recovered reads (device [0] per hand node, the same usages, menu from the left device) plus the\n\
\t\t\t// gaps of non-Touch controllers, in Footlong.PortCompat.ControllerProfiles.ReadInput; Touch values unchanged\n\
\t\t\tglobal::Footlong.PortCompat.ControllerProfiles.ReadInput(this, leftHandDevices, rightHandDevices);\n\
\t\t}}"
    );
    let out = replace_method_anchored(s, sig, &body, "354: GetInput")?;
    tree.set(P.to_string(), out);
    Ok((
        0,
        "354: Input.GetInput -> ControllerProfiles.ReadInput (per-profile gaps)".to_string(),
    ))
}
