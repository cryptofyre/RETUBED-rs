use crate::lib_helpers::block_end;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Result};
use regex::{NoExpand, Regex};

const N: &str = "567";
const P: &str = "Footlong/Footlong/RelayBox.cs";
const TAG: &str = "// REPAIRED (port/REPAIRS.md #567)";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let Some(orig) = tree.get(P) else {
        return Ok((0, format!("{N}: RelayBox not in this tree - skipped")));
    };
    if orig.contains(TAG) {
        return Ok((0, format!("{N}: already applied")));
    }

    let re_method = Regex::new(r"public IEnumerator PopulateRelaysIE\(\)\s*\{")?;
    let ms: Vec<_> = re_method.find_iter(orig).collect();
    if ms.len() != 1 {
        bail!("{N}: RelayBox.PopulateRelaysIE x{}", ms.len());
    }
    let a = ms[0].end() - 1;
    let b = block_end(orig, a)?;
    let body = &orig[a..b];

    let re_drop = Regex::new(
        r"(?m)^(?P<i>[ \t]*)(?P<rng>(?:UnityEngine\.)?Random\.Range)\(0, (?P<arr>\w+)\.Length\);[ \t]*\n",
    )?;
    let drops: Vec<_> = re_drop.captures_iter(body).collect();
    if drops.len() != 1 {
        bail!(
            "{N}: expected one Random.Range statement whose value is dropped, found {}",
            drops.len()
        );
    }
    let d = &drops[0];
    let dm = d.get(0).unwrap();
    let ind = d.name("i").unwrap().as_str();
    let rng = d.name("rng").unwrap().as_str();
    let arr = d.name("arr").unwrap().as_str();

    let read_rx = Regex::new(&format!(
        r"{}\[{}\(0, {}\.Length\)\]",
        regex::escape(arr),
        regex::escape(rng),
        regex::escape(arr)
    ))?;
    let uses = read_rx.find_iter(&body[dm.end()..]).count();
    if uses != 4 {
        bail!(
            "{N}: expected four element reads with their own Random.Range (free test, position, rotation, parent), found {uses}"
        );
    }

    let idx = "socketIndex";
    let re_idx = crate::lib_helpers::compile_fancy(&format!(r"(?<![\w.]){idx}\b"))?;
    if re_idx.is_match(body)? {
        bail!("{N}: {idx} already used");
    }

    let repl = format!("{arr}[{idx}]");
    let replaced_tail = read_rx
        .replace_all(&body[dm.end()..], NoExpand(repl.as_str()))
        .into_owned();
    let new_body = format!(
        "{}{ind}int {idx} = {rng}(0, {arr}.Length); {TAG}: one socket (Range 0x4CEB904) for the test, the pose, and the parent\n{replaced_tail}",
        &body[..dm.start()]
    );
    let s = format!("{}{}{}", &orig[..a], new_body, &orig[b..]);
    tree.set(P.to_string(), s);
    Ok((
        0,
        format!("{N}: RelayBox.PopulateRelaysIE uses one random socket per relay (test, position, rotation, parent)"),
    ))
}
