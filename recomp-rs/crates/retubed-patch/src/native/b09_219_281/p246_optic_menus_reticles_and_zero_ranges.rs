use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Result};

const TAG: &str = "// REPAIRED (port/REPAIRS.md #246)";
const NOTE10: &str = "__Rewind.Note(\"10 part(s) of this method were not recovered: address computation: array index scale 1 does not match element size 32; a reference used as a number; load: array index scale 1 does not match element size 32\");";
const NOTE4: &str = "__Rewind.Note(\"4 part(s) of this method were not recovered: load: address without a typed base; a reference used as a number; load: address with several index terms\");";
const NOTE6: &str = "__Rewind.Note(\"6 part(s) of this method were not recovered: load: address without a typed base; a reference used as a number; load: address with several index terms\");";

fn lines_sub(s: &str, needle: &str, new_text: &str, what: &str, label: &str) -> Result<String> {
    let nl: Vec<&str> = needle.split('\n').collect();
    let nw: Vec<&str> = if new_text.is_empty() {
        Vec::new()
    } else {
        new_text.split('\n').collect()
    };
    let mut lines: Vec<String> = s.split('\n').map(str::to_string).collect();
    let max_k = lines.len().saturating_sub(nl.len());
    let mut hits = Vec::new();
    for k in 0..=max_k {
        if lines.len() >= nl.len()
            && nl
                .iter()
                .enumerate()
                .all(|(m, target)| lines[k + m].trim() == *target)
        {
            hits.push(k);
        }
    }
    if hits.len() != 1 {
        bail!("246: {label} {what} x{}", hits.len());
    }
    let k = hits[0];
    let ind_len = lines[k].len() - lines[k].trim_start().len();
    let ind = lines[k][..ind_len].to_string();
    let repl: Vec<String> = nw.into_iter().map(|x| format!("{ind}{x}")).collect();
    lines.splice(k..k + nl.len(), repl);
    Ok(lines.join("\n"))
}

fn patch_file(
    tree: &mut SourceTree,
    rel: &str,
    subs: &[(&str, String, &str)],
    label: &str,
) -> Result<i32> {
    if !tree.exists(rel) {
        return Ok(0);
    }
    let mut s = tree.get(rel).unwrap().to_string();
    if s.contains(TAG) {
        return Ok(0);
    }
    for (needle, new_text, what) in subs {
        s = lines_sub(&s, needle, new_text, what, label)?;
    }
    tree.set(rel, s);
    Ok(1)
}

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let mut done = 0;

    done += patch_file(
        tree,
        "Footlong/Footlong/LinkedObjectMenuField_ReflexReticle.cs",
        &[
            (
                "long num11 = __Rewind.Opaque<long>(\"__address(__reference_arithmetic((t92.Reticles + (m48 >> 27))))\");",
                String::new(),
                "element address",
            ),
            (
                concat!(
                    "long bits = __Rewind.Opaque<long>(\"__load8(__address((t93 + 40L)))\");\n",
                    "long bits2 = __Rewind.Opaque<long>(\"__load8(__address((t93 + 48L)))\");\n",
                    "long bits3 = __Rewind.Opaque<long>(\"__load8(__address((t93 + 56L)))\");\n",
                    "ExternalReference<ReflexSightReticle> reticle2 = new ExternalReference<ReflexSightReticle>(__Rewind.Opaque<string>(\"__load8(__address((t93 + 32L)))\"), __Rewind.Reference<string>(bits2), __Rewind.Reference<string>(bits3), __Rewind.Reference<ReflexSightReticle>(bits));",
                ),
                format!(
                    "ExternalReference<ReflexSightReticle> reticle2 = reflexReticleData3.Reticles[(int)(num9 >> 32)]; {TAG}: 32-byte element at Reticles + 0x20 + 32 * index"
                ),
                "element copy",
            ),
            (NOTE10, String::new(), "note"),
        ],
        "LinkedObjectMenuField_ReflexReticle.UpdateUI reticle element",
    )?;

    done += patch_file(
        tree,
        "Footlong/Footlong/LinkedObjectMenuField_ScopeReticle.cs",
        &[
            (
                "long num11 = __Rewind.Opaque<long>(\"__address(__reference_arithmetic((t99.Reticles + (m48 >> 27))))\");",
                String::new(),
                "element address",
            ),
            (
                concat!(
                    "long bits = __Rewind.Opaque<long>(\"__load8(__address((t100 + 40L)))\");\n",
                    "long bits2 = __Rewind.Opaque<long>(\"__load8(__address((t100 + 48L)))\");\n",
                    "long bits3 = __Rewind.Opaque<long>(\"__load8(__address((t100 + 56L)))\");\n",
                    "ExternalReference<ScopeReticle> reticle2 = new ExternalReference<ScopeReticle>(__Rewind.Opaque<string>(\"__load8(__address((t100 + 32L)))\"), __Rewind.Reference<string>(bits2), __Rewind.Reference<string>(bits3), __Rewind.Reference<ScopeReticle>(bits));",
                ),
                format!(
                    "ExternalReference<ScopeReticle> reticle2 = scopeReticleData3.Reticles[(int)(num9 >> 32)]; {TAG}: 32-byte element at Reticles + 0x20 + 32 * index"
                ),
                "element copy",
            ),
            (NOTE10, String::new(), "note"),
        ],
        "LinkedObjectMenuField_ScopeReticle.UpdateUI reticle element",
    )?;

    done += patch_file(
        tree,
        "Footlong/Footlong/IMenuLinkableObject.cs",
        &[
            (
                "int num2 = __Rewind.Opaque<int>(\"__load4(__reference_arithmetic((t52.Ranges + 24L)))\") + -1;",
                format!("int num2 = baseZeroData.Ranges.Length + -1; {TAG}: [Ranges + 0x18]"),
                "setter length",
            ),
            (
                "int value2 = __Rewind.Opaque<int>(\"__load4((__reference_arithmetic((t55.Ranges + (conv.i8(t54) << 2))) + 32L))\");",
                format!("int value2 = BitConverter.SingleToInt32Bits(baseZeroData2.Ranges[num3]); {TAG}: Ranges[clamped index] (0x4D59E8C)"),
                "setter element",
            ),
            (
                "if (rangeIndex2 >= __Rewind.Opaque<int>(\"__load4(__reference_arithmetic((t9.Ranges + 24L)))\"))",
                format!("if (rangeIndex2 >= baseZeroData.Ranges.Length) {TAG}"),
                "Range length 1",
            ),
            (
                "int num = __Rewind.Opaque<int>(\"__load4(__reference_arithmetic((t10.Ranges + 24L)))\");",
                format!("int num = baseZeroData2.Ranges.Length; {TAG}"),
                "Range length 2",
            ),
            (
                "int value = __Rewind.Opaque<int>(\"__load4((__reference_arithmetic((t12.Ranges + (conv.i8(this._rangeIndex) << 2))) + 32L))\");",
                format!("int value = BitConverter.SingleToInt32Bits(baseZeroData3.Ranges[_rangeIndex]); {TAG}: Ranges[_rangeIndex] (0x4D5A8BC)"),
                "Range element",
            ),
            (
                "if (__Rewind.Opaque<int>(\"__load4(__reference_arithmetic((t97.Ranges + 24L)))\") <= num)",
                format!("if (baseZeroData.Ranges.Length <= num) {TAG}"),
                "SetRound length",
            ),
            (
                "float num3 = System.Math.Abs(userSelectedRange - BitConverter.Int32BitsToSingle(__Rewind.Opaque<int>(\"__load4((__reference_arithmetic((t99.Ranges + (m2 << 2))) + 32L))\")));",
                format!("float num3 = System.Math.Abs(userSelectedRange - baseZeroData2.Ranges[num]); {TAG}"),
                "SetRound element",
            ),
            (
                "int num5 = __Rewind.Opaque<int>(\"__load4(__reference_arithmetic((t103.Ranges + 24L)))\") + -1;",
                format!("int num5 = baseZeroData3.Ranges.Length + -1; {TAG}"),
                "SetRound clamp",
            ),
            (NOTE4, String::new(), "setter note"),
            (
                &format!("{NOTE6}\nint rangeIndex = _rangeIndex;"),
                "int rangeIndex = _rangeIndex;".to_string(),
                "Range note",
            ),
            (
                &format!("{NOTE6}\nItemRoundDef property = null;\n_roundIndex = index;"),
                "ItemRoundDef property = null;\n_roundIndex = index;".to_string(),
                "SetRound note",
            ),
        ],
        "IMenuLinkableObject.BaseZeroData ranges",
    )?;

    done += patch_file(
        tree,
        "Footlong/Footlong/LinkedObjectMenuField_BaseZero.cs",
        &[
            (
                "int num = __Rewind.Opaque<int>(\"__load4(__reference_arithmetic((t20.Ranges + 24L)))\") + 1;",
                format!("int num = baseZeroData2.Ranges.Length + 1; {TAG}: [Ranges + 0x18] + 1"),
                "UpdateRanges length",
            ),
            (
                "__Rewind.Note(\"2 part(s) of this method were not recovered: load: address without a typed base; a reference used as a number\");\nbool isBeingDestroyed = _isBeingDestroyed;",
                "bool isBeingDestroyed = _isBeingDestroyed;".to_string(),
                "note",
            ),
        ],
        "LinkedObjectMenuField_BaseZero.UpdateRanges",
    )?;

    Ok((0,
        format!("246: optic menus reticles and zero ranges ({done} file(s))"),
    ))
}
