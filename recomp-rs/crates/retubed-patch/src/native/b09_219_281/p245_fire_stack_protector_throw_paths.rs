use crate::lib_helpers::{replace_once, resolve_or_literal};
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::Result;

const TAG: &str = "// REPAIRED (port/REPAIRS.md #245)";

fn patch_file(
    tree: &mut SourceTree,
    rel: &str,
    subs: &[(&str, String, &str)],
    label_spec: &str,
) -> Result<i32> {
    if !tree.exists(rel) {
        return Ok(0);
    }
    let mut s = tree.get(rel).unwrap().to_string();
    if s.contains(TAG) {
        return Ok(0);
    }
    let label = resolve_or_literal(&s, label_spec)?;
    for (old, new, what) in subs {
        s = replace_once(&s, old, new, &format!("245: {label} {what}"))?;
    }
    tree.set(rel, s);
    Ok(1)
}

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let mut done = 0;

    done += patch_file(
        tree,
        "Footlong/Footlong/FirearmBase.cs",
        &[
            (
                "A1:984:15:0:330:02f41fea0889fe50:3dc10f7647800b2d5bc6c867:2eacc2c7014e7ac1643e1d6b",
                format!(
                    "\t\t\tIL_1d23:\n\t\t\tthrow new NullReferenceException(); {TAG}: stack-protector check (canary intact) then bl 0x48A13D8\n"
                ),
                "IL_1d23",
            ),
            (
                "A1:1232:4:0:97:139c8b2e755418af:93765a32c3b3e837cd2e5cdb:210aacc11e56a0f40fbca237",
                format!(
                    "\t\t\tIL_1cda:\n\t\t\tthrow new NullReferenceException(); {TAG}: stack-protector check (canary intact) then bl 0x48A13D8\n"
                ),
                "IL_1cda",
            ),
            (
                "A1:1311:7:0:169:252a6823bca9daf4:0028d30756b1b4581f9acb16:8367f558f0bebf2883cef48e",
                format!(
                    "\t\t\tIL_1d01:\n\t\t\tthrow new IndexOutOfRangeException(); {TAG}: stack-protector check (canary intact) then bl 0x48A13E0\n"
                ),
                "IL_1d01",
            ),
            (
                "A1:197:2:0:147:801f9d31ec40b1e8:d9ff79f927274af2978fe878:038b7947dfeeec379180ac9b",
                String::new(),
                "note",
            ),
        ],
        "A1:162:1:47:16:50437500e5d8daab:50437500e5d8daab30242be6:650e522d9a1f4a152fa7aaa0",
    )?;

    done += patch_file(
        tree,
        "Footlong/Footlong/SimpleGun.cs",
        &[
            (
                "A1:325:4:0:101:6c59a6bf5d6f2265:02f3a54a331703d798095b65:4292e677bf29ad48005eff70",
                format!(
                    "\t\t\tIL_05a5:\n\t\t\tthrow new NullReferenceException(); {TAG}: stack-protector check (canary intact) then bl 0x48A13D8\n"
                ),
                "IL_05a5",
            ),
            (
                "A1:478:12:0:284:dcab7aa39f49c49c:ad1e154582d4e31d0856e1ac:9b664e4c046fb4d569b556d1",
                format!(
                    "\t\t\tIL_0391:\n\t\t\tthrow new NullReferenceException(); {TAG}: stack-protector check (canary intact) then bl 0x48A13D8\n"
                ),
                "IL_0391",
            ),
            (
                "\t\t\t__Rewind.Note(\"3 part(s) of this method were not recovered: load: address without a typed base; runtime helper StackCheckFail not translated\");\n",
                String::new(),
                "note",
            ),
        ],
        "SimpleGun.Fire",
    )?;

    Ok((0, format!("245: stack-protector throw paths ({done} file(s))")))
}
