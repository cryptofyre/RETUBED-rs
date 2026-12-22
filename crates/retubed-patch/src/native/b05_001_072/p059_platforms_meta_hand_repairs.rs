use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Context, Result};
use regex::{Captures, Regex};

const TAG: &str = "// REPAIRED (port/REPAIRS.md #059)";
const REL: &str = "Footlong.Platforms.Meta/Footlong/Platforms/Meta/MetaPlatform.cs";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let orig = tree
        .get(REL)
        .with_context(|| format!("059: missing {REL}"))?
        .to_string();

    let sm_ptr_re = Regex::new(
        r"(?m)^(?P<i>[ \t]*)(?P<r>reference\d*) = ref \*\(CG_InitializeAsync_d__\d+\*\)\w+;",
    )?;
    let alias_re = Regex::new(r"\b(reference[35]) = ref (reference[34]);")?;
    let coro_re = Regex::new(r"(?m)^(?P<i>[ \t]*)(?P<a>\w+)\._coroutine = (?P<b>[^;\n]+)\._coroutine;")?;

    let s = sm_ptr_re
        .replace_all(&orig, |caps: &Captures<'_>| {
            format!(
                "{}{} = ref this; {TAG}",
                caps.name("i").unwrap().as_str(),
                caps.name("r").unwrap().as_str()
            )
        })
        .into_owned();
    let s = alias_re
        .replace_all(&s, |caps: &Captures<'_>| {
            format!(
                "{} = ref this; {TAG}: alias of the state machine",
                &caps[1]
            )
        })
        .into_owned();
    let s = s
        .replace(".indexCurlSmooth.thumbTouchSmooth", ".indexCurlSmooth")
        .replace(".gripCurlSmooth.thumbTouchSmooth", ".gripCurlSmooth");
    let s = coro_re
        .replace_all(&s, |caps: &Captures<'_>| {
            format!(
                "{}{} = {}; {TAG}",
                caps.name("i").unwrap().as_str(),
                caps.name("a").unwrap().as_str(),
                caps.name("b").unwrap().as_str()
            )
        })
        .into_owned();

    let left = sm_ptr_re.find_iter(&s).count();
    if left > 0 {
        bail!("059: {left} ref local(s) still re-pointed through a pointer to the state machine");
    }
    let needle = format!("ref this; {TAG}");
    if !s.contains(&needle) {
        bail!("059: MetaPlatform.InitializeAsync - no ref local of the state machine found (state machine renamed?)");
    }
    if s != orig {
        tree.set(REL, s);
        Ok((0, "059: MetaPlatform repaired".into()))
    } else {
        Ok((0, "059: already applied".into()))
    }
}
