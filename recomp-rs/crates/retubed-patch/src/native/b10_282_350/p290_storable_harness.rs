use crate::lib_helpers::{replace_once, resolve_or_literal};
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Result};

const P: &str = "Footlong/Footlong/Storable.cs";
const TAG: &str = "// REPAIRED (port/REPAIRS.md #290)";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let Some(orig) = tree.get(P) else {
        return Ok((0, "290: Footlong not in this tree".into()));
    };
    if orig.contains(TAG) {
        return Ok((0, "290: already applied".into()));
    }
    let start = resolve_or_literal(
        orig,
        "A1:803:2:0:87:2a3f6938849a533f:024270a8d1f01c4b5431c726:8e431c15fff29fb16316922d",
    )?;
    let start_count = orig.matches(&start).count();
    if start_count != 1 {
        bail!("290: grab point loop x{start_count}");
    }
    let i = orig.find(&start).unwrap();
    let endmark = resolve_or_literal(
        orig,
        "A1:850:1:5:100:2eef77e1f07f629d:2eef77e1f07f629da50153b4:ccd65c45663f9c22d3d3898d",
    )?;
    let Some(rel_j) = orig[i..].find(&endmark) else {
        bail!("290: endmark not found");
    };
    let j0 = i + rel_j;
    let Some(nl_rel) = orig[j0..].find('\n') else {
        bail!("290: endmark newline not found");
    };
    let j = j0 + nl_rel + 1;
    let loop_body = format!(
        "\t\t\t\t\tforeach (GrabPoint current in interactable.Root.GrabPoints) {TAG}: foreach; the finally (0x40EA220) is IDisposable.Dispose + rethrow\n\
\t\t\t\t\t{{\n\
\t\t\t\t\t\tVector3 position3 = current.transform.position;\n\
\t\t\t\t\t\tfloat num21 = position3.x - hoverPosition.x;\n\
\t\t\t\t\t\tfloat num22 = position3.y - hoverPosition.y;\n\
\t\t\t\t\t\tfloat num23 = position3.z - hoverPosition.z;\n\
\t\t\t\t\t\tfloat num24 = num23 * num23 + (num21 * num21 + num22 * num22);\n\
\t\t\t\t\t\tif (num24 <= 0.0625f)\n\
\t\t\t\t\t\t{{\n\
\t\t\t\t\t\t\treturn;\n\
\t\t\t\t\t\t}}\n\
\t\t\t\t\t\tVector3 position4 = current.transform.position;\n\
\t\t\t\t\t\tfloat num27 = position4.x - hoverPosition2.x;\n\
\t\t\t\t\t\tfloat num28 = position4.y - hoverPosition2.y;\n\
\t\t\t\t\t\tfloat num29 = position4.z - hoverPosition2.z;\n\
\t\t\t\t\t\tfloat num30 = num29 * num29 + (num27 * num27 + num28 * num28);\n\
\t\t\t\t\t\tif (num30 <= 0.0625f)\n\
\t\t\t\t\t\t{{\n\
\t\t\t\t\t\t\treturn;\n\
\t\t\t\t\t\t}}\n\
\t\t\t\t\t}}\n"
    );
    let mut s = format!("{}{}{}", &orig[..i], loop_body, &orig[j..]);
    s = replace_once(
        &s,
        "A1:860:2:0:83:43ff89afb020c878:1fcff54e7578f821b3bbe6a9:08c9879e11bcd70c26ab77d5",
        &format!(
            "\t\t\t\t_harnessedTo.Store(this, easeIn: true, ignoreTransform: false, isPlayerInput: false); {TAG}: IStorage slot 8 via 0x4103314, w4 = 1, w5 = w6 = 0\n"
        ),
        "290: store",
    )?;
    s = replace_once(
        &s,
        "A1:751:2:0:237:9b65390d843e7816:0815aaf7857e80f57877278b:9ce5b88c910d0000dc0b021e",
        "",
        "290: OnUpdate note",
    )?;
    s = replace_once(
        &s,
        "A1:946:3:0:199:afd39dfbdce7a5a8:14c50a9c7dd8ecb5265cdee5:7c45e4534901147e0f18f699",
        &format!(
            "\t\t\t\t\t\tharnessed = ((baseItemMassGrams2 < baseItemMassGrams) ? component3 : component); {TAG}: csel &component3 (child2), &component (child), gt on child2 mass > child mass\n"
        ),
        "290: split select",
    )?;
    s = replace_once(
        &s,
        "A1:905:2:0:177:e346a652022ea361:f956990d70d6fd13bea58441:5d97b38e8851de80c1159ce7",
        "",
        "290: CompoundSplit note",
    )?;
    tree.set(P, s);
    Ok((0,
        "290: Storable OnUpdate re-store, CompoundSplit heavier part".into(),
    ))
}
