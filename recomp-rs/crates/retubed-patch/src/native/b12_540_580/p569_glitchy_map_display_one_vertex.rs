use crate::lib_helpers::block_end;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Result};
use regex::Regex;
use std::collections::BTreeSet;

const N: &str = "569";
const P: &str = "Footlong/Footlong/GlitchyMapDisplay.cs";
const TAG: &str = "// REPAIRED (port/REPAIRS.md #569)";
const W: &str = r"[A-Za-z_]\w*";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let Some(orig) = tree.get(P) else {
        return Ok((0, format!("{N}: GlitchyMapDisplay not in this tree - skipped")));
    };
    if orig.contains(TAG) {
        return Ok((0, format!("{N}: already applied")));
    }

    let re_method = Regex::new(r"private void InitMap\(Renderer \w+\)\s*\{")?;
    let ms: Vec<_> = re_method.find_iter(orig).collect();
    if ms.len() != 1 {
        bail!("{N}: GlitchyMapDisplay.InitMap x{}", ms.len());
    }
    let a = ms[0].end() - 1;
    let b = block_end(orig, a)?;
    let body = &orig[a..b];

    let elem = format!(
        r"(?P<arr>{W})\[(?P<rng>(?:UnityEngine\.)?Random\.Range)\(0, (?P<n>{W})\)\]\.(?P<c>[xyz])"
    );
    let temp_rx = Regex::new(&format!(r"(?m)^(?P<i>[ \t]*)float (?P<t>{W}) = {elem};[ \t]*\n"))?;
    let store_rx = Regex::new(&format!(
        r"(?m)^[ \t]*(?P<dst>{W}\[{W}\]\.{W})\.(?P<d>[xyz]) = {elem};[ \t]*\n"
    ))?;

    let temps: Vec<_> = temp_rx.captures_iter(body).collect();
    let stores: Vec<_> = store_rx.captures_iter(body).collect();
    if temps.len() != 1 || stores.len() != 2 {
        bail!(
            "{N}: expected one temporary and two stores of a random vertex component, found {} and {}",
            temps.len(),
            stores.len()
        );
    }

    let t = &temps[0];
    let tm = t.get(0).unwrap();
    let t_ind = t.name("i").unwrap().as_str();
    let t_name = t.name("t").unwrap().as_str();
    let t_arr = t.name("arr").unwrap().as_str();
    let t_rng = t.name("rng").unwrap().as_str();
    let t_n = t.name("n").unwrap().as_str();
    let t_c = t.name("c").unwrap().as_str();

    let dst_set: BTreeSet<&str> = stores.iter().map(|m| m.name("dst").unwrap().as_str()).collect();
    let mut arr_n_set: BTreeSet<(&str, &str)> = stores
        .iter()
        .map(|m| (m.name("arr").unwrap().as_str(), m.name("n").unwrap().as_str()))
        .collect();
    arr_n_set.insert((t_arr, t_n));
    if dst_set.len() != 1 || arr_n_set.len() != 1 {
        bail!("{N}: the reads do not go to one Vector3 from one array");
    }
    let dst = *dst_set.iter().next().unwrap();

    let mut comps: BTreeSet<&str> = stores.iter().map(|m| m.name("d").unwrap().as_str()).collect();
    comps.insert(t_c);
    let expected_comps: BTreeSet<&str> = ["x", "y", "z"].into_iter().collect();
    if comps != expected_comps
        || stores
            .iter()
            .any(|m| m.name("d").unwrap().as_str() != m.name("c").unwrap().as_str())
    {
        bail!("{N}: the components do not pair up x/y/z");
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
        bail!("{N}: the four statements are not one run");
    };
    let last_start = s1.end() + last.start();
    let last_end = s1.end() + last.end();
    if !body[s1.end()..last_start].trim().is_empty()
        || !(tm.start() < s0.start() && s0.start() < s1.start() && s1.start() < last_start)
    {
        bail!("{N}: the four statements are not one run");
    }

    let re_t_used = crate::lib_helpers::compile_fancy(&format!(r"(?<![\w.]){}\b", regex::escape(t_name)))?;
    if re_t_used.is_match(&body[last_end..])? {
        bail!("{N}: the temporary is used again");
    }

    let idx = "vertexIndex";
    let re_idx = crate::lib_helpers::compile_fancy(&format!(r"(?<![\w.]){idx}\b"))?;
    if re_idx.is_match(body)? {
        bail!("{N}: {idx} already used");
    }

    let new = format!(
        "{t_ind}int {idx} = {t_rng}(0, {t_n}); {TAG}: one vertex (Range 0x4E16E7C), the whole Vector3 (0x4E16EA0)\n{t_ind}{dst} = {t_arr}[{idx}];\n"
    );
    let new_body = format!("{}{}{}", &body[..tm.start()], new, &body[last_end..]);
    let s = format!("{}{}{}", &orig[..a], new_body, &orig[b..]);
    tree.set(P.to_string(), s);
    Ok((
        0,
        format!("{N}: GlitchyMapDisplay.InitMap puts each deterioration spot on one vertex (one Random.Range, the whole vertex)"),
    ))
}
