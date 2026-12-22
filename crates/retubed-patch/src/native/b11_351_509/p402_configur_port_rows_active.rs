use crate::lib_helpers::replace_once;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Result};

const TAG: &str = "// PORT (port/REPAIRS.md #402)";
const P: &str = "Footlong/Footlong/VendOS/ConfiguR/ConfiguR.cs";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let Some(s) = tree.get(P) else {
        return Ok((0, "402: Footlong not in this tree".to_string()));
    };
    if s.contains(TAG) {
        return Ok((0, "402: already applied".to_string()));
    }
    if !s.contains("// PORT (port/REPAIRS.md #400)") {
        bail!("402: needs #400 first");
    }
    let old = "\t\t\trows.Add(row.gameObject);\n\
\t\t\trow.gameObject.SetActive(key == _currentTab);\n\
\t\t\treturn row;\n";
    let new = format!(
        "\t\t\trows.Add(row.gameObject);\n\
\t\t\t{TAG}: left active while the caller sets it up (FixedVendOSSlider.SetOptions lays out its option labels and\n\
\t\t\t// places the handle slide area from them); LoadTab(_homeCat) after the hook hides it, as DoInitialize does\n\
\t\t\treturn row;\n"
    );
    let old2 = "\t\tprivate void PortRaisePagesRequested() // PORT (port/REPAIRS.md #400)\n";
    let new2 = format!(
        "\t\t{TAG}: show only the current tab's rows (for rows added outside the PortPagesRequested hook)\n\
\t\tpublic void PortShowCurrentTab()\n\
\t\t{{\n\
\t\t\tLoadTab(string.IsNullOrEmpty(_currentTab) ? _homeCat : _currentTab);\n\
\t\t}}\n\
\n\
{old2}"
    );
    let s = replace_once(s, old, &new, "402: PortAddRow SetActive")?;
    let out = replace_once(&s, old2, &new2, "402: PortRaisePagesRequested")?;
    tree.set(P.to_string(), out);
    Ok((
        0,
        "402: PortAddRow leaves rows active during set-up; PortShowCurrentTab added".to_string(),
    ))
}
