use crate::lib_helpers::replace_once;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::Result;

const P: &str = "Footlong/Footlong/Interactable.cs";
const TAG: &str = "// REPAIRED (port/REPAIRS.md #317)";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let Some(orig) = tree.get(P) else {
        return Ok((0, "317: Footlong not in this tree".into()));
    };
    if orig.contains(TAG) {
        return Ok((0, "317: already applied".into()));
    }
    let mut s = replace_once(
        orig,
        "A1:1051:3:0:84:3716268acb1e07df:1feb1fe974d00a73c1eae8b9:06219be7cf9e9add2e637807",
        &format!(
            "\t\t\t\t\t\t\tnum7 = (long)((uint)data2 | ((ulong)(uint)data3 << 32));\n\
\t\t\t\t\t\t\tnum8 = (long)((uint)data | ((ulong)(uint)eventReference.Guid.Data4 << 32)); {TAG}: was Data3 alone, sign-extended (Data4 lost)\n"
        ),
        "317: Grabbed multi-grab",
    )?;
    s = replace_once(
        &s,
        "A1:1182:3:0:105:8a5288cc9d2305c0:5a4128bd82a5f2080063ab99:a4686822db11da63dbb6afa4",
        &format!(
            "\t\t\t\t\t\t\t\teventReference = gripAudio.ReleaseMultiple;\n\
\t\t\t\t\t\t\t\tnum7 = (long)((uint)gripAudio.ReleaseMultiple.Guid.Data3 | ((ulong)(uint)gripAudio.ReleaseMultiple.Guid.Data4 << 32)); {TAG}: was Data3 alone, sign-extended (Data4 lost)\n"
        ),
        "317: Dropped ReleaseMultiple",
    )?;
    s = replace_once(
        &s,
        "A1:1187:3:0:101:dcce35fee78b93a1:26629715c308eb97e2ea1755:8e02cdaf0fe5c4ff038bc0a3",
        &format!(
            "\t\t\t\t\t\t\t\teventReference = gripAudio.ReleaseDouble;\n\
\t\t\t\t\t\t\t\tnum7 = (long)((uint)gripAudio.ReleaseDouble.Guid.Data3 | ((ulong)(uint)gripAudio.ReleaseDouble.Guid.Data4 << 32)); {TAG}: was Data3 alone, sign-extended (Data4 lost)\n"
        ),
        "317: Dropped ReleaseDouble",
    )?;
    tree.set(P, s);
    Ok((0,
        "317: Interactable multi-grab grab/release sounds - whole GUID".into(),
    ))
}
