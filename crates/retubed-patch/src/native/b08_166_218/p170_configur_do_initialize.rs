use crate::lib_helpers::{replace_once, resolve_or_literal};
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Result};

const P: &str = "Footlong/Footlong/VendOS/ConfiguR/ConfiguR.cs";
const TAG: &str = "// REPAIRED (port/REPAIRS.md #170)";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let Some(s) = tree.get(P) else {
        return Ok((0, "170: Footlong not in this tree".into()));
    };
    let mut s = s.to_string();
    if s.contains(TAG) {
        return Ok((0, "170: already applied".into()));
    }

    let old1 = "A1:228:3:0:95:825393cb81e02bbf:2f58c68c623162171194d377:672c8c3d305a1038800f725f";
    let new1 = format!(
        "\t\t\t\t\t\tCG__7__wrap3 = enumerator2; {TAG}: the 72-byte enumerator copy sp+8 -> sp+0x50 -> <>7__wrap3\n"
    );
    s = replace_once(&s, old1, &new1, "170: enumerator copy")?;

    let a_head = resolve_or_literal(
        &s,
        "A1:353:1:0:51:5128ace4b3d1f8b6:5128ace4b3d1f8b69cbc934c:bebeb984e3286c1cf2af560d",
    )?;
    let a_uniq = resolve_or_literal(
        &s,
        "A1:353:1:21:19:5128ace4b3d1f8b6:5128ace4b3d1f8b69cbc934c:c817caf40e66ce8a3220ae51",
    )?;
    let Some(i) = s.find(&a_head) else {
        bail!("170: fault handler not found");
    };
    if s.matches(&a_uniq).count() != 1 {
        bail!("170: fault handler not found");
    }
    let j = s[i..]
        .find('\n')
        .map(|d| i + d)
        .ok_or_else(|| anyhow::anyhow!("170: fault handler missing newline"))?;
    if !s[j..].starts_with("\n\t\t\t\tthrow ex4;") {
        bail!("170: fault handler is not followed by `throw ex4;`");
    }
    let repl = format!(
        "\t\t\t\t((IDisposable)this).Dispose(); {TAG}: the iterator fault handler (lambda 0x410F3A8 -> Dispose 0x4F59480), then rethrow"
    );
    let out = format!("{}{}{}", &s[..i], repl, &s[j..]);
    tree.set(P, out);
    Ok((0,
        "170: ConfiguR.DoInitialize enumerator copy and fault handler".into(),
    ))
}
