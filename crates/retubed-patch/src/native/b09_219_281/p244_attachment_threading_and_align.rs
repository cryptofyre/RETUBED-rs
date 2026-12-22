use crate::lib_helpers::block_end;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Result};
use fancy_regex::Captures as FancyCaps;
use regex::Regex;

const P: &str = "Footlong/Footlong/Attachment.cs";
const TAG: &str = "// REPAIRED (port/REPAIRS.md #244)";
const NOTE_LOAD: &str = r#"__Rewind\.Note\("\d+ part\(s\) of this method were not recovered: load: address without a typed base"\);\n"#;
const TABLE: &str = r#"__Rewind\.Opaque<int>\("__load4\(\(\(conv\.u8\(\((?:t\d+|this\._mountState\.ThreadedTurns) == 0f\)\) << 2\) \+ \d+L\)\)"\)"#;

fn find_all_fancy<'t>(rx: &str, text: &'t str) -> Result<Vec<FancyCaps<'t>>> {
    let re = crate::lib_helpers::compile_fancy(rx)?;
    let mut out = Vec::new();
    let mut pos = 0usize;
    while let Ok(Some(c)) = re.captures_from_pos(text, pos) {
        let m = c.get(0).unwrap();
        let next = m.end().max(pos + 1);
        out.push(c);
        pos = next;
    }
    Ok(out)
}

fn sub_once(
    s: &mut String,
    rx: &str,
    what: &str,
    repl_fn: impl FnOnce(&FancyCaps<'_>) -> String,
) -> Result<()> {
    let mut ms = find_all_fancy(rx, s)?;
    if ms.len() != 1 {
        bail!("244: {what} x{}", ms.len());
    }
    let c = ms.pop().unwrap();
    let m = c.get(0).unwrap();
    let repl = repl_fn(&c);
    *s = format!("{}{}{}", &s[..m.start()], repl, &s[m.end()..]);
    Ok(())
}

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    if !tree.exists(P) {
        return Ok((0, "244: Footlong not in this tree".into()));
    }
    let mut s = tree.get(P).unwrap().to_string();
    if s.contains(TAG) {
        return Ok((0, "244: already applied".into()));
    }

    // 1. ThreadingDeadzoneTurns: the getter, then its two inlined copies in Update
    let rx1 = format!(
        r"(?m)(private float ThreadingDeadzoneTurns\n\t\t\{{\n\t\t\tget\n\t\t\t\{{\n)(\t\t\t\t){NOTE_LOAD}\t\t\t\treturn BitConverter\.Int32BitsToSingle\({TABLE}\);\n"
    );
    sub_once(&mut s, &rx1, "ThreadingDeadzoneTurns", |m| {
        format!(
            "{}{}return (_mountState.ThreadedTurns == 0f) ? 0.2f : 0.05f; {TAG}: table {{0.05f, 0.2f}}[ThreadedTurns == 0] (0x19AD900 on v200584)\n",
            m.get(1).unwrap().as_str(),
            m.get(2).unwrap().as_str()
        )
    })?;

    let rx2 = format!(r"(?m)^(\t+)float (\w+) = _mountState\.ThreadedTurns;\n\1int (\w+) = {TABLE};\n");
    sub_once(&mut s, &rx2, "Update dead zone 1", |m| {
        let g1 = m.get(1).unwrap().as_str();
        let g2 = m.get(2).unwrap().as_str();
        let g3 = m.get(3).unwrap().as_str();
        format!(
            "{g1}float {g2} = _mountState.ThreadedTurns;\n{g1}int {g3} = BitConverter.SingleToInt32Bits(({g2} == 0f) ? 0.2f : 0.05f); {TAG}: ThreadingDeadzoneTurns inlined\n"
        )
    })?;

    let rx3 = format!(r"(?m)^(\t+)_mountState\.ThreadedTurns = (\w+);\n\1int (\w+) = {TABLE};\n");
    sub_once(&mut s, &rx3, "Update dead zone 2", |m| {
        let g1 = m.get(1).unwrap().as_str();
        let g2 = m.get(2).unwrap().as_str();
        let g3 = m.get(3).unwrap().as_str();
        format!(
            "{g1}_mountState.ThreadedTurns = {g2};\n{g1}int {g3} = BitConverter.SingleToInt32Bits(({g2} == 0f) ? 0.2f : 0.05f); {TAG}: ThreadingDeadzoneTurns inlined (on the stored value)\n"
        )
    })?;

    if Regex::new(TABLE)?.is_match(&s) {
        bail!("244: a dead-zone table load is left");
    }

    // Update's note: its two parts were the two inlined loads
    let rx4 = format!(
        r"(?m)(\n\t\tprivate (?:unsafe )?void Update\(\)\n\t\t\{{\n(?:\t\t\t//[^\n]*\n)*)\t\t\t{}",
        NOTE_LOAD.replace(r"\d+", "2")
    );
    sub_once(&mut s, &rx4, "Update note", |m| {
        m.get(1).unwrap().as_str().to_string()
    })?;

    // 2. AttachmentAlignPoseMod: the lost Quaternion.Lerp (0x4C8CBE4 in the patches' numbering, mapped by 000)
    let align_re = Regex::new(
        r"\n\t\tprivate void AttachmentAlignPoseMod\(Interactable interactable, ref Vector3 position, ref Quaternion rotation\)\n\t\t\{\n",
    )?;
    let ms: Vec<_> = align_re.find_iter(&s).collect();
    if ms.len() != 1 {
        bail!("244: AttachmentAlignPoseMod x{}", ms.len());
    }
    let a = ms[0].end();
    let b = block_end(&s, a - 2)?;
    let mut body = s[a..b].to_string();

    let note = "\t\t\t__Rewind.Note(\"1 part(s) of this method were not recovered: call to unidentified native function 0x4C8CBE4\");\n";
    if !body.starts_with(note) {
        bail!("244: align note not found");
    }

    let qs = find_all_fancy(
        r"(?m)^\t+Quaternion (\w+) = \w+ \* \w+;\n\t+Vector3 \w+ = new Vector3\(\w+, \w+, \w+\);\n\t+Vector3 \w+ = \1 \* \w+;\n\t+float (\w+) = _hovering\.NearLerp;\n",
        &body,
    )?;
    if qs.len() != 1 {
        bail!("244: the snap rotation q5 / NearLerp x{}", qs.len());
    }
    let q_end = qs[0].get(0).unwrap().end();
    let q5 = qs[0].get(1).unwrap().as_str().to_string();
    let near = qs[0].get(2).unwrap().as_str().to_string();

    let eff_re = Regex::new(
        r#"(?m)^\t+__Rewind\.Effect\("__native_0x4C8CBE4\(0L, [^\n]*\*rotation\.w[^\n]*"\);\n"#,
    )?;
    let effs: Vec<_> = eff_re.find_iter(&body).collect();
    if effs.len() != 1 || effs[0].start() < q_end {
        bail!("244: Lerp effect x{}", effs.len());
    }
    let (es, ee) = (effs[0].start(), effs[0].end());
    body = format!("{}{}", &body[..es], &body[ee..]);

    let u = r#"BitConverter\.Int32BitsToSingle\(__Rewind\.Opaque<int>\("__undefined\(\)"\)\)"#;
    let res_re = Regex::new(&format!(
        r"(?m)^(\t+)rotation = new Quaternion\({u}, {u}, {u}, {u}\);\n"
    ))?;
    let ress: Vec<_> = res_re.captures_iter(&body).collect();
    if ress.len() != 1 || ress[0].get(0).unwrap().start() < q_end {
        bail!("244: Lerp result x{}", ress.len());
    }
    let rm = ress[0].get(0).unwrap();
    let r_ind = ress[0].get(1).unwrap().as_str();
    let r_repl = format!(
        "{r_ind}rotation = Quaternion.Lerp(rotation, {q5}, Mathf.Sqrt({near})); {TAG}: 0x4C9E6F8 (v200584) = QuaternionScripting::Lerp; b = q5, t = fsqrt(NearLerp)\n"
    );
    body = format!("{}{r_repl}{}", &body[..rm.start()], &body[rm.end()..]);
    body = body[note.len()..].to_string();
    if body.contains("__Rewind.") {
        bail!("244: Rewind placeholders left in AttachmentAlignPoseMod");
    }

    let out = format!("{}{}{}", &s[..a], body, &s[b..]);
    tree.set(P, out);
    Ok((0,
        "244: Attachment threading dead zone, align-pose rotation lerp".into(),
    ))
}
