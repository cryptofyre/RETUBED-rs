use crate::lib_helpers::resolve_required;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Context, Result};

const REL: &str = "Footlong/Audio.cs";
const START_ANCHOR: &str =
    "A1:273:1:0:26:00236d18df15fdb9:00236d18df15fdb92c560ec9:00236d18df15fdb92c560ec9";
const OLD_HEAD_ANCHOR: &str =
    "A1:275:5:0:242:b25935de4b3d14ab:6ac705eddf95bff556e4a300:5395fc8df35dcf727a1a045c";
const CHECK_ANCHOR: &str =
    "A1:296:1:6:32:f17f2563e34ee153:f17f2563e34ee15368a7b00d:cdc6c69ed8a75c731dfca662";

const NEW_HEAD: &str = "\t\t// REPAIRED (port/REPAIRS.md #020): language result restored; receivers restored by #007.\n\t\tLoadedBankData value = null;\n\t\tFmodBankLanguage fmodBankLanguage = GetBankLanguage();\n";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let s = tree
        .get(REL)
        .with_context(|| format!("020: missing {REL}"))?
        .to_string();
    if s.contains("REPAIRED (port/REPAIRS.md #020)") {
        return Ok((0, "020: already applied".into()));
    }

    let start = resolve_required(&s, START_ANCHOR, "020: ReloadBanks start")?;
    let a = s
        .find(&start)
        .ok_or_else(|| anyhow::anyhow!("020: ReloadBanks start not found"))?;
    let z = s[a..]
        .find("\n\t}\n")
        .map(|d| a + d + 4)
        .ok_or_else(|| anyhow::anyhow!("020: ReloadBanks end not found"))?;
    let m = &s[a..z];

    let old_head = resolve_required(m, OLD_HEAD_ANCHOR, "020: head anchor")?;
    if m.matches(&old_head).count() != 1 {
        bail!("020: head anchor");
    }
    let m = m.replace(&old_head, NEW_HEAD);

    if m.matches("FmodBankLanguage.English").count() != 3 {
        bail!("020: expected 3 constant uses");
    }
    let m = m.replace("FmodBankLanguage.English", "fmodBankLanguage");

    let check = resolve_required(&m, CHECK_ANCHOR, "020: receivers (#007) missing")?;
    if m.matches(&check).count() != 1
        || m.matches("this.LoadBankInternal(current, fmodBankLanguage)")
            .count()
            != 2
    {
        bail!("020: receivers (#007) missing");
    }

    let out = format!("{}{}{}", &s[..a], m, &s[z..]);
    tree.set(REL, out);
    Ok((0, "020: applied".into()))
}
