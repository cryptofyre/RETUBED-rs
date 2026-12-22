use crate::lib_helpers::{compile_fancy, replace_once};
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Result};

const P: &str = "Footlong/Footlong/AI/SosigBody.cs";
const TAG: &str = "// REPAIRED (port/REPAIRS.md #178)";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let Some(s) = tree.get(P) else {
        return Ok((0, "178: Footlong not in this tree".into()));
    };
    let mut s = s.to_string();
    if s.contains(TAG) {
        return Ok((0, "178: already applied".into()));
    }

    // TookDamage: the opaque load of the pain table. Found by shape, not by text: the table's address (a data address,
    // not mapped by 000; 0x19AC5B0 on v200584, 0x19AF5A0 on v200596 - both hold {0.2f, 0.05f}) and the temporaries renumber.
    let pat = compile_fancy(concat!(
        r"(?m)^([ \t]*)(EBodyState (\w+) = BodyState;\n[ \t]*int\? (\w+) = linkIndex;\n[ \t]*)",
        r#"PainShudder\((\w+) \* BitConverter\.Int32BitsToSingle\(__Rewind\.Opaque<int>\("__load4\(\(\("#,
        r#"conv\.u8\(\(t\d+ == 2\)\) << 2\) \+ \d+L\)\)"\)\), \4\);\n"#,
    ))?;
    let mut matches = Vec::new();
    let mut pos = 0usize;
    while let Ok(Some(caps)) = pat.captures_from_pos(&s, pos) {
        let m = caps.get(0).unwrap();
        let g1 = caps.get(1).unwrap().as_str().to_string();
        let g2 = caps.get(2).unwrap().as_str().to_string();
        let g3 = caps.get(3).unwrap().as_str().to_string();
        let g4 = caps.get(4).unwrap().as_str().to_string();
        let g5 = caps.get(5).unwrap().as_str().to_string();
        matches.push((m.start(), m.end(), g1, g2, g3, g4, g5));
        pos = m.end().max(pos + 1);
    }
    if matches.len() != 1 {
        bail!("178: pain table x{}", matches.len());
    }
    let (ms, me, g1, g2, g3, g4, g5) = &matches[0];
    let repl = format!(
        "{g1}{g2}PainShudder({g5} * (({g3} == EBodyState.Dead) ? 0.05f : 0.2f), {g4}); {TAG}: float[2] {{0.2f, 0.05f}} (0x19AC5B0 on v200584), index BodyState == 2\n"
    );
    s = format!("{}{}{}", &s[..*ms], repl, &s[*me..]);

    s = replace_once(
        &s,
        "A1:1617:2:0:55:495dd786ee9b85de:c481cba8bcc37bfaa6e01cf8:07675329bf783b1df6da1d4c",
        &format!(
            "\t\t\t\t\tlong num = 1L; {TAG}: stelem.ref check against object[] (always true for a non-null value)\n"
        ),
        "178: IsInst profile",
    )?;
    s = replace_once(
        &s,
        "A1:1633:2:0:58:268992663d23e50a:e93bf8586edbc6c1d7f66c2a:76d3957609a1b6a7cfda82bf",
        &format!(
            "\t\t\t\t\t\tlong num2 = 1L; {TAG}: stelem.ref check against object[] (always true for a non-null value)\n"
        ),
        "178: IsInst source",
    )?;

    tree.set(P, s);
    Ok((0,
        "178: SosigBody.TookDamage pain factor, SosigBody.Die array stores".into(),
    ))
}
