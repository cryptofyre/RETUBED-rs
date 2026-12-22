use crate::lib_helpers::replace_once;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{Context, Result};

const TAG: &str = "// REPAIRED (port/REPAIRS.md #380)";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let sites = [
        (
            "Footlong/Footlong/SimpleItemSpawner.cs",
            "A1:241:1:5:59:64c412e9d3724721:64c412e9d3724721bf24231f:35c4ecb8dbb301816942e298",
            format!("doNotAutoStore2 = null; {TAG}: no DoNotAutoStore on this branch; the local is never read"),
        ),
        (
            "Footlong/Footlong/HoldRoom.cs",
            "A1:455:1:5:195:97e52c3e759d4699:97e52c3e759d4699a9a6550a:0d4b09241e19dda67b5d7ef8",
            format!("ulong num6 = ((ulong)(uint)(vector2Int.y + coord.y) << 32) | (uint)(vector2Int.x + coord.x); {TAG}: coord + offset, as 64-bit halves"),
        ),
        (
            "Footlong/Footlong/PCG/GridLightmap.cs",
            "A1:782:1:5:56:4fb064de7d5d5b4a:4fb064de7d5d5b4ac7f42f2a:bd64441201d722e9cf5cecf5",
            format!("int num5 = (int)data[0]; {TAG}: the first uint of the readback"),
        ),
        (
            "Footlong/SHTools/RawSphericalHarmonicsL2.cs",
            "A1:1403:1:4:58:90f1e47c728fac9c:90f1e47c728fac9cc3b7a329:865f1bd788f24c2b6c18ed83",
            format!("b = (RawSphericalHarmonicsL2)obj; {TAG}: the unboxed 0x6C bytes"),
        ),
        (
            "Footlong/Footlong/AI/SosigBrain.cs",
            "A1:299:1:4:84:9dac60325787bacd:9dac60325787bacdb710e3ec:530446ff51815b79c3246200",
            format!("return new ScavengableWeapon(Entity.Null); {TAG}"),
        ),
        (
            "Footlong/Footlong/ChallengeSO.cs",
            "A1:283:1:3:172:8e0e31017eda23ae:8e0e31017eda23ae6edb86ee:1af35a194015155227b7b38b",
            format!("Challenges[Challenges.Length - 1] = challengeDefinition; {TAG}: the slot Array.Resize added"),
        ),
    ];

    if !tree.exists(sites[0].0) {
        return Ok((0, "380: Footlong not in this tree".to_string()));
    }
    let mut done = 0usize;
    for (rel, old, new) in sites {
        let s = tree
            .get(rel)
            .with_context(|| format!("380: missing {rel}"))?;
        if s.contains(&new) {
            continue;
        }
        let out = replace_once(s, old, &new, &format!("380: {rel}"))?;
        tree.set(rel.to_string(), out);
        done += 1;
    }
    Ok((0, format!("380: {done} small placeholder sites")))
}
