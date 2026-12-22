use crate::lib_helpers::{replace_once, resolve_or_literal};
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Result};

const TAG: &str = "// REPAIRED (port/REPAIRS.md #377)";
const P: &str = "Footlong/SL_Lesson.cs";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let Some(s) = tree.get(P) else {
        return Ok((0, "377: Footlong not in this tree".to_string()));
    };
    if s.contains(TAG) {
        return Ok((0, "377: already applied".to_string()));
    }
    let old_catch =
        "A1:1192:5:0:146:90e6c32c900c3f33:e1e1ac94161e0ddacfd551c2:b4acf6069bb1e58b654b4308";
    let new_catch = format!(
        "\t\t\tcatch (Exception) {TAG}: the landing pad keeps the exception for the finally, which rethrows it\n\
\t\t\t{{\n\
\t\t\t\tenumerator2.Dispose();\n\
\t\t\t\tthrow;\n\
\t\t\t}}\n"
    );
    let s = replace_once(s, old_catch, &new_catch, "377: the loop catch")?;

    let ph_needle = resolve_or_literal(
        &s,
        "A1:1200:1:2:36:a948bf8c9160bbf0:a948bf8c9160bbf0bc865f7d:60bd08aa8a2e2e329a3228d2",
    )?;
    let matches: Vec<&str> = s.split('\n').filter(|l| l.contains(&ph_needle)).collect();
    if matches.len() != 1 {
        bail!("377: the finally placeholder is not there exactly once");
    }
    let line = matches[0];
    let ind_len = line.bytes().take_while(|&b| b == b'\t').count();
    let ind = &line[..ind_len];
    let repl = format!(
        "{ind}enumerator2.Dispose(); {TAG}: the finally lambda 0x40FD770 (List<T>.Enumerator.Dispose)"
    );
    let out = s.replace(line, &repl);
    tree.set(P.to_string(), out);
    Ok((0, "377: SL_Lesson.Update: foreach finally rebuilt".to_string()))
}
