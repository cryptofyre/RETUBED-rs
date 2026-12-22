use crate::lib_helpers::block_end;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Result};

const N: i32 = 252;
const TAG: &str = "// REPAIRED (port/REPAIRS.md #252)";

const SITES: [(&str, &str, &str, &str); 6] = [
    (
        "Footlong/Footlong/StructuredLearning/CategoryPanel/CertificationCategoryPanelCategory.cs",
        "CG_HideChildren_d__22",
        "0x41005B0",
        "lambda 0x410F810 = Dispose",
    ),
    (
        "Footlong/Footlong/VendOS/Easing/TweenRunner.cs",
        "CG_TweenRoutine_d__1",
        "0x410014C",
        "lambda 0x410F374 = Dispose",
    ),
    (
        "Footlong/Footlong/VendOS/ItemSpawner/VaultListItemSpawnerPage.cs",
        "CG_BuildList_d__26",
        "0x410010C",
        "lambda 0x410F334 = Dispose",
    ),
    (
        "Footlong/Footlong/VendOS/ItemSpawner/VaultLoadoutSavePanel.cs",
        "CG_ScanLoadout_d__8",
        "0x410012C",
        "lambda 0x410F354 = Dispose",
    ),
    (
        "Footlong/Reflector/ReflectorProbe.cs",
        "CG_RefreshFace_d__50",
        "0x4103348",
        "lambda 0x411187C = Dispose",
    ),
    (
        "Footlong/Reflector/ReflectorProbe.cs",
        "CG_RefreshOvertime_d__51",
        "0x4103368",
        "lambda 0x411189C = Dispose",
    ),
];

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    if !tree.exists(SITES[0].0) {
        return Ok((0, format!("{N}: Footlong not in this tree")));
    }
    let mut done = 0;
    for (rel, cls, native, why) in SITES {
        let s = tree
            .get(rel)
            .ok_or_else(|| anyhow::anyhow!("{N}: missing file {rel}"))?
            .to_string();
        let decl = format!("private sealed class {cls} ");
        let d = s
            .find(&decl)
            .ok_or_else(|| anyhow::anyhow!("{N}: {cls} not found in {rel}"))?;
        let brace = d + s[d..]
            .find('{')
            .ok_or_else(|| anyhow::anyhow!("{N}: {cls} missing opening brace"))?;
        let end = block_end(&s, brace)?;
        let body = &s[d..end];
        if body.contains(TAG) {
            continue;
        }
        let effect = format!(
            "__Rewind.Effect(\"__native_{native}(__frame(), 0d, 0L, 0d, 0L, 0d, 0L, 0d)\");"
        );
        if body.matches(&effect).count() != 1 {
            bail!("{N}: {cls}: the fault placeholder is not there exactly once");
        }
        if !body.contains("void IDisposable.Dispose()") {
            bail!("{N}: {cls}: no IDisposable.Dispose()");
        }
        let repl = format!("((System.IDisposable)this).Dispose(); {TAG}: fault handler ({why})");
        let new_body = body.replace(&effect, &repl);
        let out = format!("{}{}{}", &s[..d], new_body, &s[end..]);
        tree.set(rel, out);
        done += 1;
    }
    Ok((0,
        format!("{N}: iterator fault handlers (UI / Reflector coroutines): {done} applied"),
    ))
}
