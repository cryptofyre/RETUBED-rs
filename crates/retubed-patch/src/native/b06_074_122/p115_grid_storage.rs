use crate::lib_helpers::{regex_replace_once_literal, replace_exact, resolve_or_literal};
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Context, Result};
use regex::Regex;

const TAG: &str = "// REPAIRED (port/REPAIRS.md #115)";
const BITS: &str = "global::Footlong.PortCompat.PortBits_Footlong.Of";
const P: &str = "Footlong/Footlong/GridStorage.cs";

fn tl_re(
    s: &mut String,
    line_regex: &str,
    temp_regex: &str,
    expr: &str,
    tag: &str,
    count: usize,
    done: &mut Vec<String>,
) -> Result<()> {
    let re_line = Regex::new(line_regex)?;
    let re_tok = Regex::new(&format!(
        r#"__Rewind\.Opaque<(long|ulong)>\("__struct_bits\((?:{temp_regex})\)"\)"#
    ))?;
    let mut lines: Vec<String> = s.split('\n').map(String::from).collect();
    let hits: Vec<usize> = lines
        .iter()
        .enumerate()
        .filter(|(_, l)| re_line.is_match(l))
        .map(|(i, _)| i)
        .collect();
    if hits.len() != count {
        bail!("115: {tag}: {} lines match {line_regex:?}", hits.len());
    }
    for i in hits {
        let mut n = 0usize;
        let replaced = re_tok.replace_all(&lines[i], |c: &regex::Captures<'_>| {
            n += 1;
            let typ = &c[1];
            format!("(({typ}){BITS}({expr}))")
        });
        if n == 0 {
            bail!("115: {tag}: no matching __struct_bits on line {}", i + 1);
        }
        lines[i] = format!("{replaced} {TAG}");
    }
    *s = lines.join("\n");
    done.push(tag.to_string());
    Ok(())
}

fn tl(
    s: &mut String,
    needle: &str,
    mapping: &[(&str, &str)],
    tag: &str,
    count: usize,
    done: &mut Vec<String>,
) -> Result<()> {
    let mut lines: Vec<String> = s.split('\n').map(String::from).collect();
    let mut hits = Vec::new();
    for (i, l) in lines.iter().enumerate() {
        let tok = resolve_or_literal(l, needle)?;
        if l.contains(&tok) {
            hits.push(i);
        }
    }
    if hits.len() != count {
        bail!("115: {tag}: {} lines contain {needle:?}", hits.len());
    }
    for i in hits {
        for &(t, expr) in mapping {
            let mut n = 0usize;
            for typ in ["long", "ulong"] {
                let pat = format!("__Rewind.Opaque<{typ}>(\"__struct_bits({t})\")");
                let tok = resolve_or_literal(&lines[i], &pat)?;
                let cnt = lines[i].matches(&tok).count();
                if cnt > 0 {
                    n += cnt;
                    lines[i] = lines[i].replace(&tok, &format!("(({typ}){BITS}({expr}))"));
                }
            }
            if n == 0 {
                bail!("115: {tag}: no {t} on line {}", i + 1);
            }
        }
        lines[i].push(' ');
        lines[i].push_str(TAG);
    }
    *s = lines.join("\n");
    done.push(tag.to_string());
    Ok(())
}

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let mut s = tree
        .get(P)
        .with_context(|| format!("115: missing {P}"))?
        .to_string();
    let mut done = Vec::new();

    tl(
        &mut s,
        "A1:72:1:5:129:b8acf9ffb8b9a3af:b8acf9ffb8b9a3af1b226b1f:b163faf56ae4781873d754c6",
        &[("t1", "vector2Int2"), ("t0", "vector2Int")],
        "GridStored.center",
        1,
        &mut done,
    )?;
    tl(
        &mut s,
        "A1:88:1:264:46:def1771804c2def2:def1771804c2def2bbbb689e:36c8d64784e23d5860299df9",
        &[("t3", "one")],
        "GridStored ctor",
        1,
        &mut done,
    )?;
    tl(
        &mut s,
        "(uint)(rectSize.x + vector2Int.x + -1))",
        &[("t0", "vector2Int")],
        "rectMax",
        1,
        &mut done,
    )?;
    tl(
        &mut s,
        r#"- (__Rewind.Opaque<long>("__struct_bits(t4)") & -4294967296L)) >> 32;"#,
        &[("t4", "one")],
        "overlap checks",
        2,
        &mut done,
    )?;
    tl(
        &mut s,
        "A1:599:1:257:27:a4c65bca9eb51235:a4c65bca9eb51235dabd403a:22110c1735ff0d83445f5c53",
        &[("t12", "rectSize"), ("t11", "rectMin"), ("t13", "one2")],
        "saved-state overlap",
        1,
        &mut done,
    )?;
    tl(
        &mut s,
        "A1:937:1:3:95:c4aa7268587237ec:c4aa7268587237ecf0401210:2a64c09b3ef2e7e3cd8fe1a3",
        &[("t2", "vector2Int")],
        "Expand",
        1,
        &mut done,
    )?;
    tl_re(
        &mut s,
        r#"ulong num2 = num \| \(ulong\)\(__Rewind\.Opaque<long>\("__struct_bits\(t\d+\)"\) << 32\);"#,
        r"t\d+",
        "vector2Int",
        "TryCloseFitInGrid rotation",
        1,
        &mut done,
    )?;
    tl_re(
        &mut s,
        r#"num4 = __Rewind\.Opaque<ulong>\("__struct_bits\(t\d+\)"\);"#,
        r"t\d+",
        "vector2Int",
        "TryCloseFitInGrid size",
        1,
        &mut done,
    )?;
    tl(
        &mut s,
        "A1:1858:1:5:30:8e1c8da32ca7c71e:8e1c8da32ca7c71e52f632c4:2584465bc63c76e287f28549",
        &[("t13", "max"), ("t12", "min")],
        "GetHoveringStored center",
        1,
        &mut done,
    )?;
    tl(
        &mut s,
        "A1:2378:1:35:65:e6870973f5ca2864:e6870973f5ca2864a0e8d13c:9eb341ceba3ce43d14394131",
        &[("t10", "max"), ("t9", "min")],
        "UpdateAnimations center",
        1,
        &mut done,
    )?;
    tl_re(
        &mut s,
        r#"if \(\(__Rewind\.Opaque<long>\("__struct_bits\(t\d+\)"\) & -9223372034707292160L\) != 0L\)"#,
        r"t\d+",
        "rectMin",
        "RestoreState non-negative",
        1,
        &mut done,
    )?;
    tl(
        &mut s,
        "A1:2826:1:7:84:4910fd9ccba58327:4910fd9ccba583276c9db787:2e0eadf6cbc1b6ab2c26d286",
        &[("t8", "cell")],
        "GetNearbyGridStored",
        1,
        &mut done,
    )?;

    // SpringDamp[,] grids
    s = replace_exact(
        &s,
        "A1:865:2:3:134:5ebfe0623670ecba:4dcdf859d96caf407db2e512:9d220a8da1baf6acb88b7df9",
        &format!("gridSclSprings = new SpringDamp[gridSize.x, gridSize.y]; {TAG}"),
        1,
        "115: alloc scl",
    )?;
    done.push("alloc scl".to_string());

    s = replace_exact(
        &s,
        "A1:867:2:3:136:602956d99bc68bdb:b3fced38821f149d436d50b8:c39c149e410bf6d432fdee0e",
        &format!("gridPosSprings = new SpringDamp[gridSize.x, gridSize.y]; {TAG}"),
        1,
        "115: alloc pos",
    )?;
    done.push("alloc pos".to_string());

    s = regex_replace_once_literal(
        &s,
        r#"__Rewind\.Effect\("__store8\(__address\(\(__address\(__reference_arithmetic\(\(t24 [^\n]*"#,
        &format!("array[num3, num5] = springDamp; {TAG}"),
        "115: InitGrid store scl",
    )?;
    s = regex_replace_once_literal(
        &s,
        r#"__Rewind\.Effect\("__store8\(__address\(\(__address\(__reference_arithmetic\(\(t26 [^\n]*"#,
        &format!("array2[num3, num5] = springDamp2; {TAG}"),
        "115: InitGrid store pos",
    )?;
    done.push("InitGrid stores".to_string());

    s = regex_replace_once_literal(
        &s,
        r#"__Rewind\.Opaque<SpringDamp>\("__load8\(__address\(\(__address\(__reference_arithmetic\(\(t8 [^"]*"\)\.Reset\(1f\);"#,
        &format!("array[num2, num4].Reset(1f); {TAG}"),
        "115: ResetSprings scl",
    )?;
    s = regex_replace_once_literal(
        &s,
        r#"__Rewind\.Opaque<SpringDamp>\("__load8\(__address\(\(__address\(__reference_arithmetic\(\(t9 [^"]*"\)\.Reset\(0f\);"#,
        &format!("array2[num2, num4].Reset(0f); {TAG}"),
        "115: ResetSprings pos",
    )?;
    done.push("ResetSprings".to_string());

    let reps = [
        (
            r#"long bits = __Rewind\.Opaque<long>\("__load8\(__address\(\(__address\(__reference_arithmetic\(\(t25 [^\n]*"#,
            format!("SpringDamp bits = array[cell.x, cell.y]; {TAG}"),
        ),
        (
            r"__Rewind\.Reference<SpringDamp>\(bits\)\.Update\(",
            "bits.Update(".to_string(),
        ),
        (
            r#"long bits2 = __Rewind\.Opaque<long>\("__load8\(__address\(\(__address\(__reference_arithmetic\(\(t27 [^\n]*"#,
            format!("SpringDamp bits2 = array2[cell.x, cell.y]; {TAG}"),
        ),
        (
            r"__Rewind\.Reference<SpringDamp>\(bits2\)\.Update\(",
            "bits2.Update(".to_string(),
        ),
        (
            r#"__Rewind\.Opaque<SpringDamp>\("__load8\(__address\(\(__address\(__reference_arithmetic\(\(t29 [^"]*"\)\.Position"#,
            "array3[cell.x, cell.y].Position".to_string(),
        ),
        (
            r#"__Rewind\.Opaque<SpringDamp>\("__load8\(__address\(\(__address\(__reference_arithmetic\(\(t31 [^"]*"\)\.Position"#,
            "array4[cell.x, cell.y].Position".to_string(),
        ),
    ];
    for (pat, new_text) in reps {
        s = regex_replace_once_literal(&s, pat, &new_text, "115: UpdateAnimations")?;
    }
    done.push("UpdateAnimations springs".to_string());

    let left = Regex::new(r"__Rewind\.(?:Opaque|Effect|Reference)")?
        .find_iter(&s)
        .count();
    tree.set(P, s);
    Ok((0,
        format!(
            "115: GridStorage: {} repairs; __Rewind placeholders left: {left}",
            done.len()
        ),
    ))
}
