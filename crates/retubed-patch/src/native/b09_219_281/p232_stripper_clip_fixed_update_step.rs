use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Result};

const P: &str = "Footlong/Footlong/StripperClip.cs";
const TAG: &str = "// REPAIRED (port/REPAIRS.md #232)";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    if !tree.exists(P) {
        return Ok((0, "232: Footlong not in this tree".into()));
    }
    let mut s = tree.get(P).unwrap().to_string();
    if s.contains(TAG) {
        return Ok((0, "232: already applied".into()));
    }

    let note_old = "\t\t\t__Rewind.Note(\"1 part(s) of this method were not recovered: load: address without a typed base\");\n\
\t\t\tif (_roundCollider != null && _roundCollider.enabled && _roundCollider.size.z != _roundColliderOriginalZSize)\n";
    let note_new = "\t\t\tif (_roundCollider != null && _roundCollider.enabled && _roundCollider.size.z != _roundColliderOriginalZSize)\n";
    let note_cnt = s.matches(note_old).count();
    if note_cnt != 1 {
        bail!("232: note x{note_cnt}");
    }
    s = s.replace(note_old, note_new);

    let step_re = crate::lib_helpers::compile_fancy(
        r#"\(System\.Math\.Abs\((\w+) - (\w+)\.z\) <= 0\.0025f\) \? \1 : \(\2\.z \+ BitConverter\.Int32BitsToSingle\(__Rewind\.Opaque<int>\("__load4\(\(\(conv\.u8\(!\(\(0f <= \(\w+ - \w+\.z\)\)\)\) << 2\) \+ (\d+)L\)\)"\)\)\)\);\n"#,
    )?;
    let mut matches = Vec::new();
    let mut pos = 0usize;
    while let Ok(Some(c)) = step_re.captures_from_pos(&s, pos) {
        let m = c.get(0).unwrap();
        let addr: u64 = c.get(3).unwrap().as_str().parse()?;
        let repl = format!(
            "(System.Math.Abs({g1} - {g2}.z) <= 0.0025f) ? {g1} : ({g2}.z + ((0f <= {g1} - {g2}.z) ? 0.0025f : (-0.0025f)))); {TAG}: table 0x{addr:X} = {{0.0025f, -0.0025f}}, index = (original - size.z < 0)\n",
            g1 = c.get(1).unwrap().as_str(),
            g2 = c.get(2).unwrap().as_str(),
        );
        matches.push((m.start(), m.end(), repl));
        pos = m.end().max(pos + 1);
    }
    if matches.len() != 1 {
        bail!("232: step table x{}", matches.len());
    }
    let (ms, me, repl) = matches.pop().unwrap();
    let out = format!("{}{}{}", &s[..ms], repl, &s[me..]);
    tree.set(P, out);
    Ok((0,
        "232: StripperClip.FixedUpdate collider size step".into(),
    ))
}
