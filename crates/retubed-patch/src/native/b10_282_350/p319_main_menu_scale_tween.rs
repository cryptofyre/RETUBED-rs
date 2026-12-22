use crate::lib_helpers::replace_once;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::Result;

const P: &str = "Footlong/Footlong/MainMenuController.cs";
const TAG: &str = "// REPAIRED (port/REPAIRS.md #319)";

fn fix(s: &str, target_expr: &str, lambda_body: &str, label: &str) -> Result<String> {
    let old = format!(
        "\t\t\tTransform target = {target_expr};\n\
\t\t\tTweenCallback onComplete = target.DOScale(Vector3.zero, 0.2f).onComplete;\n\
\t\t\tTweenCallback b = () =>\n\
\t\t\t{{\n\
{lambda_body}\n\
\t\t\t}};\n\
\t\t\tDelegate obj = Delegate.Combine(onComplete, b);\n\
\t\t\tif ((object)obj != null)\n\
\t\t\t{{\n\
\t\t\t\ttarget.DOScale(Vector3.zero, 0.2f).onComplete = (TweenCallback)obj;\n\
\t\t\t}}\n\
\t\t\telse\n\
\t\t\t{{\n\
\t\t\t\ttarget.DOScale(Vector3.zero, 0.2f).onComplete = null;\n\
\t\t\t}}"
    );
    let new = format!(
        "\t\t\tTransform target = {target_expr};\n\
\t\t\tTweener tween = target.DOScale(Vector3.zero, 0.2f); {TAG}: one tween (0x4CEF260 / 0x4CEF3C4), its onComplete gets the lambda\n\
\t\t\tTweenCallback onComplete = tween.onComplete;\n\
\t\t\tTweenCallback b = () =>\n\
\t\t\t{{\n\
{lambda_body}\n\
\t\t\t}};\n\
\t\t\ttween.onComplete = (TweenCallback)Delegate.Combine(onComplete, b); {TAG}"
    );
    replace_once(s, &old, &new, &format!("319: {label}"))
}

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let Some(orig) = tree.get(P) else {
        return Ok((0, "319: no Footlong in the tree - nothing to do".into()));
    };
    if orig.contains(TAG) {
        return Ok((0, "319: already applied".into()));
    }
    let s = fix(
        orig,
        "_startupOptions.Canvas.transform",
        "\t\t\t\t_startupOptionsObj.SetActive(value: false);\n\
\t\t\t\tgameObject.SetActive(value: true);\n\
\t\t\t\tgameObject.transform.DOScale(defaultScale, 0.2f);",
        "BackToMainMenu",
    )?;
    let s = fix(
        &s,
        "transform",
        "\t\t\t\tgameObject.SetActive(value: false);\n\
\t\t\t\t_startupOptionsObj.SetActive(value: true);",
        "LoadSlot",
    )?;
    tree.set(P, s);
    Ok((0,
        "319: MainMenuController BackToMainMenu / LoadSlot - one scale tween each".into(),
    ))
}
