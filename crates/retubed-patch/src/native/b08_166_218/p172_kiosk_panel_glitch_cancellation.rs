use crate::lib_helpers::relift;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::Result;

const P: &str = "Footlong/Footlong/Content/KioskPanelGlitchController.cs";

const NEW: &str = "\t\tprivate async Awaitable RunTextGlitchLoopAsync(TMP_Text targetText, CancellationToken token)
\t\t{
\t\t\t// REPAIRED (port/REPAIRS.md #172): re-lifted from CG_RunTextGlitchLoopAsync_d__23 with the try region and handlers Rewind did not reconstruct
\t\t\ttry
\t\t\t{
\t\t\t\tawait Awaitable.WaitForSecondsAsync(UnityEngine.Random.Range(_minInitializationDelay, _maxInitializationDelay), token);
\t\t\t\tTextGlitchState glitchState = targetText.GetComponent<TextGlitchState>();
\t\t\t\tif (!glitchState)
\t\t\t\t{
\t\t\t\t\tglitchState = targetText.gameObject.AddComponent<TextGlitchState>();
\t\t\t\t}
\t\t\t\tCanvasGroup canvasGroup = (_targetCanvas ? _targetCanvas.GetComponent<CanvasGroup>() : null);
\t\t\t\twhile (!token.IsCancellationRequested)
\t\t\t\t{
\t\t\t\t\tawait Awaitable.WaitForSecondsAsync(UnityEngine.Random.Range(_minGlitchTime, _maxGlitchTime), token);
\t\t\t\t\tbool canvasVisible = (bool)_targetCanvas && _targetCanvas.gameObject.activeInHierarchy && _targetCanvas.enabled;
\t\t\t\t\tif (canvasVisible && (!canvasGroup || !(canvasGroup.alpha < 0.95f)) && gameObject.activeInHierarchy && targetText.gameObject.activeInHierarchy && _localizedTexts.Count != 0)
\t\t\t\t\t{
\t\t\t\t\t\tTriggerGlitch(targetText, glitchState);
\t\t\t\t\t\tawait Awaitable.WaitForSecondsAsync(UnityEngine.Random.Range(_minGlitchDuration, _maxGlitchDuration), token);
\t\t\t\t\t\tglitchState.Revert();
\t\t\t\t\t}
\t\t\t\t}
\t\t\t}
\t\t\tcatch (OperationCanceledException)
\t\t\t{
\t\t\t}
\t\t\tcatch (Exception arg)
\t\t\t{
\t\t\t\tUnityEngine.Debug.LogError(string.Format(\"Glitch loop failed for {0}: {1}\", targetText.name, arg));
\t\t\t}
\t\t}
";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    if !tree.exists(P) {
        return Ok((0, "172: Footlong not in this tree".into()));
    }
    let (_, msg) = relift(
        tree,
        P,
        "private struct CG_RunTextGlitchLoopAsync_d__23 : IAsyncStateMachine",
        r"private Awaitable RunTextGlitchLoopAsync\(TMP_Text targetText, CancellationToken token\)",
        NEW,
        "172: KioskPanelGlitchController.RunTextGlitchLoopAsync",
    )?;
    Ok((0, msg))
}
