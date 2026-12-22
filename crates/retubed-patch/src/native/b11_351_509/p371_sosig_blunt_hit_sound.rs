use crate::lib_helpers::resolve_or_literal;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Result};
use regex::Regex;
use std::sync::LazyLock;

const TAG: &str = "// REPAIRED (port/REPAIRS.md #371)";
const P: &str = "Footlong/Footlong/AI/SosigLink.cs";

static OLD_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"\t\t\t(IL_\w+):\n\t\t\tEventReference reference__unset = default;\n\t\t\tref EventReference reference = ref reference__unset; // REPAIRED \(port/REPAIRS\.md #040\)\n",
    )
    .unwrap()
});

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let Some(s) = tree.get(P) else {
        return Ok((0, "371: Footlong not in this tree".to_string()));
    };
    if s.contains(TAG) {
        return Ok((0, "371: already applied".to_string()));
    }
    let bh = resolve_or_literal(
        s,
        "A1:857:1:2:45:924e230261b73a66:924e230261b73a667e12394c:da2bb2cabd897c8b53d6b131",
    )?;
    let Some(i) = s.find(&bh) else {
        bail!("371: BluntHit not found");
    };
    if s.matches(&bh).count() != 1 {
        bail!("371: BluntHit not found");
    }
    let end_needle = resolve_or_literal(
        s,
        "A1:1161:2:0:30:e3b0c44298fc1c14:3bebac9e85b72b43de571ba8:111be101ede186839f2ab87e",
    )?;
    let Some(end_rel) = s[i..].find(&end_needle) else {
        bail!("371: the declaration at the jump label (IL_0707 on v200584) is not there");
    };
    let end = i + end_rel;

    let Some(caps) = OLD_RE.captures(&s[i..]) else {
        bail!("371: the declaration at the jump label (IL_0707 on v200584) is not there");
    };
    let m = caps.get(0).unwrap();
    let j = i + m.start();
    if j > end {
        bail!("371: the declaration at the jump label (IL_0707 on v200584) is not there");
    }
    let label = caps.get(1).unwrap().as_str().to_string();
    let s = format!("{}\t\t\t{label}:\n{}", &s[..j], &s[i + m.end()..]);

    let head = "\t\t\tProjectileEvent evt = default;\n";
    let Some(k_rel) = s[i..].find(head) else {
        bail!("371: method head not as expected");
    };
    let Some(rb_rel) = s[i..].find("if ((object)rigidbody != null)") else {
        bail!("371: method head not as expected");
    };
    let k = i + k_rel;
    if k > i + rb_rel {
        bail!("371: method head not as expected");
    }
    let k = k + head.len();
    let out = format!(
        "{}\t\t\tEventReference reference__unset = default;\n\
\t\t\tref EventReference reference = ref reference__unset; {TAG}: declared once, before the jumps to {label}\n{}",
        &s[..k],
        &s[k..]
    );
    tree.set(P.to_string(), out);
    Ok((
        0,
        "371: SosigLink.BluntHit keeps its sound selection".to_string(),
    ))
}
