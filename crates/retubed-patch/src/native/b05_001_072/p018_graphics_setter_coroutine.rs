use crate::lib_helpers::{block_end, resolve_required};
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Context, Result};
use regex::Regex;

const REL: &str = "Assembly-CSharp/GraphicsSetter.cs";
const SM_ANCHOR: &str =
    "A1:13:2:0:65:9648b5e1ac794ae8:6ab53bb44c4d48fec1033eae:58eb1cac4eb8b784150fa538";

const NEW_METHOD: &str = r#"	// REPAIRED (port/REPAIRS.md #018): compiler state machine re-sugared to a coroutine.
	private IEnumerator delayedSetting()
	{
		yield return new WaitForSeconds(0.1f);
		while (Camera.main == null)
		{
			yield return null;
		}
		XRSettings.eyeTextureResolutionScale = defaultRenderScale;
		((UniversalRenderPipelineAsset)GraphicsSettings.currentRenderPipeline).renderScale = defaultRenderScale;
		Camera.main.GetComponent<UniversalAdditionalCameraData>().antialiasing = AntialiasingMode.None;
		Camera.main.GetComponent<UniversalAdditionalCameraData>().renderPostProcessing = false;
		QualitySettings.antiAliasing = antiAliasing;
		Debug.Log("[GraphicsSetter] Set Unity graphics settings");
		int tries = 0;
		while (OVRManager.instance == null && tries < 10)
		{
			tries++;
			Debug.Log("[GraphicsSetter] OVRManager not initialized yet, waiting...");
			yield return new WaitForSeconds(0.1f);
		}
		if (!(OVRManager.instance != null))
		{
			Debug.Log("[GraphicsSetter] OVRManager was still null and I gave up!");
		}
	}"#;

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let s = tree
        .get(REL)
        .with_context(|| format!("018: missing {REL}"))?
        .to_string();
    if s.contains("REPAIRED (port/REPAIRS.md #018)") {
        return Ok((0, "018: already applied".into()));
    }

    // 1) drop the hand-expanded state machine class
    let sm_text = resolve_required(&s, SM_ANCHOR, "018: state machine anchor")?;
    let a = s
        .find(&sm_text)
        .ok_or_else(|| anyhow::anyhow!("018: state machine anchor not found"))?;
    let brace = s[a..]
        .find('{')
        .map(|d| a + d)
        .ok_or_else(|| anyhow::anyhow!("018: missing opening brace"))?;
    let z = block_end(&s, brace)?;
    let s = format!("{}{}", &s[..a], s[z..].trim_start_matches(&['\r', '\n'][..]));

    // 2) replace the stub iterator method with the real coroutine
    let re = Regex::new(
        r"\t\[IteratorStateMachine\(typeof\(CG_delayedSetting_d__7\)\)\]\n\tprivate IEnumerator delayedSetting\(\)\n\t\{",
    )?;
    let m = re
        .find(&s)
        .ok_or_else(|| anyhow::anyhow!("018: delayedSetting anchor"))?;
    let z = block_end(&s, m.end() - 1)?;
    let s = format!("{}{}{}", &s[..m.start()], NEW_METHOD, &s[z..]);
    if s.contains("CG_delayedSetting_d__7") {
        bail!("018: CG_delayedSetting_d__7 still present");
    }

    tree.set(REL, s);
    Ok((0,
        "018: applied (GraphicsSetter.delayedSetting re-sugared)".into(),
    ))
}
