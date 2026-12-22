use super::fancy_subn;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Result};
use fancy_regex::Regex as FancyRegex;
use std::sync::LazyLock;

const CALL: &str = "__PortOnCreateForCompiler(ref state); // REPAIRED (port/REPAIRS.md #021): recovered generator set-up, was OnCreateForCompiler";

static WRAPPER: LazyLock<FancyRegex> = LazyLock::new(|| {
    crate::lib_helpers::compile_fancy(&format!(
        r"(?m)^(?<i>[ \t]*)public void OnCreate\(ref SystemState state\)\n\k<i>\{{\n\k<i>\t{}\n\k<i>\}}\n\n?",
        regex::escape(CALL)
    ))
    .unwrap()
});
static EXPLICIT: LazyLock<FancyRegex> = LazyLock::new(|| {
    crate::lib_helpers::compile_fancy(
        r"(?m)^(?<i>[ \t]*)(?<sig>(?:unsafe )?void ISystem\.OnCreate\(ref SystemState state\))\n\k<i>\{\n",
    )
    .unwrap()
});

pub fn run(tree: &mut SourceTree, _ctx: &NativeCtx<'_>) -> Result<(i32, String)> {
    let paths = tree.cs_paths();
    let mut n = 0usize;

    for rel in paths {
        let s = tree.get(&rel).unwrap().to_string();
        if !s.contains(CALL) || !s.contains("void ISystem.OnCreate(ref SystemState state)") {
            continue;
        }
        let (t1, k1) = fancy_subn(&WRAPPER, &s, |_| String::new());
        if k1 != 1 {
            bail!("067: wrapper shape not found in {rel}");
        }
        let (t2, k2) = fancy_subn(&EXPLICIT, &t1, |m| {
            let i = m.name("i").unwrap().as_str();
            let sig = m.name("sig").unwrap().as_str();
            format!(
                "{i}{sig}\n{i}{{\n{i}\t__PortOnCreateForCompiler(ref state); // REPAIRED (port/REPAIRS.md #067): the set-up must run in the OnCreate Entities calls\n"
            )
        });
        if k2 != 1 {
            bail!("067: explicit ISystem.OnCreate not found once in {rel}");
        }
        tree.set(rel, t2);
        n += 1;
    }

    Ok((
        0,
        format!("067: explicit ISystem.OnCreate now runs the query set-up: {n} systems\n"),
    ))
}
