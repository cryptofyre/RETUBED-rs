use crate::lib_helpers::replace_once;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::Result;

const P: &str = "Footlong/Footlong/MagazineCarrierLifter.cs";
const TAG: &str = "// REPAIRED (port/REPAIRS.md #242)";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    if !tree.exists(P) {
        return Ok((0, "242: Footlong not in this tree".into()));
    }
    let mut s = tree.get(P).unwrap().to_string();
    if s.contains(TAG) {
        return Ok((0, "242: already applied".into()));
    }
    if !s.contains("ReadAnimation(") {
        return Ok((
            0,
            "242: MagazineCarrierLifter.ReadAnimation removed upstream (v200609+)".into(),
        ));
    }

    let t = "\t\t\t\t\t\t\t";
    let old = format!(
        "{t}long num7 = __Rewind.Opaque<long>(\"__address(__reference_arithmetic((t9 + (((conv.i8(t10) << 32) + -4294967296L) >> 29))))\");\n\
{t}int value = __Rewind.Opaque<int>(\"__load4(__address((t15 + 32L)))\");\n\
{t}int value2 = __Rewind.Opaque<int>(\"__load4(__address((t15 + 36L)))\");\n"
    );
    let new = format!(
        "{t}int value = BitConverter.SingleToInt32Bits(middle[num - 1].pos); {TAG}: [middle + 0x20 + 8 * (Length - 1)]\n\
{t}int value2 = BitConverter.SingleToInt32Bits(middle[num - 1].value); {TAG}: [... + 4]\n"
    );
    s = replace_once(&s, &old, &new, "242: last keyframe")?;
    s = replace_once(
        &s,
        "A1:1191:2:0:224:7983574bf086ee3b:76dc1bea425d780d79b7ead8:ef2ec5cd457a81ddeb8ea807",
        "",
        "242: note",
    )?;

    tree.set(P, s);
    Ok((0,
        "242: MagazineCarrierLifter.ReadAnimation last keyframe".into(),
    ))
}
