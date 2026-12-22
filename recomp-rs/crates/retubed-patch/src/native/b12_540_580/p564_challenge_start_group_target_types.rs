use crate::lib_helpers::block_end;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Result};
use regex::Regex;

const N: &str = "564";
const P: &str = "Footlong/Challenge.cs";
const TAG: &str = "// REPAIRED (port/REPAIRS.md #564)";
const W: &str = r"[A-Za-z_]\w*";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let Some(orig) = tree.get(P) else {
        return Ok((0, format!("{N}: Challenge not in this tree - skipped")));
    };
    if orig.contains(TAG) {
        return Ok((0, format!("{N}: already applied")));
    }

    let re_method = Regex::new(r"private void StartGroup\(int \w+\)\s*\{")?;
    let ms: Vec<_> = re_method.find_iter(orig).collect();
    if ms.len() != 1 {
        bail!("{N}: Challenge.StartGroup x{}", ms.len());
    }
    let a = ms[0].end() - 1;
    let b = block_end(orig, a)?;
    let body = &orig[a..b];

    let re_note = Regex::new(
        r#"(?m)^[ \t]*__Rewind\.Note\("2 part\(s\) of this method were not recovered: lift: 0x[0-9A-F]+ Vector: instruction not modelled \(0x0C008900\); lift: 0x[0-9A-F]+ Vector: instruction not modelled \(0x0C008900\)"\);[ \t]*\n"#,
    )?;
    let notes: Vec<_> = re_note.find_iter(body).collect();
    if notes.len() != 1 {
        bail!("{N}: the st2 gap note x{}", notes.len());
    }

    let re_read = Regex::new(&format!(
        r"(?m)^(?P<i>[ \t]*)Action<float, Vector3> {W} = (?P<t>{W})\.OnHitAction;[ \t]*\n"
    ))?;
    let reads: Vec<_> = re_read.captures_iter(body).collect();
    if reads.len() != 2 {
        bail!(
            "{N}: expected the OnHitAction read of two spawned targets, found {}",
            reads.len()
        );
    }

    let re_loop = Regex::new(r"\bwhile \(|\bforeach \(")?;
    let mut edits: Vec<(usize, usize, String)> = Vec::new();
    for r in &reads {
        let rm = r.get(0).unwrap();
        let t = r.name("t").unwrap().as_str();
        let ind = r.name("i").unwrap().as_str();

        let re_inst = Regex::new(&format!(
            r"ConfigurableRespawningBullseye {} = UnityEngine\.Object\.Instantiate\(",
            regex::escape(t)
        ))?;
        if !re_inst.is_match(&body[..rm.start()]) {
            bail!("{N}: {t} is not a ConfigurableRespawningBullseye made by Instantiate");
        }

        let re_mb = Regex::new(&format!(
            r"TargetMovement\.MoveBehavior\[\] {W} = (?P<d>{W})\.MoveBehaviors\.ToArray\(\);"
        ))?;
        let Some(mb) = re_mb.captures(&body[rm.end()..]) else {
            bail!("{N}: no definition whose MoveBehaviors are copied right after the OnHitAction read of {t}");
        };
        let mb_start = rm.end() + mb.get(0).unwrap().start();
        let between = &body[rm.end()..mb_start];
        if between.contains(".OnHitAction;") || re_loop.is_match(between) {
            bail!("{N}: no definition whose MoveBehaviors are copied right after the OnHitAction read of {t}");
        }
        let d = mb.name("d").unwrap().as_str();
        let text = format!(
            "{ind}{t}.scoreType = {d}.scoreType; {TAG}: st2 0x0C008900 - the definition's target settings\n{ind}{t}.hitType = {d}.hitType;\n{ind}{t}.multiHitType = {d}.multiHitType;\n{ind}{t}.scoreTarget = {d}.scoreTarget;\n"
        );
        edits.push((rm.start(), rm.start(), text));
    }

    let note = notes[0];
    edits.push((note.start(), note.end(), String::new()));
    edits.sort_by(|x, y| y.0.cmp(&x.0));

    let mut new_body = body.to_string();
    for (start, end, text) in edits {
        new_body.replace_range(start..end, &text);
    }

    let s = format!("{}{}{}", &orig[..a], new_body, &orig[b..]);
    tree.set(P.to_string(), s);
    Ok((
        0,
        format!("{N}: Challenge.StartGroup copies the target settings into both kinds of spawned target, gap note dropped"),
    ))
}
