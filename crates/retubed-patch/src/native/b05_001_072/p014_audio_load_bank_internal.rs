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

const NEW_BODY_V200609: &str = "\t\t\t\tstring bankName = localizedBank.BankName;\n\t\t\t\tinfo.size = Marshal.SizeOf<BANK_INFO>();\n\t\t\t\tinfo.userdata = loadedBankData.SelfPtr;\n\t\t\t\tinfo.userdatalength = 0;\n\t\t\t\tinfo.opencallback = CachedPackedBankOpenCallbackDelegate;\n\t\t\t\tinfo.closecallback = cachedPackedBankCloseCallbackDelegate;\n\t\t\t\tinfo.readcallback = cachedPackedBankReadCallbackDelegate;\n\t\t\t\tinfo.seekcallback = cachedPackedBankSeekCallbackDelegate;";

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

    // v200609+: upstream already caches FMOD bank callbacks in CachedPackedBank*CallbackDelegate.
    let re_body = regex::Regex::new(
        r"(?m)^\t\t\t\tstring bankName = localizedBank\.BankName;\n\t\t\t\trefId = new ExternalReference\(__Rewind\.Reference<string>\(\(uint\)num\), \(string\)null, \(string\)\(object\)CachedPackedBankOpenCallbackDelegate, __Rewind\.Reference<ReferencableAsset>\(\(long\)loadedBankData\.SelfPtr\)\);\n(?:\t\t\t\t[^\n]*\n){7}\t\t\t\tinfo\.closecallback = cachedPackedBankCloseCallbackDelegate;\n\t\t\t\tinfo\.readcallback = cachedPackedBankReadCallbackDelegate;\n\t\t\t\tinfo\.seekcallback = cachedPackedBankSeekCallbackDelegate;",
    )?;
    if let Some(m) = re_body.find(&s) {
        let mut out = format!("{}{}{}", &s[..m.start()], NEW_BODY_V200609, &s[m.end()..]);
        let note = "\t\t__Rewind.Note(\"2 part(s) of this method were not recovered: a reference stored over the fields of a struct\");\n";
        if out.matches(note).count() == 1 {
            out = out.replace(note, "");
        }
        tree.set(REL, out);
        return Ok((0, "014: applied (v200609 cached callback pattern)".into()));
    }

    Ok((0, "014: already applied".into()))
}
