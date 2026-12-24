use crate::lib_helpers::resolve_or_literal;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Context, Result};

const TAG: &str = "// PORT (port/REPAIRS.md #401)";
const NEW: &str = "Footlong/Footlong/PortCompat/PortGameEvents.cs";

const SHIM: &str = "// Port-added (port/REPAIRS.md #401) - NOT recovered code: gunshot / explosion notifications for port features (the\n\
// PC spectator camera's shake). Raised from FirearmBase.Fire, SosigGun.TryToFire and the *Explosion.Explode methods.\n\
// Each subscriber runs in its own try/catch: nothing a subscriber does can reach the game's code path.\n\
using System;\n\
using UnityEngine;\n\
\n\
namespace Footlong.PortCompat\n\
{\n\
\tpublic static class PortGameEvents\n\
\t{\n\
\t\t// (position, source object)\n\
\t\tpublic static event Action<Vector3, UnityEngine.Object> Shot;\n\
\n\
\t\tpublic static event Action<Vector3, UnityEngine.Object> Explosion;\n\
\n\
\t\tpublic static void RaiseShot(Vector3 position, UnityEngine.Object source)\n\
\t\t{\n\
\t\t\tRaise(Shot, position, source);\n\
\t\t}\n\
\n\
\t\tpublic static void RaiseExplosion(Vector3 position, UnityEngine.Object source)\n\
\t\t{\n\
\t\t\tRaise(Explosion, position, source);\n\
\t\t}\n\
\n\
\t\tprivate static void Raise(Action<Vector3, UnityEngine.Object> handlers, Vector3 position, UnityEngine.Object source)\n\
\t\t{\n\
\t\t\tif (handlers == null)\n\
\t\t\t{\n\
\t\t\t\treturn;\n\
\t\t\t}\n\
\t\t\tforeach (Delegate d in handlers.GetInvocationList())\n\
\t\t\t{\n\
\t\t\t\ttry\n\
\t\t\t\t{\n\
\t\t\t\t\t((Action<Vector3, UnityEngine.Object>)d)(position, source);\n\
\t\t\t\t}\n\
\t\t\t\tcatch (Exception ex)\n\
\t\t\t\t{\n\
\t\t\t\t\tDebug.LogException(ex);\n\
\t\t\t\t}\n\
\t\t\t}\n\
\t\t}\n\
\t}\n\
}\n";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    if !tree.exists("Footlong/Footlong/FirearmBase.cs") {
        return Ok((0, "401: Footlong not in this tree".to_string()));
    }

    let mut edits: Vec<(String, &'static str, String)> = vec![
        (
            "Footlong/Footlong/FirearmBase.cs".to_string(),
            "A1:1024:2:0:42:0f4626a7f0649695:fdae82966c068f43c470b7c1:2f3be04582f38b2629e42209",
            format!(
                "\t\t\t\t\ti3.PlaySound(e, soundParamsGunshot);\n\
\t\t\t\t\tglobal::Footlong.PortCompat.PortGameEvents.RaiseShot(this.transform.position, this); {TAG}: gunshot (spectator shake)\n"
            ),
        ),
        (
            "Footlong/Footlong/SosigGun.cs".to_string(),
            "A1:223:2:0:41:fd2479c6e5703e3a:eae2722e9627cdea3f855125:876101fdc50f20dcdafa55ce",
            format!(
                "\t\t\t\t\ti.PlaySound(e, soundParamsGunshot);\n\
\t\t\t\t\tglobal::Footlong.PortCompat.PortGameEvents.RaiseShot(Muzzle != null ? Muzzle.position : this.transform.position, this); {TAG}: sosig gunshot (spectator shake)\n"
            ),
        ),
    ];
    for name in [
        "ChaffExplosion",
        "CleanseExplosion",
        "CryoExplosion",
        "ForceExplosion",
        "FragExplosion",
        "GravSinkExplosion",
        "StunExplosion",
        "VoltExplosion",
    ] {
        edits.push((
            format!("Footlong/Footlong/{name}.cs"),
            "\t\tpublic void Explode()\n\t\t{\n",
            format!(
                "\t\tpublic void Explode()\n\t\t{{\n\
\t\t\tglobal::Footlong.PortCompat.PortGameEvents.RaiseExplosion(this.transform.position, this); {TAG}: explosion (spectator shake)\n"
            ),
        ));
    }

    // Check every anchor before changing anything.
    let mut resolved: Vec<(String, String, String)> = Vec::with_capacity(edits.len());
    for (p, old, new) in edits {
        let s = tree
            .get(&p)
            .with_context(|| format!("401: missing {p}"))?;
        if s.contains(TAG) {
            continue;
        }
        if p == "Footlong/Footlong/FirearmBase.cs"
            && crate::lib_helpers::resolve_spec(s, old)?.is_none()
        {
            let re = regex::Regex::new(r"(?m)^(\t+)(i\d+)\.PlaySound\(e, soundParamsGunshot\);\n")?;
            let ms: Vec<_> = re.captures_iter(s).collect();
            if ms.len() != 1 {
                bail!("401: {p}: PlaySound(e, soundParamsGunshot) found {} times (expected 1)", ms.len());
            }
            let needle = ms[0].get(0).unwrap().as_str().to_string();
            let ind = &ms[0][1];
            let repl = format!(
                "{needle}{ind}global::Footlong.PortCompat.PortGameEvents.RaiseShot(this.transform.position, this); {TAG}: gunshot (spectator shake)\n"
            );
            resolved.push((p, needle, repl));
            continue;
        }
        let needle = resolve_or_literal(s, old)?;
        let n = s.matches(&needle).count();
        if n != 1 {
            bail!("401: {p}: anchor found {n} times (expected 1)");
        }
        resolved.push((p, needle, new));
    }

    let mut changed = 0usize;
    for (p, needle, new) in resolved {
        let s = tree.get(&p).unwrap().to_string();
        if s.contains(TAG) {
            continue;
        }
        tree.set(p, s.replace(&needle, &new));
        changed += 1;
    }

    if tree.get(NEW) != Some(SHIM) {
        tree.set(NEW.to_string(), SHIM.to_string());
    }

    if changed == 0 {
        Ok((0, "401: raise sites already applied".to_string()))
    } else {
        Ok((0, format!("401: {changed} raise site(s) added")))
    }
}
