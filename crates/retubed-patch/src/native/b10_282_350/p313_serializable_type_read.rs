use crate::lib_helpers::{replace_method_anchored, resolve_or_literal};
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Result};

const P: &str = "Footlong.Content.System/Footlong/Content/SerializableTypeUtility.cs";
const TAG: &str = "// REPAIRED (port/REPAIRS.md #313)";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let Some(orig) = tree.get(P) else {
        return Ok((
            0,
            "313: no Footlong.Content.System in the tree - nothing to do".into(),
        ));
    };
    if orig.contains(TAG) {
        return Ok((0, "313: already applied".into()));
    }
    let chk = resolve_or_literal(
        orig,
        "A1:225:1:20:18:75a40e0662ec7ef9:75a40e0662ec7ef9e8f08aae:c980956b0b7c02bf3c9668f6",
    )?;
    if orig.matches(&chk).count() != 1 {
        bail!("313: the ReadFromString body is not there as expected");
    }
    let new_method = format!(
        "\t\tpublic static Type ReadFromString(string text)\n\
\t\t{{\n\
\t\t\t{TAG}: re-lifted from ReadFromString (0x4C0B9A4): rented buffer, two usings, Return in a finally (0x40FD668)\n\
\t\t\tif (string.IsNullOrWhiteSpace(text))\n\
\t\t\t{{\n\
\t\t\t\treturn null;\n\
\t\t\t}}\n\
\t\t\tbyte[] buffer = System.Buffers.ArrayPool<byte>.Shared.Rent(text.Length * 3 / 4);\n\
\t\t\ttry\n\
\t\t\t{{\n\
\t\t\t\tif (!Convert.TryFromBase64String(text, buffer, out int bytesWritten))\n\
\t\t\t\t{{\n\
\t\t\t\t\treturn null;\n\
\t\t\t\t}}\n\
\t\t\t\tusing MemoryStream stream = new MemoryStream(buffer, 0, bytesWritten);\n\
\t\t\t\tusing BinaryReader reader = new BinaryReader(stream);\n\
\t\t\t\treturn Read(reader);\n\
\t\t\t}}\n\
\t\t\tfinally\n\
\t\t\t{{\n\
\t\t\t\tSystem.Buffers.ArrayPool<byte>.Shared.Return(buffer);\n\
\t\t\t}}\n\
\t\t}}\n"
    );
    let s = replace_method_anchored(
        orig,
        "A1:54:1:2:46:cdbcdfdd699cb87d:cdbcdfdd699cb87dbf12d429:e8002d1b97da5df62c704c8b",
        &new_method,
        "313: ReadFromString",
    )?;
    tree.set(P, s);
    Ok((0,
        "313: SerializableTypeUtility.ReadFromString re-lifted".into(),
    ))
}
