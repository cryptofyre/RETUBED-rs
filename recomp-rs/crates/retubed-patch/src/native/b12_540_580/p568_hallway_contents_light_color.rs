use crate::lib_helpers::block_end;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Result};
use regex::Regex;

const N: &str = "568";
const P: &str = "Footlong/Footlong/HallwayContents.cs";
const TAG: &str = "// REPAIRED (port/REPAIRS.md #568)";
const W: &str = r"[A-Za-z_]\w*";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let Some(orig) = tree.get(P) else {
        return Ok((0, format!("{N}: HallwayContents not in this tree - skipped")));
    };
    if orig.contains(TAG) {
        return Ok((0, format!("{N}: already applied")));
    }

    let re_method = Regex::new(
        r"public void SpawnInvisibleLights\(GeneratedLevel \w+, \w+ \w+, int \w+\)\s*\{",
    )?;
    let ms: Vec<_> = re_method.find_iter(orig).collect();
    if ms.len() != 1 {
        bail!("{N}: HallwayContents.SpawnInvisibleLights x{}", ms.len());
    }
    let a = ms[0].end() - 1;
    let b = block_end(orig, a)?;
    let mut body = orig[a..b].to_string();

    let rx = Regex::new(&format!(
        r"(?m)^(?P<i>[ \t]*)float (?P<v>{W}) = (?P<arr>{W})\[(?P<rnd>{W})\.Next\(0, (?P<arr2>{W})\.Length\)\]\.(?P<c>[rgba]);[ \t]*\n"
    ))?;
    let mut reads = Vec::new();
    for c in rx.captures_iter(&body) {
        let arr = c.name("arr").unwrap().as_str();
        let arr2 = c.name("arr2").unwrap().as_str();
        if arr != arr2 {
            continue;
        }
        let m0 = c.get(0).unwrap();
        reads.push((
            m0.start(),
            m0.end(),
            c.name("i").unwrap().as_str().to_string(),
            c.name("v").unwrap().as_str().to_string(),
            arr.to_string(),
            c.name("rnd").unwrap().as_str().to_string(),
            c.name("c").unwrap().as_str().to_string(),
        ));
    }

    let channels: Vec<&str> = reads.iter().map(|r| r.6.as_str()).collect();
    let same_pair = reads
        .first()
        .is_some_and(|first| reads.iter().all(|r| r.4 == first.4 && r.5 == first.5));
    if reads.len() != 4 || channels != ["r", "g", "b", "a"] || !same_pair {
        bail!(
            "{N}: expected the four channel reads r, g, b, a of one random color, found {channels:?}"
        );
    }
    for w in reads.windows(2) {
        if !body[w[0].1..w[1].0].trim().is_empty() {
            bail!("{N}: the four channel reads are not one run");
        }
    }

    let arr = &reads[0].4;
    let rnd = &reads[0].5;
    let ind = &reads[0].2;
    let names: Vec<&str> = reads.iter().map(|r| r.3.as_str()).collect();

    let use_rx = Regex::new(&format!(
        r"(?P<lhs>{W}\.color) = new Color\({}, {}, {}, {}\);",
        regex::escape(names[0]),
        regex::escape(names[1]),
        regex::escape(names[2]),
        regex::escape(names[3])
    ))?;
    let uses: Vec<_> = use_rx.captures_iter(&body[reads[3].1..]).collect();
    if uses.len() != 1 {
        bail!(
            "{N}: no single new Color(r, g, b, a) of the four reads after them ({})",
            uses.len()
        );
    }
    let um = uses[0].get(0).unwrap();
    let u_start = reads[3].1 + um.start();
    let u_end = reads[3].1 + um.end();
    let u_lhs = uses[0].name("lhs").unwrap().as_str().to_string();

    for v in &names {
        let re_v = crate::lib_helpers::compile_fancy(&format!(r"(?<![\w.]){}\b", regex::escape(v)))?;
        let n_occ = re_v.find_iter(&body).count();
        if n_occ != 2 {
            bail!("{N}: {v} is used elsewhere");
        }
    }

    let idx = "colorIndex";
    let re_idx = crate::lib_helpers::compile_fancy(&format!(r"(?<![\w.]){idx}\b"))?;
    if re_idx.is_match(&body)? {
        bail!("{N}: {idx} already used");
    }

    body.replace_range(u_start..u_end, &format!("{u_lhs} = {arr}[{idx}];"));
    let new_head = format!(
        "{ind}int {idx} = {rnd}.Next(0, {arr}.Length); {TAG}: one Next (0x4D81800), the whole Color (ldr q0 0x4D81814)\n"
    );
    body.replace_range(reads[0].0..reads[3].1, &new_head);

    let s = format!("{}{}{}", &orig[..a], body, &orig[b..]);
    tree.set(P.to_string(), s);
    Ok((
        0,
        format!("{N}: HallwayContents.SpawnInvisibleLights gives each light one palette color (one Next, the whole Color)"),
    ))
}
