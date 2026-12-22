use crate::lib_helpers::replace_once;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{Context, Result};

const TAG: &str = "// REPAIRED (port/REPAIRS.md #136)";
const D: &str = "Sirenix.Serialization/Sirenix/Serialization";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    if !tree.has_assembly("Sirenix.Serialization") {
        return Ok((0, "136: no Sirenix in the tree".to_string()));
    }

    // BinaryDataReader
    let p = format!("{D}/BinaryDataReader.cs");
    let s = tree
        .get(&p)
        .with_context(|| format!("136: missing {p}"))?
        .to_string();
    let s = replace_once(
        &s,
        "\t\tprivate byte[] buffer;\n",
        "\t\tprivate byte[] buffer = new byte[102400];\n",
        "136: reader buffer field",
    )?;
    let s = replace_once(
        &s,
        "\t\tprivate Dictionary<int, Type> types;\n",
        "\t\tprivate Dictionary<int, Type> types = new Dictionary<int, Type>(16);\n",
        "136: reader types field",
    )?;
    let s = replace_once(
        &s,
        "\t\tpublic BinaryDataReader()\n\
\t\t{\n\
\t\t\t__Rewind.Note(\"1 part(s) of this method were not recovered: base constructor call not recovered (BaseDataReader)\");\n\
\t\t\tbuffer = new byte[102400];\n\
\t\t\t__Rewind.Note(\"base constructor call not recovered (BaseDataReader)\");\n\
\t\t\ttypes = new Dictionary<int, Type>(16);\n\
\t\t\tContext = null;\n\
\t\t\tinternalBufferBackup = buffer;\n\
\t\t}",
        &format!(
            "\t\tpublic BinaryDataReader() : base(null, null) {TAG}\n\
\t\t{{\n\
\t\t\tinternalBufferBackup = buffer;\n\
\t\t}}"
        ),
        "136: reader ctor()",
    )?;
    let s = replace_once(
        &s,
        "\t\tpublic BinaryDataReader(Stream stream, DeserializationContext context)\n\
\t\t{\n\
\t\t\tbuffer = new byte[102400];\n\
\t\t\ttypes = new Dictionary<int, Type>(16);\n\
\t\t\tbase..ctor(stream, context);\n\
\t\t\tinternalBufferBackup = buffer;\n\
\t\t}",
        &format!(
            "\t\tpublic BinaryDataReader(Stream stream, DeserializationContext context) : base(stream, context) {TAG}\n\
\t\t{{\n\
\t\t\tinternalBufferBackup = buffer;\n\
\t\t}}"
        ),
        "136: reader ctor(stream, context)",
    )?;
    tree.set(p, s);

    // BinaryDataWriter
    let p = format!("{D}/BinaryDataWriter.cs");
    let s = tree
        .get(&p)
        .with_context(|| format!("136: missing {p}"))?
        .to_string();
    let s = replace_once(
        &s,
        "\t\tprivate readonly byte[] small_buffer;\n",
        "\t\tprivate readonly byte[] small_buffer = new byte[16];\n",
        "136: writer small_buffer field",
    )?;
    let s = replace_once(
        &s,
        "\t\tprivate readonly byte[] buffer;\n",
        "\t\tprivate readonly byte[] buffer = new byte[102400];\n",
        "136: writer buffer field",
    )?;
    let s = replace_once(
        &s,
        "\t\tprivate readonly Dictionary<Type, int> types;\n",
        "\t\tprivate readonly Dictionary<Type, int> types = new Dictionary<Type, int>(16, FastTypeComparer.Instance);\n",
        "136: writer types field",
    )?;
    let s = replace_once(
        &s,
        "\t\tpublic BinaryDataWriter()\n\
\t\t{\n\
\t\t\t__Rewind.Note(\"1 part(s) of this method were not recovered: base constructor call not recovered (BaseDataWriter)\");\n\
\t\t\tsmall_buffer = new byte[16];\n\
\t\t\tbuffer = new byte[102400];\n\
\t\t\t__Rewind.Note(\"base constructor call not recovered (BaseDataWriter)\");\n\
\t\t\ttypes = new Dictionary<Type, int>(16, FastTypeComparer.Instance);\n\
\t\t\tContext = null;\n\
\t\t}",
        &format!(
            "\t\tpublic BinaryDataWriter() : base(null, null) {TAG}\n\
\t\t{{\n\
\t\t}}"
        ),
        "136: writer ctor()",
    )?;
    let s = replace_once(
        &s,
        "\t\tpublic BinaryDataWriter(Stream stream, SerializationContext context)\n\
\t\t{\n\
\t\t\tsmall_buffer = new byte[16];\n\
\t\t\tbuffer = new byte[102400];\n\
\t\t\ttypes = new Dictionary<Type, int>(16, FastTypeComparer.Instance);\n\
\t\t\tbase..ctor(stream, context);\n\
\t\t}",
        &format!(
            "\t\tpublic BinaryDataWriter(Stream stream, SerializationContext context) : base(stream, context) {TAG}\n\
\t\t{{\n\
\t\t}}"
        ),
        "136: writer ctor(stream, context)",
    )?;
    tree.set(p, s);

    // WeakGenericCollectionFormatter
    let p = format!("{D}/WeakGenericCollectionFormatter.cs");
    let s = tree
        .get(&p)
        .with_context(|| format!("136: missing {p}"))?
        .to_string();
    let s = replace_once(
        &s,
        "\t\tpublic WeakGenericCollectionFormatter(Type collectionType, Type elementType)\n\
\t\t{\n\
\t\t\tType elementType2 = null;\n\
\t\t\tbase..ctor(collectionType);",
        &format!(
            "\t\tpublic WeakGenericCollectionFormatter(Type collectionType, Type elementType) : base(collectionType) {TAG}\n\
\t\t{{\n\
\t\t\tType elementType2 = null;"
        ),
        "136: WeakGenericCollectionFormatter ctor",
    )?;
    tree.set(p, s);

    Ok((
        0,
        "136: Sirenix constructors (BinaryDataReader x2, BinaryDataWriter x2, WeakGenericCollectionFormatter)".to_string(),
    ))
}
