use crate::lib_helpers::{resolve_required, resolve_spec};
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Context, Result};

const REL: &str = "Footlong/Audio.cs";
const OLD_HEAD: &str =
    "A1:561:4:0:212:e91d06eaf0dd05af:9141a362dcaef250528dabac:9141a362dcaef250528dabac";
const OLD_BODY: &str =
    "A1:582:18:0:994:00fd9a7b2dba9b9c:616a97cddbcd970867ee338a:616a97cddbcd970867ee338a";

const NEW_HEAD: &str = "\t\t// REPAIRED (port/REPAIRS.md #014): BANK_INFO init was merged into an ExternalReference local.\n\t\tBANK_INFO info = default;";

const NEW_BODY: &str = "\t\t\t\tstring bankName = localizedBank.BankName;\n\t\t\t\tinfo.size = Marshal.SizeOf<BANK_INFO>();\n\t\t\t\tinfo.userdata = loadedBankData.SelfPtr;\n\t\t\t\tinfo.userdatalength = 0;\n\t\t\t\tinfo.opencallback = PackedBankOpenCallback;\n\t\t\t\tinfo.closecallback = PackedBankCloseCallback;\n\t\t\t\tinfo.readcallback = PackedBankReadCallback;\n\t\t\t\tinfo.seekcallback = PackedBankSeekCallback;";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let s = tree
        .get(REL)
        .with_context(|| format!("014: missing {REL}"))?
        .to_string();
    let Some(old_head) = resolve_spec(&s, OLD_HEAD)? else {
        return Ok((0, "014: already applied".into()));
    };
    let old_body = resolve_required(&s, OLD_BODY, "014: anchor body")?;
    if s.matches(&old_body).count() != 1 {
        bail!("014: anchor body");
    }
    let s = s.replace(&old_head, NEW_HEAD);
    let s = s.replace(&old_body, NEW_BODY);
    tree.set(REL, s);
    Ok((0, "014: applied".into()))
}
