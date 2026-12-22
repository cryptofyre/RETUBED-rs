use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Result};

const TAG: &str = "// REPAIRED (port/REPAIRS.md #173)";

const SITES: &[(&str, &str, &str, &str)] = &[
    (
        "Footlong/Footlong/VendOS/ChipR/ChipR.cs",
        "0x4100570",
        "0x4F5B544",
        "0x410F3B4 = Dispose 0x4F5B518 inlined",
    ),
    (
        "Footlong/Footlong/VendOS/ChipR/UploadPanel.cs",
        "0x41005A4",
        "0x4F5CCD0",
        "0x410F804 -> Dispose 0x4F5CB9C",
    ),
    (
        "Footlong/Footlong/VendOS/ItemSpawner/VaultItemLoadPanel.cs",
        "0x41000EC",
        "0x4F49918",
        "0x410F314 = Dispose 0x4F498FC inlined",
    ),
    (
        "Footlong/Footlong/StructuredLearning/CategoryPanel/CertificationCategoryPanelCategory.cs",
        "0x41005D0",
        "0x4F66090",
        "0x410F830 -> Dispose 0x4F65FE4",
    ),
];

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    if !tree.exists(SITES[0].0) {
        return Ok((0, "173: Footlong not in this tree".into()));
    }
    let mut done = 0i32;
    for &(rel, native, movenext, fault) in SITES {
        let s = tree
            .get(rel)
            .ok_or_else(|| anyhow::anyhow!("173: missing file {rel}"))?
            .to_string();
        if s.contains(TAG) {
            continue;
        }
        let head = format!("\t\t\t\t__Rewind.Effect(\"__native_{native}(__frame(), ");
        let cnt = s.matches(&head).count();
        if cnt != 1 {
            bail!("173: {rel}: fault handler x{cnt}");
        }
        let i = s.find(&head).unwrap();
        let j = s[i..]
            .find('\n')
            .map(|d| i + d)
            .ok_or_else(|| anyhow::anyhow!("173: {rel}: fault handler missing newline"))?;
        if !s[j..].starts_with("\n\t\t\t\tthrow ex3;") {
            bail!("173: {rel}: fault handler is not followed by `throw ex3;`");
        }
        let repl = format!(
            "\t\t\t\t((IDisposable)this).Dispose(); {TAG}: iterator fault handler of MoveNext {movenext} (lambda {fault}), then rethrow"
        );
        tree.set(rel, format!("{}{}{}", &s[..i], repl, &s[j..]));
        done += 1;
    }
    let already = SITES.len() as i32 - done;
    Ok((0,
        format!("173: iterator fault handlers: {done} applied, {already} already"),
    ))
}
