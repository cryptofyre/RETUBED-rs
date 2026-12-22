use crate::lib_helpers::replace_once;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Result};

const TAG: &str = "// REPAIRED (port/REPAIRS.md #215)";

fn edit(tree: &mut SourceTree, rel: &str, pairs: &[(&str, String, &str)]) -> Result<bool> {
    let mut s = tree
        .get(rel)
        .ok_or_else(|| anyhow::anyhow!("215: missing file {rel}"))?
        .to_string();
    if s.contains(TAG) {
        return Ok(false);
    }
    for (old, new_text, what) in pairs {
        s = replace_once(&s, old, new_text, &format!("215: {rel}: {what}"))?;
    }
    tree.set(rel, s);
    Ok(true)
}

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    if !tree.exists("Footlong/Footlong/StunExplosion.cs") {
        return Ok((0, "215: Footlong not in this tree".into()));
    }
    let mut done = 0i32;

    if edit(
        tree,
        "Footlong/Footlong/StunExplosion.cs",
        &[(
            "\t\t\tlong num12 = 173620904L;\n\
\t\t\tlong num13 = __Rewind.Opaque<long>(\"__load8(m3)\");\n\
\t\t\tif (__Rewind.Opaque<int>(\"__load4((t39 + 228L))\") == 0)\n\
\t\t\t{\n\
\t\t\t\tlong num14 = __Rewind.Opaque<long>(\"__load8(m3)\");\n\
\t\t\t}\n\
\t\t\telse\n\
\t\t\t{\n\
\t\t\t\tlong num14 = num13;\n\
\t\t\t}\n\
\t\t\t__Rewind.Opaque<HashSet<Sosig>>(\"__load8((__load8((m4 + 184L)) + 8L))\").Clear();\n",
            format!("\t\t\t_sosigs.Clear(); {TAG}: statics+0x8 (0x4E41288)\n"),
            "Stun _sosigs.Clear",
        )],
    )? {
        done += 1;
    }

    if edit(
        tree,
        "Footlong/Footlong/CryoExplosion.cs",
        &[(
            "\t\t\tlong num12 = 173582576L;\n\
\t\t\tlong num13 = __Rewind.Opaque<long>(\"__load8(m5)\");\n\
\t\t\tif (__Rewind.Opaque<int>(\"__load4((t63 + 228L))\") == 0)\n\
\t\t\t{\n\
\t\t\t\tlong num14 = __Rewind.Opaque<long>(\"__load8(m5)\");\n\
\t\t\t}\n\
\t\t\telse\n\
\t\t\t{\n\
\t\t\t\tlong num14 = num13;\n\
\t\t\t}\n\
\t\t\t__Rewind.Opaque<HashSet<Sosig>>(\"__load8((__load8((m6 + 184L)) + 56L))\").Clear();\n",
            format!("\t\t\t_sosigs.Clear(); {TAG}: statics+0x38 (0x4E389CC)\n"),
            "Cryo _sosigs.Clear",
        )],
    )? {
        done += 1;
    }

    if edit(
        tree,
        "Footlong/Footlong/ChaffExplosion.cs",
        &[(
            "\t\t\tlong num13 = 173579840L;\n\
\t\t\tlong num14 = __Rewind.Opaque<long>(\"__load8(m4)\");\n\
\t\t\tif (__Rewind.Opaque<int>(\"__load4((t45 + 228L))\") == 0)\n\
\t\t\t{\n\
\t\t\t\tlong num15 = __Rewind.Opaque<long>(\"__load8(m4)\");\n\
\t\t\t}\n\
\t\t\telse\n\
\t\t\t{\n\
\t\t\t\tlong num15 = num14;\n\
\t\t\t}\n\
\t\t\t__Rewind.Opaque<HashSet<Rigidbody>>(\"__load8((__load8((m5 + 184L)) + 8L))\").Clear();\n\
\t\t\t__Rewind.Opaque<HashSet<IDamagableMachine>>(\"__load8((__load8((__load8(m4) + 184L)) + 16L))\").Clear();\n",
            format!(
                "\t\t\t_overlapRBs.Clear(); {TAG}: statics+0x8 (0x4E37760)\n\
\t\t\t_overlapMachines.Clear(); {TAG}: statics+0x10 (0x4E37780)\n"
            ),
            "Chaff Clear",
        )],
    )? {
        done += 1;
    }

    if edit(
        tree,
        "Footlong/Footlong/ForceExplosion.cs",
        &[
            (
                "\t\t\t\t\t\t\t\t\t\tvalue.amount = amount;\n\
\t\t\t\t\t\t\t\t\t\t__Rewind.Effect(\"__Memcpy((__frame() | 4L), __frame(), 264L)\");\n",
                format!(
                    "\t\t\t\t\t\t\t\t\t\tvalue.amount = amount;\n\
\t\t\t\t\t\t\t\t\t\tvalue.source = damageSource; {TAG}: this+0x4C, 0x108 bytes (0x4E4AF1C)\n"
                ),
                "Force DepleteMustard source",
            ),
            (
                "\t\t\t\t\t\t\t\t\t\t\t\tdamage.amount = amount;\n\
\t\t\t\t\t\t\t\t\t\t\t\t__Rewind.Effect(\"__Memcpy((__frame() | 4L), __frame(), 264L)\");\n",
                format!(
                    "\t\t\t\t\t\t\t\t\t\t\t\tdamage.amount = amount;\n\
\t\t\t\t\t\t\t\t\t\t\t\tdamage.source = damageSource; {TAG}: this+0x4C, 0x108 bytes (0x4E4AF84)\n"
                ),
                "Force DamageIntegrity source",
            ),
        ],
    )? {
        done += 1;
    }

    if edit(
        tree,
        "Footlong/Footlong/GravSinkExplosion.cs",
        &[(
            "\t\t\t\t\t\t\t\t\t\t\t\t\tdamage.amount = 100f;\n\
\t\t\t\t\t\t\t\t\t\t\t\t\t__Rewind.Effect(\"__Memset((__frame() | 4L), 0L, 316L)\");\n",
            format!(
                "\t\t\t\t\t\t\t\t\t\t\t\t\tdamage = default(DamageSummary); {TAG}: memset(&damage + 4, 0, 0x13C) after amount (0x4E3A3BC)\n\
\t\t\t\t\t\t\t\t\t\t\t\t\tdamage.amount = 100f;\n"
            ),
            "GravSink damage",
        )],
    )? {
        done += 1;
    }

    let rel = "Footlong/Footlong/LaserTurret.cs";
    let s = tree
        .get(rel)
        .ok_or_else(|| anyhow::anyhow!("215: missing file {rel}"))?
        .to_string();
    if !s.contains(TAG) {
        let old = r#"__Rewind.Effect("__Memset((__frame() | 4L), 0L, 316L)");"#;
        let prev = "damage.amount = damagePerSecond * damagePeriod;";
        if s.matches(old).count() != 1 || s.matches(prev).count() != 1 {
            bail!("215: LaserTurret damage block not found");
        }
        let i = s.find(prev).unwrap();
        let ls = s[..i].rfind('\n').map_or(0, |p| p + 1);
        let ind = &s[ls..i];
        let j = s.find(old).unwrap();
        let je = s[j..]
            .find('\n')
            .map(|d| j + d)
            .ok_or_else(|| anyhow::anyhow!("215: LaserTurret missing newline"))?;
        let i_nl = s[i..]
            .find('\n')
            .map(|d| i + d + 1)
            .ok_or_else(|| anyhow::anyhow!("215: LaserTurret missing newline after prev"))?;
        if s[i_nl..j].trim() != "" {
            bail!("215: LaserTurret block not contiguous");
        }
        let repl = format!(
            "{ind}damage = default(DamageSummary); {TAG}: memset(&damage + 4, 0, 0x13C) after amount (0x4DF66A0)\n{ind}{prev}"
        );
        tree.set(rel, format!("{}{}{}", &s[..ls], repl, &s[je..]));
        done += 1;
    }

    Ok((0,
        format!("215: explosions and laser turret: {done} file(s) patched"),
    ))
}
