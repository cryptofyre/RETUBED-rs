use crate::lib_helpers::{replace_once, resolve_or_literal};
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::Result;

const P: &str = "Footlong/Footlong/PCG/LootPoint.cs";
const TAG: &str = "// REPAIRED (port/REPAIRS.md #225)";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    if !tree.exists(P) {
        return Ok((0, "225: LootPoint not in the tree".into()));
    }
    let s = tree.get(P).unwrap().to_string();
    if s.contains(TAG) {
        return Ok((0, "225: already applied".into()));
    }

    let start_needle = resolve_or_literal(
        &s,
        "A1:1051:1:2:59:b74332ba2d1be52f:b74332ba2d1be52f3b5c6bcf:988aeb243027bdff6ad80c39",
    )?;
    let end_needle = resolve_or_literal(
        &s,
        "A1:1183:1:2:39:3280f9f4673d0383:3280f9f4673d038324f92b57:0083c7b821edae96c9e37a25",
    )?;
    let i = s
        .find(&start_needle)
        .ok_or_else(|| anyhow::anyhow!("225: AreItemsIntersecting not found"))?;
    let j = s[i..]
        .find(&end_needle)
        .map(|off| i + off)
        .ok_or_else(|| anyhow::anyhow!("225: AreItemsIntersecting not found"))?;

    let mut body = s[i..j].to_string();
    let max_a_new = format!(
        "\t\t\t\t\t\t\t\tnum9 = num13; {TAG}: maxA = the projection when it has no value yet (was a stale local)\n"
    );
    let min_b_new = format!("\t\t\t\t\t\t\t\tnum16 = num19; {TAG}: minB, the same\n");
    let max_b_new = format!("\t\t\t\t\t\t\t\tnum17 = num19; {TAG}: maxB, the same\n");

    body = replace_once(
        &body,
        "\t\t\t\t\t\t\t\tnum9 = num;\n",
        &max_a_new,
        "225: maxA",
    )?;
    body = replace_once(
        &body,
        "A1:1128:2:0:22:958dada3558e4df8:1e68d0d44e76c129cf597e7a:3be418839924baedb814ce8d",
        &min_b_new,
        "225: minB",
    )?;
    body = replace_once(
        &body,
        "A1:1147:2:0:22:b87b427fa541c486:82e32187ddf1f68485a851b7:ca0009860599ec79910b1a17",
        &max_b_new,
        "225: maxB",
    )?;

    let out = format!("{}{}{}", &s[..i], body, &s[j..]);
    tree.set(P, out);
    Ok((0,
        "225: LootPoint.AreItemsIntersecting (maxA / minB / maxB seeds)".into(),
    ))
}
