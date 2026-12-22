use crate::lib_helpers::{compile_fancy, replace_method_anchored, replace_once};
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Result};

const P: &str = "Footlong/Footlong/DamageCalculator.cs";
const TAG: &str = "// REPAIRED (port/REPAIRS.md #212)";

fn index_name(m: &str) -> Result<&'static str> {
    match m {
        "m3" => Ok("num3"),
        "m5" => Ok("num5"),
        "m7" => Ok("num9"),
        _ => bail!("212: unexpected index variable {m}"),
    }
}

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let Some(s) = tree.get(P) else {
        return Ok((0, "212: Footlong not in this tree".into()));
    };
    let mut s = s.to_string();
    if s.contains(TAG) {
        return Ok((0, "212: already applied".into()));
    }

    // 1. per-hit copies: the Effect line is followed by a read of the frame local; index = the method's loop counter
    s = replace_once(
        &s,
        "A1:63:3:0:118:75a390ec81617f54:9492d28a1b85b10d2f3d8581:e23ced3a345966a9d42d7cd2",
        &format!(
            "\t\t\tprojectileEvent = hit.Hits[0]; {TAG}: memmove(frame, Hits.m_Buffer, 0x78)\n\
\t\t\tresult.collider = projectileEvent.HitCollider;\n"
        ),
        "212: HitToDamageSummary",
    )?;

    let pat = compile_fancy(
        r#"(?m)^(\t+)__Rewind\.Effect\("__Memcpy\(__frame\(\), \((?:hit\.Hits\.m_Buffer|m2) \+ \((m\d) \* 120\)\), 120L\)"\);\n(\1.*?\b(projectileEvent\d*)\.\w+;\n)"#,
    )?;
    let mut out = String::with_capacity(s.len() + 1024);
    let mut last = 0usize;
    let mut n = 0usize;
    let mut pos = 0usize;
    while let Ok(Some(caps)) = pat.captures_from_pos(&s, pos) {
        let m = caps.get(0).unwrap();
        let ind = caps.get(1).unwrap().as_str();
        let idx = caps.get(2).unwrap().as_str();
        let nxt = caps.get(3).unwrap().as_str();
        let local = caps.get(4).unwrap().as_str();
        let idx_var = index_name(idx)?;
        out.push_str(&s[last..m.start()]);
        out.push_str(&format!(
            "{ind}{local} = hit.Hits[(int){idx_var}]; {TAG}: memmove(frame, Hits.m_Buffer + i * 0x78, 0x78)\n{nxt}"
        ));
        last = m.end();
        pos = m.end().max(pos + 1);
        n += 1;
    }
    out.push_str(&s[last..]);
    if n != 12 {
        bail!("212: per-hit copies x{n} (expected 12)");
    }
    s = out;

    // the fifth copy in the sosig loop: VelocityAfter
    s = replace_once(
        &s,
        "A1:439:5:0:495:73d5a7435c73dda8:b94407b758d40364808e8dc5:1d9c2485234d3a39044010e1",
        &format!(
            "\t\t\t\t\t\tVector3 velocityAfter = hit.Hits[(int)num9].VelocityAfter; {TAG}: memmove(frame, t53, 0x78), frame+0x20..0x28\n\
\t\t\t\t\t\tb2 = (byte)((!(velocityAfter.x * velocityAfter.x + velocityAfter.y * velocityAfter.y + velocityAfter.z * velocityAfter.z < 0.01f) && BitConverter.Int32BitsToSingle(*(int*)((nint)buffer2 + num9 * 120 + 52)) != 0f) ? b : 0); {TAG}\n"
        ),
        "212: sosig loop velocity",
    )?;

    // 2. CalculateBallisticSosigDamage result
    s = replace_once(
        &s,
        "A1:521:15:0:554:2cb1190ea0d212bb:456c4c824ab0be2c0965cba5:c4d18b0eae145d6db24ca0ea",
        &format!(
            "\t\t\t\tfloat num42;\n\
\t\t\t\tfloat mustardBleed = 0f; {TAG}: +0x150\n\
\t\t\t\tif (0f < num32)\n\
\t\t\t\t{{\n\
\t\t\t\t\tfloat num37 = (float)System.Math.Sqrt(num32 / 0.02f * 0.02f);\n\
\t\t\t\t\tfloat num38 = (float)System.Math.Sqrt(num26 + num25 * num23) * 7.5f + num37 * (float)System.Math.Sqrt(num37) * 3f;\n\
\t\t\t\t\tfloat num39 = (((System.Math.Abs(num38) <= 1f / 0f) & ((~BitConverter.SingleToInt32Bits(num38) & 0x7F800000) != 0)) ? num38 : 0f);\n\
\t\t\t\t\tfloat num40 = num35 * num39;\n\
\t\t\t\t\tfloat num41 = num40 * sosigLinkStats.mustardLossMultiplier;\n\
\t\t\t\t\tnum42 = num41; {TAG}: mustardLossInstant (+0x14C)\n\
\t\t\t\t\tif (num28 != 0)\n\
\t\t\t\t\t{{\n\
\t\t\t\t\t\tmustardBleed = num40 * 0.1f * sosigLinkStats.mustardBleedMultiplier; {TAG}: 0x506526C (0.1 at 0x19AE78C)\n\
\t\t\t\t\t}}\n\
\t\t\t\t}}\n\
\t\t\t\telse\n\
\t\t\t\t{{\n\
\t\t\t\t\tnum42 = 0f;\n\
\t\t\t\t}}\n"
        ),
        "212: mustard block",
    )?;
    s = replace_once(
        &s,
        "A1:538:6:0:179:d14bf3f71b241dd3:bb8520903b291d5dc90f86b5:d2ad86b66cb67e51ac2ca7c7",
        &format!(
            "\t\t\t\tfloat staggerImpulse = ((1f / 0f >= System.Math.Abs(value6) && (~BitConverter.SingleToInt32Bits(value6) & 0x7F800000) != 0) ? value6 : 0f); {TAG}: 0x50652E0..0x5065300\n\
\t\t\t\tresult.summary = HitToDamageSummary(hit); {TAG}: sret = the frame block (0x5065344)\n"
        ),
        "212: stagger / summary",
    )?;
    s = replace_once(
        &s,
        "A1:554:2:0:113:7b0dfed23e7b42f9:1697749dd789db06caaaa092:a60a26b562b7be729f920bd7",
        &format!(
            "\t\t\t\tresult.impactStrengthNormalized = (float)System.Math.Sqrt((num46 < 0f) ? 0f : ((!(1f < num46)) ? num46 : 1f)); {TAG}: +0x158\n"
        ),
        "212: impact strength",
    )?;
    s = replace_once(
        &s,
        "A1:587:3:0:111:b4954c2540963275:1a7087b50abe96ba5e555893:3c8c0d8d0341441f75539dea",
        &format!(
            "\t\t\t\tresult.summary.amount = amount;\n\
\t\t\t\tresult.ignored = false; {TAG}: the 0x15C bytes copied from the frame block (0x506549C)\n\
\t\t\t\tresult.exitWound = (b4 & 1) != 0; {TAG}: +0x141 = the pass-through flag\n\
\t\t\t\tresult.integrityDamage = num36; {TAG}: +0x144\n\
\t\t\t\tresult.staggerDamage = num35 * (staggerImpulse * sosigLinkStats.staggerDamageMultiplier); {TAG}: +0x148\n\
\t\t\t\tresult.mustardLossInstant = num42; {TAG}: +0x14C\n\
\t\t\t\tresult.mustardBleed = mustardBleed; {TAG}: +0x150\n\
\t\t\t\tresult.headTrauma = num35 * (staggerImpulse * sosigLinkStats.headTraumaDamageMultiplier); {TAG}: +0x154\n\
\t\t\t\tresult.hasVisualDamage = true; {TAG}: +0x15C\n"
        ),
        "212: result block",
    )?;

    // 3. CalculateShockwaveSosigDamage
    let new_shock = format!(
        "\t\tpublic static SosigDamage CalculateShockwaveSosigDamage(DamageSummary damage, SosigStatsProfile sosigStats, SosigLinkStatsProfile.SosigLinkStats sosigLinkStats)\n\
\t\t{{\n\
\t\t\t{TAG}: re-lifted from 0x5065968\n\
\t\t\tSosigDamage result = default;\n\
\t\t\tfloat amount = damage.amount;\n\
\t\t\tfloat damageThreshold = sosigStats.DamageThreshold;\n\
\t\t\tif (amount < damageThreshold)\n\
\t\t\t{{\n\
\t\t\t\tresult.ignored = true;\n\
\t\t\t\treturn result;\n\
\t\t\t}}\n\
\t\t\tfloat num = (amount - damageThreshold) / amount;\n\
\t\t\tfloat num2 = amount * num;\n\
\t\t\tresult.summary = damage;\n\
\t\t\tresult.ignored = false;\n\
\t\t\tresult.integrityDamage = num2;\n\
\t\t\tresult.staggerDamage = amount * (num * sosigLinkStats.staggerDamageMultiplier);\n\
\t\t\tresult.headTrauma = amount * (num * sosigLinkStats.headTraumaDamageMultiplier);\n\
\t\t\tfloat num3 = num2 / 115f;\n\
\t\t\tresult.impactStrengthNormalized = (float)System.Math.Sqrt((num3 < 0f) ? 0f : ((!(1f < num3)) ? num3 : 1f));\n\
\t\t\treturn result;\n\
\t\t}}\n"
    );
    s = replace_method_anchored(
        &s,
        "A1:715:1:2:56:180256fde44a37aa:180256fde44a37aabc0c388e:f357ea09175a105cae061a66",
        &new_shock,
        "212: CalculateShockwaveSosigDamage",
    )?;

    if s.contains("__Rewind.Effect(") {
        bail!("212: an Effect is left in DamageCalculator");
    }

    tree.set(P, s);
    Ok((0,
        "212: DamageCalculator per-hit reads, ballistic sosig result, shockwave damage".into(),
    ))
}
