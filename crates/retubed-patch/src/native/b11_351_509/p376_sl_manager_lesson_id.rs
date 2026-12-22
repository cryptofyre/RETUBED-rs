use crate::lib_helpers::replace_once;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::Result;

const TAG: &str = "// REPAIRED (port/REPAIRS.md #376)";
const P: &str = "Footlong/SL_Manager.cs";
const I: &str = "\t\t\t\t\t\t\t\t";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let Some(s) = tree.get(P) else {
        return Ok((0, "376: Footlong not in this tree".to_string()));
    };
    if s.contains(TAG) {
        return Ok((0, "376: already applied".to_string()));
    }
    let old = format!(
        "{I}__Rewind.Effect(\"__load8(__frame())\");\n\
{I}bool hasValue = localizedString2.HasValue;\n\
{I}long num = (localizedString2.GetValueOrDefault().mRTL_IgnoreArabicFix ? 1L : 0L) | (long)((ulong)(uint)localizedString2.GetValueOrDefault().mRTL_MaxLineLength << 32);\n\
{I}__Rewind.Effect(\"__chunk()\");\n\
{I}string text7;\n\
{I}if (hasValue)\n\
{I}{{\n\
{I}\tlocalizedString.mTerm = __Rewind.Reference<string>(bits);\n\
{I}\tlocalizedString.mRTL_IgnoreArabicFix = (byte)num != 0;\n\
{I}\tlocalizedString.mRTL_MaxLineLength = (int)((ulong)num >> 32);\n\
{I}\tlocalizedString.mRTL_ConvertNumbers = localizedString2.GetValueOrDefault().mRTL_ConvertNumbers;\n\
{I}\tlocalizedString.m_DontLocalizeParameters = localizedString2.GetValueOrDefault().m_DontLocalizeParameters;\n"
    );
    let new = format!(
        "{I}bool hasValue = localizedString2.HasValue;\n\
{I}string text7;\n\
{I}if (hasValue)\n\
{I}{{\n\
{I}\tlocalizedString = localizedString2.GetValueOrDefault(); {TAG}: the whole 0x18-byte copy, term included\n"
    );
    let out = replace_once(s, &old, &new, "376: the lesson-id block")?;
    tree.set(P.to_string(), out);
    Ok((
        0,
        "376: SL_Manager.UpdateUI converts the lesson id".to_string(),
    ))
}
