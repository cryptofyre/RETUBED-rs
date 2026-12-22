use crate::lib_helpers::replace_once;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::Result;

const TAG: &str = "// REPAIRED (port/REPAIRS.md #420)";
const P: &str = "I2.Runtime/I2/Loc/LocalizationManager.cs";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let Some(s) = tree.get(P) else {
        return Ok((
            0,
            "420: no I2.Runtime in the tree - nothing to do".to_string(),
        ));
    };
    if s.contains(TAG) {
        return Ok((0, "420: already applied".to_string()));
    }
    let old = "A1:374:8:0:192:50fa8f35af5de657:2b6c11ba852ae6c301f336fb:2b6c11ba852ae6c301f336fb";
    let new = format!(
        "\t\tpublic static void InitializeIfNeeded()\n\
\t\t{{\n\
\t\t\tif (string.IsNullOrEmpty(mCurrentLanguage) || Sources.Count == 0)\n\
\t\t\t{{\n\
\t\t\t\tAutoLoadGlobalParamManagers();\n\
\t\t\t\tUpdateSources(); {TAG}: bl 0x86BFB20 at 0x86BF92C\n\
\t\t\t\tSelectStartupLanguage();\n\
\t\t\t}}\n\
\t\t}}"
    );
    let out = replace_once(s, old, &new, "420: InitializeIfNeeded anchor")?;
    tree.set(P.to_string(), out);
    Ok((
        0,
        "420: LocalizationManager.InitializeIfNeeded calls UpdateSources again".to_string(),
    ))
}
