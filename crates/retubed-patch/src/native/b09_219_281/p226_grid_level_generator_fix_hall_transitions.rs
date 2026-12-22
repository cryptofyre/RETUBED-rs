use crate::lib_helpers::{block_end, replace_method};
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Result};
use regex::Regex;
use std::collections::BTreeSet;

const P: &str = "Footlong/Footlong/PCG/GridLevelGenerator.cs";
const TAG: &str = "// REPAIRED (port/REPAIRS.md #226)";
const SIG: &str = r"private static void FixHallTransitions\(GeneratedLevel\.Layer layer\)";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    if !tree.exists(P) {
        return Ok((0, "226: GridLevelGenerator not in the tree".into()));
    }
    let s = tree.get(P).unwrap().to_string();
    if s.contains(TAG) {
        return Ok((0, "226: already applied".into()));
    }

    let sig_re = Regex::new(SIG)?;
    let ms: Vec<_> = sig_re.find_iter(&s).collect();
    if ms.len() != 1 {
        bail!("226: FixHallTransitions x{}", ms.len());
    }
    let m = ms[0];
    let brace = m.end()
        + s[m.end()..]
            .find('{')
            .ok_or_else(|| anyhow::anyhow!("226: missing opening brace"))?;
    let end = block_end(&s, brace)?;
    let body = &s[m.start()..end];

    if body
        .matches("// (dead store of an unrecovered value dropped) // REPAIRED (port/REPAIRS.md #106)")
        .count()
        != 2
    {
        bail!("226: FixHallTransitions not in the expected (#106) shape");
    }

    let match_re = Regex::new(r"\bCG_FixHallTransitions_g__DoHallsMatch_\d+_\d+\b")?;
    let names: BTreeSet<&str> = match_re.find_iter(body).map(|x| x.as_str()).collect();
    if names.len() != 1 {
        bail!("226: DoHallsMatch local function: {:?}", names);
    }
    let mname = *names.iter().next().unwrap();

    let new_method = format!(
        "\t\tprivate static void FixHallTransitions(GeneratedLevel.Layer layer)\n\
\t\t{{\n\
\t\t\t{TAG}: re-lifted (0x4F7EEF8) - neighbors are read into their own local, the cell itself is written back\n\
\t\t\tfor (int x = layer.grid.min.x; layer.grid.max.x >= x; x++)\n\
\t\t\t{{\n\
\t\t\t\tfor (int y = layer.grid.min.y; layer.grid.max.y >= y; y++)\n\
\t\t\t\t{{\n\
\t\t\t\t\tCell cell = layer.grid.ReadCell(x, y);\n\
\t\t\t\t\tHallwayTileset hallTileset = cell.hallTileset;\n\
\t\t\t\t\tbyte edges = cell.edges;\n\
\t\t\t\t\tif ((edges & 0x80) != 0 && !{mname}(layer.grid.ReadCell(x, y + 1).hallTileset, hallTileset))\n\
\t\t\t\t\t{{\n\
\t\t\t\t\t\tedges = (byte)((edges & 0x7F) | 8);\n\
\t\t\t\t\t}}\n\
\t\t\t\t\tif ((edges & 0x40) != 0 && !{mname}(layer.grid.ReadCell(x + 1, y).hallTileset, hallTileset))\n\
\t\t\t\t\t{{\n\
\t\t\t\t\t\tedges = (byte)((edges & 0xBB) | 4);\n\
\t\t\t\t\t}}\n\
\t\t\t\t\tif ((edges & 0x20) != 0 && !{mname}(layer.grid.ReadCell(x, y - 1).hallTileset, hallTileset))\n\
\t\t\t\t\t{{\n\
\t\t\t\t\t\tedges = (byte)((edges & 0xDD) | 2);\n\
\t\t\t\t\t}}\n\
\t\t\t\t\tif ((edges & 0x10) != 0 && !{mname}(layer.grid.ReadCell(x - 1, y).hallTileset, hallTileset))\n\
\t\t\t\t\t{{\n\
\t\t\t\t\t\tedges = (byte)((edges & 0xEE) | 1);\n\
\t\t\t\t\t}}\n\
\t\t\t\t\tcell.edges = edges;\n\
\t\t\t\t\tlayer.grid.WriteCell(x, y, cell);\n\
\t\t\t\t}}\n\
\t\t\t}}\n\
\t\t}}\n"
    );

    let out = replace_method(&s, SIG, &new_method)?;
    tree.set(P, out);
    Ok((0,
        "226: GridLevelGenerator.FixHallTransitions (writes back the cell, not the last neighbor)"
            .into(),
    ))
}
