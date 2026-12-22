use crate::lib_helpers::replace_once;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{Context, Result};

const REL: &str = "Footlong/Footlong/OnlineServices.cs";

const ANCHOR_A: &str =
    "A1:848:4:0:65:7ba244b201439b16:782af4473bef5647489286c8:782af4473bef5647489286c8";
const ANCHOR_B: &str =
    "A1:863:3:0:90:58319ec2736eaf82:79e9559a40b6a78c9c5d9857:79e9559a40b6a78c9c5d9857";

const REPL_A: &str = "\
\t\tprotected override void OnAwake()\n\
\t\t{\n\
\t\t\tif (!Application.isMobilePlatform)\n\
\t\t\t{\n\
\t\t\t\t// PORT (port/REPAIRS.md #077): no brainCloud client / account provider on PC yet\n\
\t\t\t\t_state = AuthState.Offline;\n\
\t\t\t\tDebug.Log(\"[OnlineServices] PC: offline (no brainCloud client).\");\n\
\t\t\t\treturn;\n\
\t\t\t}\n\
\t\t\tif (_bcw == null)\n\
\t\t\t{";

const REPL_B: &str = "\
\t\tprivate void OnApplicationQuit()\n\
\t\t{\n\
\t\t\t_bcw?.LogoutOnApplicationQuit(forgetUser: false); // PORT (#077): null when offline";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let s = tree
        .get(REL)
        .with_context(|| format!("077: missing {REL}"))?
        .to_string();
    if s.contains("REPAIRS.md #077") {
        return Ok((0, "077: already applied".to_string()));
    }
    let s = replace_once(&s, ANCHOR_A, REPL_A, "077: OnAwake anchor")?;
    let s = replace_once(&s, ANCHOR_B, REPL_B, "077: OnApplicationQuit anchor")?;
    tree.set(REL, s);
    Ok((0, "077: OnlineServices offline on PC".to_string()))
}
