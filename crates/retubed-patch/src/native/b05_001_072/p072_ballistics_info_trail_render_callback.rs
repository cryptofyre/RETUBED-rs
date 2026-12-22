use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Context, Result};

const REL: &str = "Footlong.Ballistics/Footlong/Ballistics/InfoTrailRenderSystem.cs";

const BODY: &str = r#"		private void OnBeginCameraRendering(ScriptableRenderContext ctx, Camera camera)
		{
			// REBUILT (port/REPAIRS.md #072): the enumerator's finally was a swallowing catch plus an unconditional call to
			// IL2CPP's rethrow helper (__native_0x40ECC64), which threw on every camera render
			BulletTrailSettings instance = BulletTrailSettings.Instance;
			if (instance == null || !instance.EnableTrails || instance.TrailMaterialFront == null || instance.TrailMaterialBack == null || instance.EventMaterial == null)
			{
				return;
			}
			foreach (var (renderer, segmentCount) in _activeTrails)
			{
				renderer.Draw(camera, instance, segmentCount);
			}
		}
"#;

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let s = tree
        .get(REL)
        .with_context(|| format!("072: missing {REL}"))?
        .to_string();
    if s.contains("REPAIRS.md #072") {
        return Ok((0, "072: already applied".into()));
    }
    let re = crate::lib_helpers::compile_fancy(
        r"(?ms)^(\t\t)private void OnBeginCameraRendering\(ScriptableRenderContext ctx, Camera camera\)\n\t\t\{\n.*?\n\t\t\}\n(?=\n\t\t\[Preserve\])",
    )?;
    let Some(m) = re.find(&s)? else {
        bail!("072: InfoTrailRenderSystem.OnBeginCameraRendering not found in the expected shape");
    };
    if !m.as_str().contains("__native_0x40ECC64") {
        bail!("072: InfoTrailRenderSystem.OnBeginCameraRendering not found in the expected shape");
    }
    let s = format!("{}{}{}", &s[..m.start()], BODY, &s[m.end()..]);
    tree.set(REL, s);
    Ok((0,
        "072: InfoTrailRenderSystem.OnBeginCameraRendering rebuilt".into(),
    ))
}
