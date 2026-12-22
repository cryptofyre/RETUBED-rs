use crate::lib_helpers::replace_once;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::Result;

const TAG: &str = "// REPAIRED (port/REPAIRS.md #216)";

fn edit(tree: &mut SourceTree, rel: &str, pairs: &[(&str, String, &str)]) -> Result<bool> {
    let mut s = tree
        .get(rel)
        .ok_or_else(|| anyhow::anyhow!("216: missing file {rel}"))?
        .to_string();
    if s.contains(TAG) {
        return Ok(false);
    }
    for (old, new_text, what) in pairs {
        s = replace_once(&s, old, new_text, &format!("216: {rel}: {what}"))?;
    }
    tree.set(rel, s);
    Ok(true)
}

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    if !tree.exists("Footlong/Footlong/WeenieComponent.cs") {
        return Ok((0, "216: Footlong not in this tree".into()));
    }
    let mut done = 0i32;

    if edit(
        tree,
        "Footlong/Footlong/WeenieComponent.cs",
        &[
            (
                "\t\t\t\t\t__Rewind.Effect(\"__Memcpy(__frame(), (*hit.Hits.m_Buffer + (m2 * 120)), 120L)\");\n",
                format!(
                    "\t\t\t\t\tprojectileEvent = hit.Hits[(int)num2]; {TAG}: memmove(frame, buffer + i * 0x78, 0x78)\n"
                ),
                "momentum copy",
            ),
            (
                "A1:85:2:0:19:89746691045c86ab:b6203c8adab2222ee6d0b7bc:9b85642089da2f5923c090b1",
                format!(
                    "\t\t\tdamageSummary.source = hit.Source.Source; {TAG}: get_Source -> memcpy(summary + 4, 0x108)\n"
                ),
                "source",
            ),
        ],
    )? {
        done += 1;
    }

    if edit(
        tree,
        "Footlong/Footlong/SosigWearableDamageTransfer.cs",
        &[
            (
                "A1:49:2:0:56:8376b9dd1b6a3440:897baaa4f6f329cf4d9ac5e6:4913088fa8b2ebb482380bce",
                format!(
                    "\t\t\t\t\tVector3 velocityAfter = hit.Hits[(int)num4].VelocityAfter; {TAG}: memmove(frame, t16, 0x78), frame+0x20..0x28\n"
                ),
                "scan copy",
            ),
            (
                "A1:54:4:0:332:a1abf4a4ff3a30a4:f61cb06959273685b4fa2c9e:53de091783916b04edf4c6ef",
                format!(
                    "\t\t\t\t\tfloat num6 = velocityAfter.x * velocityAfter.x + velocityAfter.y * velocityAfter.y + velocityAfter.z * velocityAfter.z; {TAG}\n"
                ),
                "scan length",
            ),
            (
                "A1:89:2:0:54:e3c22e2ad9ffabce:0df0ea464f5810ae75126add:73540eec0f30dcc9b13a240b",
                format!(
                    "\t\t\tprojectileEvent = hit.Hits[num10]; {TAG}: memmove(frame, t30, 0x78) for get_Position\n"
                ),
                "chosen copy",
            ),
        ],
    )? {
        done += 1;
    }

    for (rel, src) in [
        ("Footlong/Footlong/BleedStatusEffect.cs", "bleeding"),
        ("Footlong/Footlong/HurtingStatusEffect.cs", "unknown"),
    ] {
        let name_old = format!("\t\t\t\t_ = (FixedString128Bytes){src}.ID;\n");
        let name_new = format!(
            "\t\t\t\tdamage.source.name = (FixedString128Bytes){src}.ID; {TAG}: memcpy(summary + 0xC, name, 0x80)\n"
        );
        if edit(
            tree,
            rel,
            &[
                (
                    "\t\t\t__Rewind.Effect(\"__Memset(__frame(), 0L, 316L)\");\n",
                    format!(
                        "\t\t\t{TAG}: memset(summary + 4, 0, 0x13C) - `damage` is default\n"
                    ),
                    "memset",
                ),
                (name_old.as_str(), name_new, "name"),
                (
                    "\t\t\t\t\t__Rewind.Effect(\"__Memcpy(__frame(), __frame(), 316L)\");\n",
                    format!(
                        "\t\t\t\t\t{TAG}: memcpy(arg + 4, block, 0x13C) - `damage` already holds it\n"
                    ),
                    "copy",
                ),
            ],
        )? {
            done += 1;
        }
    }

    Ok((0, format!("216: {done} file(s) patched")))
}
