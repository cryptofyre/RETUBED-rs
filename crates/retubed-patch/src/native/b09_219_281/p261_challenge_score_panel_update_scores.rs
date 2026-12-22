use crate::lib_helpers::{remove_type, replace_method};
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Result};

const P: &str = "Footlong/Footlong/Challenge/ChallengeSelection/ChallengeScorePanel.cs";
const TAG: &str = "// REPAIRED (port/REPAIRS.md #261)";
const DECL: &str = "private struct CG_UpdateScores_d__15 : IAsyncStateMachine";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    if !tree.exists(P) {
        return Ok((0, "261: no Footlong in the tree - nothing to do".into()));
    }
    let s = tree.get(P).unwrap().to_string();
    if s.contains(TAG) {
        return Ok((0, "261: already applied".into()));
    }
    let decl_cnt = s.matches(DECL).count();
    if decl_cnt != 1 {
        bail!("261: state machine x{decl_cnt}");
    }
    if s.matches("throw null;").count() != 1 {
        bail!("261: expected the single `throw null` MoveNext");
    }

    let new_method = format!(
        "\t\tprivate async Task UpdateScores(CancellationTokenSource cts)\n\
\t\t{{\n\
\t\t\t{TAG}: re-lifted from <UpdateScores>d__15.MoveNext (0x4FFB1C4); try regions from its LSDA\n\
\t\t\tif (_useDummyData)\n\
\t\t\t{{\n\
\t\t\t\tUnityEngine.Debug.Log(\"!USING DUMMY DATA!\");\n\
\t\t\t\tPopulateDummyData();\n\
\t\t\t\treturn;\n\
\t\t\t}}\n\
\t\t\ttry\n\
\t\t\t{{\n\
\t\t\t\t_debugText.gameObject.SetActive(value: false);\n\
\t\t\t\tif (!OnlineServices.IsLoggedIn)\n\
\t\t\t\t{{\n\
\t\t\t\t\tthrow new AccessViolationException(\"Not logged into OnlineServices!\");\n\
\t\t\t\t}}\n\
\t\t\t\tstring[] array = _challenge.id.ToString().Split('/');\n\
\t\t\t\tstring text = array[array.Length - 1];\n\
\t\t\t\tif (_challenge.isIpsec)\n\
\t\t\t\t{{\n\
\t\t\t\t\ttext += _ipsecMode.ToString();\n\
\t\t\t\t}}\n\
\t\t\t\tLeaderboardScores scores = await OnlineServices.GetLeaderboardScores(\"challenge_\" + text, global::BrainCloud.BrainCloudSocialLeaderboard.SortOrder.HIGH_TO_LOW, 10);\n\
\t\t\t\tLeaderboardEntry[] globalScores = scores.GlobalRelativeScores;\n\
\t\t\t\tif (globalScores == null || globalScores.Length == 0)\n\
\t\t\t\t{{\n\
\t\t\t\t\tglobalScores = scores.GlobalTopScores;\n\
\t\t\t\t}}\n\
\t\t\t\tLeaderboardEntry[] friendsScores = scores.FriendsScores;\n\
\t\t\t\tfor (int i = 0; i < _globalLeaderboardEntries.Length; i++)\n\
\t\t\t\t{{\n\
\t\t\t\t\tif (i < globalScores.Length)\n\
\t\t\t\t\t{{\n\
\t\t\t\t\t\t_globalLeaderboardEntries[i].gameObject.SetActive(value: true);\n\
\t\t\t\t\t\t_globalLeaderboardEntries[i].SetEntry(globalScores[i]);\n\
\t\t\t\t\t}}\n\
\t\t\t\t\telse\n\
\t\t\t\t\t{{\n\
\t\t\t\t\t\t_globalLeaderboardEntries[i].gameObject.SetActive(value: false);\n\
\t\t\t\t\t}}\n\
\t\t\t\t}}\n\
\t\t\t\tfor (int j = 0; j < _globalLeaderboardEntries.Length; j++) {TAG}: the bound is the global entries' length (0x4FFB5B4), as shipped\n\
\t\t\t\t{{\n\
\t\t\t\t\tif (j < friendsScores.Length)\n\
\t\t\t\t\t{{\n\
\t\t\t\t\t\t_friendsLeaderboardEntries[j].gameObject.SetActive(value: true);\n\
\t\t\t\t\t\t_friendsLeaderboardEntries[j].SetEntry(friendsScores[j]);\n\
\t\t\t\t\t}}\n\
\t\t\t\t\telse\n\
\t\t\t\t\t{{\n\
\t\t\t\t\t\t_friendsLeaderboardEntries[j].gameObject.SetActive(value: false);\n\
\t\t\t\t\t}}\n\
\t\t\t\t}}\n\
\t\t\t\tFadeInPanel();\n\
\t\t\t}}\n\
\t\t\tcatch (OperationCanceledException)\n\
\t\t\t{{\n\
\t\t\t\tUnityEngine.Debug.Log(\"ChallengeScorePanel: Score update cancelled due to challenge change.\");\n\
\t\t\t}}\n\
\t\t\tcatch (Exception ex)\n\
\t\t\t{{\n\
\t\t\t\tUnityEngine.Debug.Log(\"ChallengeScorePanel: Error updating scores: \" + ex.Message);\n\
\t\t\t\tif (_showDebugText)\n\
\t\t\t\t{{\n\
\t\t\t\t\t_debugText.gameObject.SetActive(value: true);\n\
\t\t\t\t\t_debugText.text = \"Error updating scores: \" + ex.Message;\n\
\t\t\t\t}}\n\
\t\t\t\tChallengeLeaderboardEntry[] friendsLeaderboardEntries = _friendsLeaderboardEntries;\n\
\t\t\t\tforeach (ChallengeLeaderboardEntry entry in friendsLeaderboardEntries)\n\
\t\t\t\t{{\n\
\t\t\t\t\tentry.gameObject.SetActive(value: false);\n\
\t\t\t\t}}\n\
\t\t\t\tChallengeLeaderboardEntry[] globalLeaderboardEntries = _globalLeaderboardEntries;\n\
\t\t\t\tforeach (ChallengeLeaderboardEntry entry2 in globalLeaderboardEntries)\n\
\t\t\t\t{{\n\
\t\t\t\t\tentry2.gameObject.SetActive(value: false);\n\
\t\t\t\t}}\n\
\t\t\t\tFadeInPanel();\n\
\t\t\t}}\n\
\t\t}}\n"
    );

    let s = remove_type(&s, DECL)?;
    let s = replace_method(
        &s,
        r"private Task UpdateScores\(CancellationTokenSource cts\)",
        &new_method,
    )?;
    tree.set(P, s);
    Ok((0,
        "261: ChallengeScorePanel.UpdateScores re-lifted (offline: error text, entries hidden, panel fades in)".into(),
    ))
}
