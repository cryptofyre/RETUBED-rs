use crate::lib_helpers::replace_once;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::Result;

const TAG: &str = "// REPAIRED (port/REPAIRS.md #503)";
const REL: &str = "Footlong/Footlong/GrabPoint.cs";
const I: &str = "\t\t\t\t\t\t";
const J: &str = "\t\t\t\t\t";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let Some(mut s) = tree.get(REL).map(str::to_string) else {
        return Ok((0, "503: Footlong not in this tree".to_string()));
    };
    if s.contains(TAG) {
        return Ok((0, "503: already applied".to_string()));
    }
    let sites = [
        (
            format!("{I}tangent = Vector3.right;\n{I}faceR = Vector3.up;\n{I}num16 = boxSize.y * -0.5f;\n"),
            format!(
                "{I}tangent = Vector3.right;\n{I}faceR = Vector3.up;\n{I}num16 = boxSize.y * -0.5f;\n\
{I}num4 = boxSize.z * 0.5f; {TAG}: edge 4 fmul s14, s12, s8 @0x4C77DA4\n"
            ),
            "503: edge 4",
        ),
        (
            format!("{I}tangent = Vector3.down;\n{I}faceR = Vector3.right;\n{I}num13 = boxSize.x * -0.5f;\n"),
            format!(
                "{I}tangent = Vector3.down;\n{I}faceR = Vector3.right;\n{I}num13 = boxSize.x * -0.5f;\n\
{I}num = boxSize.z * 0.5f; {TAG}: edge 7 fmul s14, s12, s8 @0x4C77CC8\n"
            ),
            "503: edge 7",
        ),
        (
            format!(
                "{I}tangent = Vector3.forward;\n{I}faceR = Vector3.right;\n{I}num20 = boxSize.y * 0.5f;\n{I}num19 = boxSize.x * -0.5f;\n"
            ),
            format!(
                "{I}tangent = Vector3.forward;\n{I}faceR = Vector3.right;\n{I}num20 = boxSize.y * 0.5f;\n{I}num19 = boxSize.x * -0.5f;\n\
{I}num2 = boxSize.z * 0.5f; {TAG}: edge 11 fmul s14, s12, s8 @0x4C777EC\n\
{I}num3 = 0f - boxSize.z * 0.5f; {TAG}: edge 11 fnmul s15, s12, s8 @0x4C777F0\n"
            ),
            "503: edge 11",
        ),
        (
            format!(
                "{I}tangent = Vector3.forward;\n{I}faceR = Vector3.down;\n{I}num19 = boxSize.x * 0.5f;\n{I}num20 = boxSize.y * 0.5f;\n"
            ),
            format!(
                "{I}tangent = Vector3.forward;\n{I}faceR = Vector3.down;\n{I}num19 = boxSize.x * 0.5f;\n{I}num20 = boxSize.y * 0.5f;\n\
{I}num2 = boxSize.z * 0.5f; {TAG}: edge 10 fmul s14, s12, s8 @0x4C77E88\n\
{I}num3 = 0f - boxSize.z * 0.5f; {TAG}: edge 10 fnmul s15, s12, s8 @0x4C77E8C\n"
            ),
            "503: edge 10",
        ),
        (
            format!(
                "{J}tangent = Vector3.forward;\n{J}faceR = Vector3.left;\n{J}num19 = boxSize.x * 0.5f;\n{J}num20 = boxSize.y * -0.5f;\n"
            ),
            format!(
                "{J}tangent = Vector3.forward;\n{J}faceR = Vector3.left;\n{J}num19 = boxSize.x * 0.5f;\n{J}num20 = boxSize.y * -0.5f;\n\
{J}num2 = boxSize.z * 0.5f; {TAG}: edge 9 fmul s14, s12, s8 @0x4C77B28\n\
{J}num3 = 0f - boxSize.z * 0.5f; {TAG}: edge 9 fnmul s15, s12, s8 @0x4C77B2C\n"
            ),
            "503: edge 9",
        ),
    ];

    for (old, new, label) in &sites {
        s = replace_once(&s, old, new, label)?;
    }
    tree.set(REL.to_string(), s);
    Ok((
        0,
        "503: GrabPoint.BoxUtil.GetEdge edges 4, 7, 9, 10, 11 get their z coordinates".to_string(),
    ))
}
