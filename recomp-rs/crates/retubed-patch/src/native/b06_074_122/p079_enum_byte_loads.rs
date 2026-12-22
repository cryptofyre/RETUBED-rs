use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Context, Result};

const SITES: &[(&str, &str, i32, &str)] = &[
    (
        "Footlong/Footlong/FirearmModules/CyclicBolt.cs",
        "this",
        27,
        "(byte)((uint)type >> 24)",
    ),
    (
        "Footlong/Footlong/FirearmModules/CyclicBolt.cs",
        "this",
        31,
        "(byte)((uint)recoilType >> 24)",
    ),
    (
        "Footlong/BladeMenu_ItemSpawner.cs",
        "t76.GetProperty<ItemRoundDef>()",
        49,
        "(byte)((uint)current.GetProperty<ItemRoundDef>().Properties >> 8)",
    ),
];

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let mut total = 0usize;

    for &(rel, base, n, expr) in SITES {
        let s = tree
            .get(rel)
            .with_context(|| format!("079: missing {rel}"))?
            .to_string();
        let old = format!(
            "__Rewind.Opaque<byte>(\"__load1(__address(__reference_arithmetic(({base} + {n}L))))\")"
        );
        let k = s.matches(&old).count();
        if k == 0 {
            bail!("079: {rel}: no byte load at {base} + {n}");
        }
        let repl = format!("{expr} /* REPAIRED (port/REPAIRS.md #079) */");
        let new_s = s.replace(&old, &repl);
        tree.set(rel, new_s);
        total += k;
    }

    Ok((0,
        format!("079: byte loads from inside enum fields {total}"),
    ))
}
