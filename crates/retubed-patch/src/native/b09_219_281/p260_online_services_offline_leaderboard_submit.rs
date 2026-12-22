use crate::lib_helpers::replace_once;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::Result;

const P: &str = "Footlong/Footlong/OnlineServices.cs";
const TAG: &str = "// REPAIRED (port/REPAIRS.md #260)";

fn guard(what: &str) -> String {
    format!(
        "\t\t\tif (_bcw == null) {TAG}: PORT - no brainCloud wrapper on PC (#077); an offline Quest posts nothing and never calls onComplete\n\
\t\t\t{{\n\
\t\t\t\tDebug.Log(\"[OnlineServices] Offline: {what} for leaderboard \" + leaderboardId + \" not sent.\");\n\
\t\t\t\treturn;\n\
\t\t\t}}\n"
    )
}

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    if !tree.exists(P) {
        return Ok((0, "260: no Footlong in the tree - nothing to do".into()));
    }
    let mut s = tree.get(P).unwrap().to_string();
    if s.contains(TAG) {
        return Ok((0, "260: already applied".into()));
    }

    let sig1 = "\t\tpublic static void SendLeaderboardScore(string leaderboardId, long score, Action onComplete)\n\t\t{\n";
    s = replace_once(
        &s,
        sig1,
        &format!("{sig1}{}", guard("score")),
        "260: SendLeaderboardScore",
    )?;

    let sig2 = "\t\tpublic static void SendDynamicLeaderboardScore(BraincloudLeaderboardConfig config, string leaderboardId, long score, Action onComplete)\n\t\t{\n";
    s = replace_once(
        &s,
        sig2,
        &format!("{sig2}{}", guard("score (dynamic)")),
        "260: SendDynamicLeaderboardScore",
    )?;

    tree.set(P, s);
    Ok((0,
        "260: OnlineServices - leaderboard submits return when there is no brainCloud wrapper (PC offline)".into(),
    ))
}
