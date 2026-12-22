use crate::lib_helpers::{replace_once, resolve_or_literal};
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Result};

const TAG: &str = "// REPAIRED (port/REPAIRS.md #374)";
const P: &str = "Footlong/Footlong/BackgroundFader.cs";
const I7: &str = "\t\t\t\t\t\t\t";
const STATIC: &str = "__Rewind.Opaque<long>(\"__load8((__load8(173627352L) + 184L))\");";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let Some(s) = tree.get(P).map(str::to_string) else {
        return Ok((0, "374: Footlong not in this tree".to_string()));
    };
    if s.contains(TAG) {
        return Ok((0, "374: already applied".to_string()));
    }

    let edits = [
        (
            format!(
                "{I7}long num36 = {STATIC}\n\
{I7}localPosition.x = BitConverter.Int32BitsToSingle(__Rewind.Opaque<int>(\"__load4(t95)\"));\n\
{I7}localPosition.y = BitConverter.Int32BitsToSingle(__Rewind.Opaque<int>(\"__load4((t95 + 4L))\"));\n\
{I7}localPosition.z = BitConverter.Int32BitsToSingle(__Rewind.Opaque<int>(\"__load4((t95 + 8L))\"));\n"
            ),
            format!("{I7}localPosition = Vector3.zero; {TAG}: Vector3 statics +0 (0x4C64CDC)\n"),
        ),
        (
            format!(
                "{I7}long num44 = {STATIC}\n\
{I7}long num45 = __Rewind.Opaque<long>(\"__load8(t107)\");\n\
{I7}int value = (int)num45;\n\
{I7}int value2 = (int)((ulong)num45 >> 32);\n\
{I7}int value3 = __Rewind.Opaque<int>(\"__load4((t107 + 8L))\");\n"
            ),
            format!(
                "{I7}Vector3 zero = Vector3.zero; {TAG}: Vector3 statics +0 (0x4C64DF4)\n\
{I7}int value = BitConverter.SingleToInt32Bits(zero.x);\n\
{I7}int value2 = BitConverter.SingleToInt32Bits(zero.y);\n\
{I7}int value3 = BitConverter.SingleToInt32Bits(zero.z);\n"
            ),
        ),
        (
            format!(
                "{I7}long num46 = {STATIC}\n\
{I7}long num47 = __Rewind.Opaque<long>(\"__load8(t117)\");\n\
{I7}localPosition2.x = x + (BitConverter.Int32BitsToSingle((int)num47) - x) * num43;\n\
{I7}localPosition2.y = y + (BitConverter.Int32BitsToSingle((int)((ulong)num47 >> 32)) - y) * num43;\n\
{I7}localPosition2.z = num43 * BitConverter.Int32BitsToSingle(__Rewind.Opaque<int>(\"__load4((t117 + 8L))\")) + 0f;\n"
            ),
            format!(
                "{I7}Vector3 zero2 = Vector3.zero; {TAG}: Vector3 statics +0 (0x4C64E60)\n\
{I7}localPosition2.x = x + (zero2.x - x) * num43;\n\
{I7}localPosition2.y = y + (zero2.y - y) * num43;\n\
{I7}localPosition2.z = num43 * zero2.z + 0f;\n"
            ),
        ),
        (
            format!(
                "{I7}long num48 = {STATIC}\n\
{I7}long num49 = __Rewind.Opaque<long>(\"__load8(t124)\");\n"
            ),
            format!("{I7}Vector3 zero3 = Vector3.zero; {TAG}: Vector3 statics +0 (0x4C64F48)\n"),
        ),
        (
            format!(
                "{I7}localPosition3.x = x2 + (BitConverter.Int32BitsToSingle((int)num49) - x2) * num50;\n\
{I7}localPosition3.y = y2 + (BitConverter.Int32BitsToSingle((int)((ulong)num49 >> 32)) - y2) * num50;\n\
{I7}localPosition3.z = num50 * BitConverter.Int32BitsToSingle(__Rewind.Opaque<int>(\"__load4((t124 + 8L))\")) + 0f;\n"
            ),
            format!(
                "{I7}localPosition3.x = x2 + (zero3.x - x2) * num50;\n\
{I7}localPosition3.y = y2 + (zero3.y - y2) * num50;\n\
{I7}localPosition3.z = num50 * zero3.z + 0f;\n"
            ),
        ),
    ];

    let mut s = s;
    for (old, new) in &edits {
        s = replace_once(&s, old, new, "374: expected text not found once")?;
    }

    let line_needle = resolve_or_literal(
        &s,
        "A1:276:1:0:50:03f5495a0b9b1c1d:03f5495a0b9b1c1d84ecd713:307a0ac51609498683a0ea93",
    )?;
    let ph_needle = resolve_or_literal(
        &s,
        "A1:276:1:21:19:03f5495a0b9b1c1d:03f5495a0b9b1c1d84ecd713:7c16ac0c37d2cdf7ffc9a4af",
    )?;
    let Some(i) = s.find(&line_needle) else {
        bail!("374: fault placeholder not found");
    };
    if s.matches(&ph_needle).count() != 1 {
        bail!("374: fault placeholder not found");
    }
    let Some(j_rel) = s[i..].find('\n') else {
        bail!("374: fault placeholder line has no newline");
    };
    let j = i + j_rel;
    let out = format!(
        "{}\t\t\t\t((System.IDisposable)this).Dispose(); {TAG}: fault handler (lambda 0x4102AF4 = Dispose 0x4C64AA8){}",
        &s[..i],
        &s[j..]
    );
    tree.set(P.to_string(), out);
    Ok((
        0,
        "374: BackgroundFader.DoFadeBackgrounds scrolls from Vector3.zero".to_string(),
    ))
}
