use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{anyhow, bail, Context, Result};
use regex::Regex;

const TAG: &str = "// REPAIRED (port/REPAIRS.md #116): rodata threshold table";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let p = tree
        .find_by_filename("ContainerHingedLid.cs")
        .ok_or_else(|| anyhow!("116: ContainerHingedLid.cs not found in tree"))?;
    let s = tree
        .get(&p)
        .with_context(|| format!("116: missing {p}"))?
        .to_string();
    if s.contains(TAG) {
        return Ok((0, "116: already applied".to_string()));
    }

    let pat1 = Regex::new(
        r#"int (\w+) = __Rewind\.Opaque<int>\("__load4\(\(\(conv\.u8\(!\(\w+\)\) << 2\) \+ \d+L\)\)"\);(\n[ \t]*bool (\w+) = !isFullyOpen;)"#,
    )?;
    let ms1: Vec<_> = pat1.captures_iter(&s).collect();
    if ms1.len() != 1 {
        bail!("116: open-threshold load x{}", ms1.len());
    }
    let m1 = ms1[0].get(0).unwrap();
    let var1 = &ms1[0][1];
    let tail = &ms1[0][2];
    let flag = ms1[0][3].to_string();
    let s = format!(
        "{}int {var1} = BitConverter.SingleToInt32Bits(isOpen ? 0.01f : 0.02f); {TAG}{tail}{}",
        &s[..m1.start()],
        &s[m1.end()..]
    );

    let pat2 = Regex::new(
        r#"int (\w+) = __Rewind\.Opaque<int>\("__load4\(\(\(conv\.u8\(\w+\) << 2\) \+ \d+L\)\)"\);"#,
    )?;
    let ms2: Vec<_> = pat2.captures_iter(&s).collect();
    if ms2.len() != 1 {
        bail!("116: fully-open-threshold load x{}", ms2.len());
    }
    let m2 = ms2[0].get(0).unwrap();
    let var2 = &ms2[0][1];
    let s = format!(
        "{}int {var2} = BitConverter.SingleToInt32Bits({flag} ? 0.99f : 0.98f); {TAG}{}",
        &s[..m2.start()],
        &s[m2.end()..]
    );

    tree.set(p, s);
    Ok((0, "116: ContainerHingedLid thresholds".to_string()))
}
