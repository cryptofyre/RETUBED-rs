use crate::lib_helpers::{regex_replace_once_literal, replace_method};
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Context, Result};
use regex::{Captures, Regex};

const REL: &str = "Footlong/Footlong/PCG/Grid_1.cs";
const TAG: &str = "// REPAIRED (port/REPAIRS.md #104)";

const METHODS: &[(&str, &str)] = &[
    (
        r"public T\[\] GetData1D\(\)",
        "\
\t\tpublic T[] GetData1D()\n\
\t\t{\n\
\t\t\t// REPAIRED (port/REPAIRS.md #104)\n\
\t\t\tT[] array = new T[size.y * size.x];\n\
\t\t\tfor (int y = 0; y < size.y; y++)\n\
\t\t\t{\n\
\t\t\t\tfor (int x = 0; x < size.x; x++)\n\
\t\t\t\t{\n\
\t\t\t\t\tarray[x + y * size.x] = data[x, y];\n\
\t\t\t\t}\n\
\t\t\t}\n\
\t\t\treturn array;\n\
\t\t}\n",
    ),
    (
        r"public void Expand\(Vector2Int amount\)",
        "\
\t\tpublic void Expand(Vector2Int amount)\n\
\t\t{\n\
\t\t\t// REPAIRED (port/REPAIRS.md #104)\n\
\t\t\tExpand(amount.x, amount.y);\n\
\t\t}\n",
    ),
    (
        r"public void Expand\(int x, int y\)",
        "\
\t\tpublic void Expand(int x, int y)\n\
\t\t{\n\
\t\t\t// REPAIRED (port/REPAIRS.md #104)\n\
\t\t\tint width = ((0 > x) ? (-x) : x) + size.x;\n\
\t\t\tint height = ((0 > y) ? (-y) : y) + size.y;\n\
\t\t\tT[,] array = new T[width, height];\n\
\t\t\tint shiftX = x & (x >> 31);\n\
\t\t\tint shiftY = y & (y >> 31);\n\
\t\t\tfor (int i = 0; i < size.x; i++)\n\
\t\t\t{\n\
\t\t\t\tfor (int j = 0; j < size.y; j++)\n\
\t\t\t\t{\n\
\t\t\t\t\tarray[i - shiftX, j - shiftY] = data[i, j];\n\
\t\t\t\t}\n\
\t\t\t}\n\
\t\t\tdata = array;\n\
\t\t\tint x3 = offset.x;\n\
\t\t\tint y3 = offset.y;\n\
\t\t\tsize = new Vector2Int(width, height);\n\
\t\t\toffset = new Vector2Int(shiftX + x3, shiftY + y3);\n\
\t\t}\n",
    ),
    (
        r"public T ReadCell\(Vector2Int coord\)",
        "\
\t\tpublic T ReadCell(Vector2Int coord)\n\
\t\t{\n\
\t\t\t// REPAIRED (port/REPAIRS.md #104)\n\
\t\t\treturn ReadCell(coord.x, coord.y);\n\
\t\t}\n",
    ),
    (
        r"public T ReadCell\(int x, int y\)",
        "\
\t\tpublic T ReadCell(int x, int y)\n\
\t\t{\n\
\t\t\t// REPAIRED (port/REPAIRS.md #104)\n\
\t\t\tint i = x - offset.x;\n\
\t\t\tint j = y - offset.y;\n\
\t\t\tif (i < 0 || j < 0 || size.x <= i || size.y <= j)\n\
\t\t\t{\n\
\t\t\t\treturn default(T);\n\
\t\t\t}\n\
\t\t\treturn data[i, j];\n\
\t\t}\n",
    ),
    (
        r"public void WriteCell\(Vector2Int coord, T value, bool expand = true\)",
        "\
\t\tpublic void WriteCell(Vector2Int coord, T value, bool expand = true)\n\
\t\t{\n\
\t\t\t// REPAIRED (port/REPAIRS.md #104)\n\
\t\t\tWriteCell(coord.x, coord.y, value, expand);\n\
\t\t}\n",
    ),
    (
        r"public Grid\(Vector2Int size, Vector2Int offset\)",
        "\
\t\tpublic Grid(Vector2Int size, Vector2Int offset)\n\
\t\t{\n\
\t\t\t// REPAIRED (port/REPAIRS.md #104)\n\
\t\t\tthis.size = size;\n\
\t\t\tthis.offset = offset;\n\
\t\t\tdata = new T[size.x, size.y];\n\
\t\t}\n",
    ),
];

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let mut s = tree
        .get(REL)
        .with_context(|| format!("104: missing {REL}"))?
        .to_string();
    if s.contains("#104") {
        return Ok((0, "104: already applied".to_string()));
    }

    for &(sig, new_body) in METHODS {
        s = replace_method(&s, sig, new_body)?;
    }

    // WriteCell(int x, int y, ...): keep the recovered expand logic, restore the store
    let re_store = Regex::new(
        r#"T\[,\] array = data;\n(\s*)__Rewind\.Effect\("__store8\(__address\(\(__address\(__reference_arithmetic\(\(t21 [^\n]*\n"#,
    )?;
    let mut n = 0usize;
    s = re_store
        .replace_all(&s, |caps: &Captures<'_>| {
            n += 1;
            let ind = &caps[1];
            format!("{ind}{TAG}\n{ind}data[num7, num8] = value;\n")
        })
        .into_owned();
    if n != 1 {
        bail!("104: WriteCell store: {n} matches");
    }

    // CoordToID: (coords.x - offset.x) + size.x * (coords.y - offset.y)
    let coord_repl = format!(
        "return coords.x - vector2Int.x + vector2Int2.x * (coords.y - vector2Int.y); {TAG}"
    );
    s = regex_replace_once_literal(
        &s,
        r#"return coords\.x - vector2Int\.x \+ vector2Int2\.x \* \(int\)\(\(ulong\)\(__Rewind\.Opaque<long>\("__struct_bits\(coords\)"\)[^\n]*;"#,
        &coord_repl,
        "104: CoordToID",
    )?;

    // max: offset + (max(1, size.x - 1), max(1, size.y - 1))
    let max_repl = format!(
        "return new Vector2Int(((1 >= num) ? 1 : num) + vector2Int.x, ((1 >= num2) ? 1 : num2) + vector2Int.y); {TAG}"
    );
    s = regex_replace_once_literal(
        &s,
        r#"return new Vector2Int\(\(int\)\(\(\(__Rewind\.Opaque<long>\("__struct_bits\(t0\)"\)[^\n]*;"#,
        &max_repl,
        "104: max",
    )?;

    let left = s.matches("__Rewind.Opaque").count()
        + s.matches("__Rewind.Effect").count()
        + s.matches("__Rewind.Reference").count();
    tree.set(REL, s);
    Ok((0,
        format!("104: Grid<T> re-lifted; __Rewind placeholders left in Grid_1.cs: {left}"),
    ))
}
