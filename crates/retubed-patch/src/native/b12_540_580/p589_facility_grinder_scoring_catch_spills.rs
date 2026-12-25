use crate::lib_helpers::block_end;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Result};
use regex::{NoExpand, Regex};

const N: &str = "589";
const TAG: &str = "// REPAIRED (port/REPAIRS.md #589)";
const P: &str = "Footlong/Footlong/Facility.cs";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let Some(orig) = tree.get(P) else {
        return Ok((0, format!("{N}: Footlong not in this tree - nothing to do")));
    };
    if orig.contains(TAG) {
        return Ok((0, format!("{N}: already applied")));
    }

    let re_method = Regex::new(r"public void PlayerEnteredGrinderToHub\(\)\s*\{")?;
    let Some(m) = re_method.find(orig) else {
        bail!("{N}: PlayerEnteredGrinderToHub not found");
    };
    let a = m.end() - 1;
    let b = block_end(orig, a)?;
    let mut body = orig[a..b].to_string();

    let rx = Regex::new(
        r#"(?m)^(?P<i>\t+)__Rewind\.Effect\("__store8\(__address\(\(__frame\(\) \+ \([^"]*<< 3\)\)\), e\d+\)"\);\r?\n"#,
    )?;
    let ms: Vec<(usize, usize, String)> = rx
        .captures_iter(&body)
        .map(|c| {
            let full = c.get(0).unwrap();
            (full.start(), full.end(), c["i"].to_string())
        })
        .collect();
    if ms.len() != 2 {
        bail!(
            "{N}: expected two exception stack stores in PlayerEnteredGrinderToHub, found {}",
            ms.len()
        );
    }
    for (start, _, _) in &ms {
        let last_catch = body[..*start].rfind("catch (Exception");
        let last_try = body[..*start].rfind("try");
        if last_catch.is_none() || last_try.is_some_and(|t| last_catch.unwrap() < t) {
            bail!("{N}: a stack store is not inside a catch clause");
        }
    }
    for (start, end, indent) in ms.into_iter().rev() {
        let repl = format!(
            "{indent}{TAG}: the exception-object stack store of this catch dropped\n"
        );
        body.replace_range(start..end, &repl);
    }

    let re_note = Regex::new(
        r#"(?m)^\t+__Rewind\.Note\("6 part\(s\) of this method were not recovered: store: indexed stack access;[^"]*"\);\r?\n"#,
    )?;
    body = re_note.replace(&body, NoExpand("")).into_owned();

    if body.contains("__Rewind.Effect") {
        bail!("{N}: PlayerEnteredGrinderToHub still contains __Rewind.Effect");
    }

    let mut out = String::with_capacity(orig.len() + 64);
    out.push_str(&orig[..a]);
    out.push_str(&body);
    out.push_str(&orig[b..]);
    tree.set(P, out);
    Ok((
        0,
        format!("{N}: Facility.PlayerEnteredGrinderToHub: two catch clauses without their stack stores"),
    ))
}
