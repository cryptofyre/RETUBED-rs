use crate::lib_helpers::replace_once;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{Context, Result};

const P: &str = "Sirenix.Serialization/Sirenix/Serialization/BinaryDataReader.cs";
const TAG: &str = "// REPAIRED (port/REPAIRS.md #132)";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    if !tree.has_assembly("Sirenix.Serialization") {
        return Ok((0, "132: no Sirenix in the tree".to_string()));
    }
    let s = tree
        .get(P)
        .with_context(|| format!("132: missing {P}"))?
        .to_string();
    if s.contains(TAG) {
        return Ok((0, "132: already applied".to_string()));
    }
    let s = replace_once(
        &s,
        "A1:625:5:0:444:f623191a6981f3e8:7a46d385d493b7babab978a7:7a46d385d493b7babab978a7",
        &format!(
            "\t\t\t\t\t\t\t\t\t{TAG}: copy from the pinned buffer at bufferIndex, then free the handle\n\
\t\t\t\t\t\t\t\t\tIntPtr to = gCHandle2.AddrOfPinnedObject();\n\
\t\t\t\t\t\t\t\t\tfixed (byte* fromBase = array7)\n\
\t\t\t\t\t\t\t\t\t{{\n\
\t\t\t\t\t\t\t\t\t\tUnsafeUtilities.MemoryCopy(fromBase + bufferIndex, (void*)to, num17);\n\
\t\t\t\t\t\t\t\t\t}}\n\
\t\t\t\t\t\t\t\t\tgCHandle2.Free();"
        ),
        "132: ReadPrimitiveArray copy",
    )?;
    tree.set(P, s);
    Ok((
        0,
        "132: BinaryDataReader.ReadPrimitiveArray pinned copy restored".to_string(),
    ))
}
