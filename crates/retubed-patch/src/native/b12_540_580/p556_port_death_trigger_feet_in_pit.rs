use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Result};
use regex::Regex;

const TAG: &str = "// PORT (port/REPAIRS.md #556)";
const P: &str = "Footlong/Footlong/DeathTrigger.cs";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let Some(orig) = tree.get(P) else {
        return Ok((0, "556: no DeathTrigger in the tree - nothing to do".to_string()));
    };
    if orig.contains(TAG) {
        return Ok((0, "556: already applied".to_string()));
    }

    let re = Regex::new(r"(?m)^([ \t]*)private void OnTriggerEnter\(Collider other\)[ \t]*\r?$")?;
    let ms: Vec<_> = re.captures_iter(orig).collect();
    if ms.len() != 1 {
        bail!("556: OnTriggerEnter: expected once, found {}", ms.len());
    }
    let m0 = ms[0].get(0).unwrap();
    let ind = ms[0].get(1).unwrap().as_str();
    let nl = if orig.contains("\r\n") { "\r\n" } else { "\n" };

    let add = format!(
        "{ind}{TAG}: the player's feet inside this trigger count as entering it (the body capsule can stop short
{ind}// of a shallow pit trigger: see port/patches/556_PORT_DeathTrigger_feet_in_pit.py)
{ind}private Collider portOwnCollider;

{ind}private float portNextFeetCheck;

{ind}private void FixedUpdate()
{ind}{{
{ind}\tif (Time.unscaledTime < portNextFeetCheck)
{ind}\t{{
{ind}\t\treturn;
{ind}\t}}
{ind}\tPlayer player = Singleton<Player>.I;
{ind}\tif (player == null || player.IsDead)
{ind}\t{{
{ind}\t\treturn;
{ind}\t}}
{ind}\tif (portOwnCollider == null)
{ind}\t{{
{ind}\t\tportOwnCollider = GetComponent<Collider>();
{ind}\t\tif (portOwnCollider == null)
{ind}\t\t{{
{ind}\t\t\tportNextFeetCheck = float.MaxValue;
{ind}\t\t\treturn;
{ind}\t\t}}
{ind}\t}}
{ind}\tif (!portOwnCollider.enabled || !portOwnCollider.isTrigger || portOwnCollider is MeshCollider)
{ind}\t{{
{ind}\t\treturn;
{ind}\t}}
{ind}\tVector3 feet = player.transform.position + Vector3.up * 0.02f;
{ind}\tif (!portOwnCollider.bounds.Contains(feet) || (portOwnCollider.ClosestPoint(feet) - feet).sqrMagnitude > 1E-08f)
{ind}\t{{
{ind}\t\treturn;
{ind}\t}}
{ind}\tCollider body = player.GetComponent<Collider>();
{ind}\tif (body == null)
{ind}\t{{
{ind}\t\treturn;
{ind}\t}}
{ind}\tportNextFeetCheck = Time.unscaledTime + 1f;
{ind}\tDebug.Log(\"[DeathTrigger] the player's feet are inside '\" + name + \"' (body capsule not touching it): treated as entering\");
{ind}\tOnTriggerEnter(body);
{ind}}}

"
    )
    .replace('\n', nl);

    let s = format!("{}{}{}", &orig[..m0.start()], add, &orig[m0.start()..]);
    tree.set(P.to_string(), s);
    Ok((
        0,
        "556: DeathTrigger - feet inside the trigger count as entering (shallow pit)".to_string(),
    ))
}
