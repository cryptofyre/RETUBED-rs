use crate::lib_helpers::{replace_once, resolve_or_literal, resolve_spec};
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Result};
use regex::{NoExpand, Regex};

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

fn patch_firearm_base_shape(tree: &mut SourceTree, rel: &str) -> Result<i32> {
    let mut s = tree.get(rel).unwrap().to_string();
    let scf_re = Regex::new(
        r#"(?m)^\t\t\t(IL_[0-9a-f]+):\n\t\t\t__Rewind\.Effect\("__StackCheckFail\(\)"\);\n\t\t\t__Rewind\.Effect\("__noreturn\(\)"\);\n\t\t\treturn;\n"#,
    )?;
    let scf_caps = scf_re
        .captures(&s)
        .ok_or_else(|| anyhow::anyhow!("245: FirearmBase.Fire StackCheckFail block not found"))?;
    let scf_lbl = scf_caps[1].to_string();
    let scf_repl = format!(
        "\t\t\t{scf_lbl}:\n\t\t\tthrow new InvalidOperationException(\"stack protector\"); {TAG}: unreachable canary trap\n"
    );
    s = scf_re.replace(&s, NoExpand(&scf_repl)).into_owned();

    let ioor_re = Regex::new(&format!(
        r#"(?m)^\t\t\t(IL_[0-9a-f]+):\n\t\t\tif \(__Rewind\.Opaque<long>\("__load8\(\(__undefined\(\) \+ 40L\)\)"\) == \d+L\)\n\t\t\t\{{\n\t\t\t\tthrow new IndexOutOfRangeException\(\);\n\t\t\t\}}\n\t\t\tgoto {scf_lbl};\n"#
    ))?;
    let ioor_caps = ioor_re
        .captures(&s)
        .ok_or_else(|| anyhow::anyhow!("245: FirearmBase.Fire IndexOutOfRange canary block not found"))?;
    let ioor_lbl = ioor_caps[1].to_string();
    let ioor_repl = format!(
        "\t\t\t{ioor_lbl}:\n\t\t\tthrow new IndexOutOfRangeException(); {TAG}: stack-protector check (canary intact)\n"
    );
    s = ioor_re.replace(&s, NoExpand(&ioor_repl)).into_owned();

    let nre_re = Regex::new(&format!(
        r#"(?m)^\t\t\t(IL_[0-9a-f]+):\n\t\t\tif \(\w+ == \d+L\)\n\t\t\t\{{\n\t\t\t\tthrow new NullReferenceException\(\);\n\t\t\t\}}\n\t\t\tgoto {scf_lbl};\n"#
    ))?;
    let nre_caps = nre_re
        .captures(&s)
        .ok_or_else(|| anyhow::anyhow!("245: FirearmBase.Fire NullReference canary block not found"))?;
    let nre_lbl = nre_caps[1].to_string();
    let nre_repl = format!(
        "\t\t\t{nre_lbl}:\n\t\t\tthrow new NullReferenceException(); {TAG}: stack-protector check (canary intact)\n"
    );
    s = nre_re.replace(&s, NoExpand(&nre_repl)).into_owned();

    let load_re = Regex::new(&format!(
        r#"(?m)^\t\t\t(IL_[0-9a-f]+):\n\t\t\t(?:long )?\w+ = __Rewind\.Opaque<long>\("__load8\(\(__undefined\(\) \+ 40L\)\)"\);\n\t\t\tgoto {nre_lbl};\n"#
    ))?;
    let mut load_count = 0usize;
    s = load_re
        .replace_all(&s, |c: &regex::Captures<'_>| {
            load_count += 1;
            format!(
                "\t\t\t{}:\n\t\t\tthrow new NullReferenceException(); {TAG}: stack-protector check (canary intact)\n",
                &c[1]
            )
        })
        .into_owned();
    if load_count != 2 {
        bail!("245: FirearmBase.Fire expected 2 canary load pads, got {load_count}");
    }

    let note_re = Regex::new(
        r#"(?m)^\t\t\t__Rewind\.Note\("4 part\(s\) of this method were not recovered: load: address without a typed base; runtime helper StackCheckFail not translated"\);\n"#,
    )?;
    s = note_re.replace(&s, NoExpand("")).into_owned();

    // Confirm no StackCheckFail or __Rewind placeholders remain in Fire()
    let fire_start = Regex::new(r"(?m)^\t\tpublic (?:unsafe )?void Fire\(")?
        .find(&s)
        .ok_or_else(|| anyhow::anyhow!("245: FirearmBase.Fire() not found"))?
        .start();
    let fire_open = fire_start + s[fire_start..].find('{').unwrap();
    let fire_end = crate::lib_helpers::block_end(&s, fire_open)?;
    let fire_body = &s[fire_start..fire_end];
    if fire_body.contains("StackCheckFail") || fire_body.contains("__Rewind.") {
        bail!("245: FirearmBase.Fire still contains StackCheckFail or __Rewind.");
    }

    tree.set(rel, s);
    Ok(1)
}

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let mut done = 0;

    let fb = "Footlong/Footlong/FirearmBase.cs";
    if let Some(orig) = tree.get(fb) {
        if !orig.contains(TAG) {
            if resolve_spec(
                orig,
                "A1:984:15:0:330:02f41fea0889fe50:3dc10f7647800b2d5bc6c867:2eacc2c7014e7ac1643e1d6b",
            )?
            .is_some()
            {
                done += patch_file(
                    tree,
                    fb,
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
            } else {
                done += patch_firearm_base_shape(tree, fb)?;
            }
        }
    }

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
