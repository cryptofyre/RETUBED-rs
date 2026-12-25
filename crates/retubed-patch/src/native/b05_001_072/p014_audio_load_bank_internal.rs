use crate::lib_helpers::{block_end, resolve_required, resolve_spec};
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Context, Result};
use regex::{NoExpand, Regex};

const REL: &str = "Footlong/Audio.cs";
const TAG: &str = "// REPAIRED (port/REPAIRS.md #014)";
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
    if let Some(old_head) = resolve_spec(&s, OLD_HEAD)? {
        let old_body = resolve_required(&s, OLD_BODY, "014: anchor body")?;
        if s.matches(&old_body).count() != 1 {
            bail!("014: anchor body");
        }
        let s = s.replace(&old_head, NEW_HEAD);
        let s = s.replace(&old_body, NEW_BODY);
        tree.set(REL, s);
        return Ok((0, "014: applied".into()));
    }

    // v200609+: the game passes its own cached delegates (CachedPackedBank*CallbackDelegate)
    // and declares `info` itself; rewrite from SizeOf through seekcallback by shape.
    let re_method =
        Regex::new(r"private void LoadBankInternal\(FmodBankDef bank, FmodBankLanguage language\)\s*\{")?;
    let Some(m) = re_method.find(&s) else {
        bail!("014: LoadBankInternal not found");
    };
    let a = m.end() - 1;
    let b = block_end(&s, a)?;
    let mut body = s[a..b].to_string();
    if body.contains(TAG) {
        return Ok((0, "014: already applied".into()));
    }

    let nl = if body.contains("\r\n") { "\r\n" } else { "\n" };
    let re_blk = Regex::new(
        r"(?m)^(?P<i>\t+)int (?P<n>\w+) = Marshal\.SizeOf<BANK_INFO>\(\);\r?\n(?P<mid>(?:\t+[^\n]*\n)*?)\t+info\.seekcallback = (?P<seek>\w+);\r?\n",
    )?;
    let Some(blk) = re_blk.captures(&body) else {
        bail!("014: the BANK_INFO block (SizeOf ... seekcallback) was not found");
    };
    let mid = &blk["mid"];
    if !mid.contains("new ExternalReference(__Rewind.Reference<string>")
        || !mid.contains("CachedPackedBankOpenCallbackDelegate")
        || !mid.contains("SelfPtr")
        || mid.matches("string bankName = localizedBank.BankName;").count() != 1
    {
        bail!("014: the BANK_INFO block does not have the v200609 shape (cached delegates, merged ExternalReference)");
    }

    let i = &blk["i"];
    let lines = [
        format!("{TAG}: BANK_INFO init was merged into an ExternalReference local; the game's cached delegates"),
        "string bankName = localizedBank.BankName;".into(),
        "info.size = Marshal.SizeOf<BANK_INFO>();".into(),
        "info.userdata = loadedBankData.SelfPtr;".into(),
        "info.userdatalength = 0;".into(),
        "info.opencallback = CachedPackedBankOpenCallbackDelegate;".into(),
        "info.closecallback = CachedPackedBankCloseCallbackDelegate;".into(),
        "info.readcallback = CachedPackedBankReadCallbackDelegate;".into(),
        "info.seekcallback = CachedPackedBankSeekCallbackDelegate;".into(),
    ];
    let repl: String = lines.iter().map(|l| format!("{i}{l}{nl}")).collect();
    let full = blk.get(0).unwrap();
    body.replace_range(full.start()..full.end(), &repl);

    let re_note = Regex::new(
        r#"(?m)^\t+__Rewind\.Note\("2 part\(s\) of this method were not recovered: a reference stored over the fields of a struct"\);\r?\n"#,
    )?;
    body = re_note.replace(&body, NoExpand("")).into_owned();

    let mut out = String::with_capacity(s.len() + 64);
    out.push_str(&s[..a]);
    out.push_str(&body);
    out.push_str(&s[b..]);
    tree.set(REL, out);
    Ok((0, "014: applied (v200609 cached delegates)".into()))
}
