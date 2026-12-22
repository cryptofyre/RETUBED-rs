use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Result};

const P: &str = "Footlong/Footlong/PCG/LootPoint.cs";
const TAG: &str = "// REPAIRED (port/REPAIRS.md #223)";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    if !tree.exists(P) {
        return Ok((0, "223: LootPoint not in the tree".into()));
    }
    let s = tree.get(P).unwrap().to_string();
    if s.contains(TAG) {
        return Ok((0, "223: already applied".into()));
    }

    let start = "\t\t\t\t\t\t\tlayoutItem.LayoutRotate();\n\
\t\t\t\t\t\t\tenumerator = list.GetEnumerator();\n\
\t\t\t\t\t\t\tenumerator2 = enumerator;\n\
\t\t\t\t\t\t\twhile (true)\n\
\t\t\t\t\t\t\t{\n\
\t\t\t\t\t\t\t\ttry\n\
\t\t\t\t\t\t\t\t{\n\
\t\t\t\t\t\t\t\t\tif (!enumerator2.MoveNext())\n\
\t\t\t\t\t\t\t\t\t{\n\
\t\t\t\t\t\t\t\t\t\tbreak;\n\
\t\t\t\t\t\t\t\t\t}\n\
\t\t\t\t\t\t\t\t\tenumerator2.Current.LayoutRotate();\n\
\t\t\t\t\t\t\t\t\tcontinue;\n\
\t\t\t\t\t\t\t\t}\n\
\t\t\t\t\t\t\t\tcatch (Exception)\n\
\t\t\t\t\t\t\t\t{\n\
\t\t\t\t\t\t\t\t}\n\
\t\t\t\t\t\t\t\tbreak;\n\
\t\t\t\t\t\t\t}\n\
\t\t\t\t\t\t\t__Rewind.Effect(\"__native_0x4101844(__frame(), ";

    if s.matches(start).count() != 1 {
        bail!("223: rotate branch not found");
    }
    let i = s.find(start).unwrap();
    let nl = s[i + start.len()..]
        .find('\n')
        .ok_or_else(|| anyhow::anyhow!("223: newline after effect not found"))?;
    let j = i + start.len() + nl + 1;
    if !s[j..].starts_with("\t\t\t\t\t\t\tItems.Add(layoutItem);\n") {
        bail!("223: Items.Add not where expected");
    }

    let replacement = format!(
        "\t\t\t\t\t\t\tlayoutItem.LayoutRotate();\n\
\t\t\t\t\t\t\tforeach (LayoutItem item in list) {TAG}: foreach with its finally (Dispose), not a swallowing catch + Effect\n\
\t\t\t\t\t\t\t{{\n\
\t\t\t\t\t\t\t\titem.LayoutRotate();\n\
\t\t\t\t\t\t\t}}\n"
    );
    let out = format!("{}{}{}", &s[..i], replacement, &s[j..]);
    tree.set(P, out);
    Ok((0,
        "223: LootPoint.LayoutColumn.TryFitItem (rotate-and-fit foreach)".into(),
    ))
}
