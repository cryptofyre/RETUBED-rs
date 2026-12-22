use crate::lib_helpers::replace_method_anchored;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::Result;

const P: &str = "Footlong/Footlong/EnglishObjectiveHumanizer.cs";
const TAG: &str = "// REPAIRED (port/REPAIRS.md #285)";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let Some(orig) = tree.get(P) else {
        return Ok((0, "285: Footlong not in this tree".into()));
    };
    if orig.contains(TAG) {
        return Ok((0, "285: already applied".into()));
    }
    let new_method = format!(
        "\t\tprivate static string FormatFlagsEnumName<TEnum>(TEnum value) where TEnum : struct, Enum\n\
\t\t{{\n\
\t\t\t{TAG}: re-lifted from the TagSosigRole instance 0x5E4F7E8\n\
\t\t\tList<string> list = new List<string>();\n\
\t\t\tforeach (TEnum item in Enum.GetValues(typeof(TEnum)))\n\
\t\t\t{{\n\
\t\t\t\tif (Convert.ToInt64(item) != 0L && value.HasFlag(item))\n\
\t\t\t\t{{\n\
\t\t\t\t\tlist.Add(FormatEnumName(item.ToString()));\n\
\t\t\t\t}}\n\
\t\t\t}}\n\
\t\t\tswitch (list.Count)\n\
\t\t\t{{\n\
\t\t\tcase 1:\n\
\t\t\t\treturn list[0];\n\
\t\t\tcase 0:\n\
\t\t\t\treturn FormatEnumName(value.ToString());\n\
\t\t\tdefault:\n\
\t\t\t{{\n\
\t\t\t\tStringBuilder stringBuilder = new StringBuilder();\n\
\t\t\t\tfor (int i = 0; i < list.Count - 1; i++)\n\
\t\t\t\t{{\n\
\t\t\t\t\tif (i != 0)\n\
\t\t\t\t\t{{\n\
\t\t\t\t\t\tstringBuilder.Append(\", \");\n\
\t\t\t\t\t}}\n\
\t\t\t\t\tstringBuilder.Append(list[i]);\n\
\t\t\t\t}}\n\
\t\t\t\tstringBuilder.Append(\" or \").Append(list[list.Count - 1]);\n\
\t\t\t\treturn stringBuilder.ToString();\n\
\t\t\t}}\n\
\t\t\t}}\n\
\t\t}}"
    );
    let s = replace_method_anchored(
        orig,
        "A1:1368:1:2:88:3968b8fdac6c7dbb:3968b8fdac6c7dbb0b2b9b44:8a6e5fddb77ea68e8d7bcd37",
        &new_method,
        "285: FormatFlagsEnumName",
    )?;
    tree.set(P, s);
    Ok((0,
        "285: EnglishObjectiveHumanizer.FormatFlagsEnumName re-lifted".into(),
    ))
}
