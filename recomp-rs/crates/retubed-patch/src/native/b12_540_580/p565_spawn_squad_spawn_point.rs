use crate::lib_helpers::block_end;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Result};
use regex::Regex;
use std::collections::BTreeSet;

const N: &str = "565";
const P: &str = "Footlong/Footlong/LevelLayoutUtils.cs";
const TAG: &str = "// REPAIRED (port/REPAIRS.md #565)";
const W: &str = r"[A-Za-z_]\w*";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let Some(orig) = tree.get(P) else {
        return Ok((0, format!("{N}: LevelLayoutUtils not in this tree - skipped")));
    };
    if orig.contains(TAG) {
        return Ok((0, format!("{N}: already applied")));
    }

    let re_method = Regex::new(
        r"public static void SpawnSquad\(\w+ \w+, \w+ \w+, Vector3\[\] (?P<pts>\w+), int \w+\)\s*\{",
    )?;
    let ms: Vec<_> = re_method.captures_iter(orig).collect();
    if ms.len() != 1 {
        bail!("{N}: LevelLayoutUtils.SpawnSquad x{}", ms.len());
    }
    let m0 = ms[0].get(0).unwrap();
    let pts = ms[0].name("pts").unwrap().as_str();
    let a = m0.end() - 1;
    let b = block_end(orig, a)?;
    let body = &orig[a..b];

    let epts = regex::escape(pts);
    let elem = format!(r"{epts}\[(?P<rnd>{W})\.Next\(0, {epts}\.Length\)\]\.(?P<c>[xyz])");
    let temp_rx = Regex::new(&format!(r"(?m)^(?P<i>[ \t]*)float (?P<t>{W}) = {elem};[ \t]*\n"))?;
    let store_rx = Regex::new(&format!(r"(?m)^[ \t]*(?P<dst>{W}\.{W})\.(?P<d>[xyz]) = {elem};[ \t]*\n"))?;

    let temps: Vec<_> = temp_rx.captures_iter(body).collect();
    let stores: Vec<_> = store_rx.captures_iter(body).collect();
    if temps.len() != 1 || stores.len() != 2 {
        bail!(
            "{N}: expected one temporary and two stores of a random route point component, found {} and {}",
            temps.len(),
            stores.len()
        );
    }

    let t = &temps[0];
    let tm = t.get(0).unwrap();
    let t_ind = t.name("i").unwrap().as_str();
    let t_name = t.name("t").unwrap().as_str();
    let t_rnd = t.name("rnd").unwrap().as_str();
    let t_c = t.name("c").unwrap().as_str();

    let dst_set: BTreeSet<&str> = stores.iter().map(|m| m.name("dst").unwrap().as_str()).collect();
    let mut rnd_set: BTreeSet<&str> = stores.iter().map(|m| m.name("rnd").unwrap().as_str()).collect();
    rnd_set.insert(t_rnd);
    if dst_set.len() != 1 || rnd_set.len() != 1 {
        bail!("{N}: the reads do not go to one Vector3 field from one Random ({dst_set:?}, {rnd_set:?})");
    }
    let dst = *dst_set.iter().next().unwrap();
    let rnd = *rnd_set.iter().next().unwrap();

    let mut comps: BTreeSet<&str> = stores.iter().map(|m| m.name("d").unwrap().as_str()).collect();
    comps.insert(t_c);
    let expected_comps: BTreeSet<&str> = ["x", "y", "z"].into_iter().collect();
    if comps != expected_comps
        || stores
            .iter()
            .any(|m| m.name("d").unwrap().as_str() != m.name("c").unwrap().as_str())
    {
        bail!("{N}: the components read and stored do not pair up x/y/z ({comps:?})");
    }

    let s0 = stores[0].get(0).unwrap();
    let s1 = stores[1].get(0).unwrap();
    let re_last = Regex::new(&format!(
        r"(?m)^[ \t]*{}\.{} = {};[ \t]*\n",
        regex::escape(dst),
        t_c,
        regex::escape(t_name)
    ))?;
    let Some(last) = re_last.find(&body[s1.end()..]) else {
        bail!("{N}: no store of the temporary right after the component stores");
    };
    let last_start = s1.end() + last.start();
    let last_end = s1.end() + last.end();
    if !body[s1.end()..last_start].trim().is_empty() {
        bail!("{N}: no store of the temporary right after the component stores");
    }

    let start = tm.start();
    let end = last_end;
    let re_t_used = crate::lib_helpers::compile_fancy(&format!(r"(?<![\w.]){}\b", regex::escape(t_name)))?;
    if !(start < s0.start() && s0.start() < s1.start() && s1.start() < end)
        || re_t_used.is_match(&body[end..])?
    {
        bail!("{N}: the four statements are not one run, or the temporary is used again");
    }

    let idx = "spawnPointIndex";
    let re_idx = crate::lib_helpers::compile_fancy(&format!(r"(?<![\w.]){idx}\b"))?;
    if re_idx.is_match(body)? {
        bail!("{N}: {idx} already used");
    }

    let new = format!(
        "{t_ind}int {idx} = {rnd}.Next(0, {pts}.Length); {TAG}: one route point, one Next (0x4D8B64C), the whole Vector3 (0x4D8B670)\n{t_ind}{dst} = {pts}[{idx}];\n"
    );
    let new_body = format!("{}{}{}", &body[..start], new, &body[end..]);
    let s = format!("{}{}{}", &orig[..a], new_body, &orig[b..]);
    tree.set(P.to_string(), s);
    Ok((
        0,
        format!("{N}: LevelLayoutUtils.SpawnSquad spawns the squad on one point of its route (one Random.Next, the whole point)"),
    ))
}
