use crate::lib_helpers::replace_once;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{Context, Result};

const P: &str = "Footlong/Footlong/TimeManager.cs";
const TAG: &str = "// PORT (port/REPAIRS.md #128)";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let s = tree
        .get(P)
        .with_context(|| format!("128: missing {P}"))?
        .to_string();
    if s.contains(TAG) {
        return Ok((0, "128: already applied".to_string()));
    }
    let new_cond = format!(
        "\t\t\tif ((xRDisplaySubsystem != null && xRDisplaySubsystem.running && xrDisplay.TryGetDisplayRefreshRate(out displayRefreshRate))\n\
\t\t\t\t|| PortFallbackRefreshRate(out displayRefreshRate)) {TAG}: runtimes without a reported refresh rate\n"
    );
    let s = replace_once(
        &s,
        "A1:453:2:0:127:afcdf4db272d2db3:de297650f6cd5ca51e668400:de57afed29b20dd47c4a6bda",
        &new_cond,
        "128: TimeManager refresh-rate condition not found",
    )?;
    let anchor = "\t\tpublic void Pause()\n";
    let helper = format!(
        "\t\t{TAG}: the fixed step's source when the XR runtime reports no display refresh rate (SteamVR's OpenXR, no\n\
\t\t// headset): the XR device's nominal 90 Hz, else the monitor's rate; the game's doubling rule applies after\n\
\t\tprivate static bool PortFallbackRefreshRate(out float rate)\n\
\t\t{{\n\
\t\t\tif (UnityEngine.XR.XRSettings.isDeviceActive)\n\
\t\t\t{{\n\
\t\t\t\trate = 90f;\n\
\t\t\t\treturn true;\n\
\t\t\t}}\n\
\t\t\tdouble monitor = Screen.currentResolution.refreshRateRatio.value;\n\
\t\t\trate = (monitor >= 30.0 && monitor <= 500.0) ? (float)monitor : 60f;\n\
\t\t\treturn true;\n\
\t\t}}\n\n"
    );
    let s = replace_once(
        &s,
        anchor,
        &format!("{helper}{anchor}"),
        "128: TimeManager.Pause anchor not found",
    )?;
    tree.set(P, s);
    Ok((
        0,
        "128: TimeManager fixed-step fallback for runtimes without a refresh rate".to_string(),
    ))
}
