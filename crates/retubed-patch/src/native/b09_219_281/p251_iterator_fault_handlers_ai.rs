use crate::lib_helpers::block_end;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Result};
use regex::Regex;

const N: i32 = 251;
const TAG: &str = "// REPAIRED (port/REPAIRS.md #251)";

const SITES: [(&str, &str, &str, &str); 5] = [
    (
        "Footlong/Footlong/AI/SosigBody.cs",
        "CG_GetAllStored_d__199",
        "0x4103DE0",
        "lambda 0x4112FC0 = Dispose: state 1 / -3 -> <>m__Finally1",
    ),
    (
        "Footlong/Footlong/AI/SosigBrain.cs",
        "CG_GetAvailableHoldables_d__99",
        "0x4103E00",
        "lambda 0x4112FE0 = Dispose: state 3 / -3 -> <>m__Finally1",
    ),
    (
        "Footlong/Footlong/Player.cs",
        r"CG_CG_GetAllStorables_g__RecursiveScan_\d+_0_d",
        "0x40F6E04",
        "lambda 0x4105A7C -> Dispose 0x4D150BC",
    ),
    (
        "Footlong/Footlong/Player.cs",
        r"CG_GetAllStorables_d__\d+",
        "0x40F6E10",
        "lambda 0x4105A88 -> Dispose 0x4D163B8",
    ),
    (
        "Footlong/Footlong/Player.cs",
        r"CG_GetAllStoredItems_d__\d+",
        "0x40F6E1C",
        "lambda 0x4105A94 = Dispose 0x4D1720C",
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
        let decl_re = Regex::new(&format!(r"private sealed class ({cls}) "))?;
        let dm = decl_re
            .captures(&s)
            .ok_or_else(|| anyhow::anyhow!("{N}: {cls} not found in {rel}"))?;
        let d = dm.get(0).unwrap().start();
        let matched_cls = dm[1].to_string();
        let brace = d + s[d..]
            .find('{')
            .ok_or_else(|| anyhow::anyhow!("{N}: {matched_cls} missing opening brace"))?;
        let end = block_end(&s, brace)?;
        let body = &s[d..end];
        if body.contains(TAG) {
            continue;
        }
        let re = Regex::new(&format!(
            r#"(?m)^[ \t]*__Rewind\.Effect\("__native_{native}\(__frame\(\).*\);[ \t]*$"#
        ))?;
        let lines: Vec<&str> = re.find_iter(body).map(|m| m.as_str()).collect();
        if lines.len() != 1 {
            bail!("{N}: {matched_cls}: the fault placeholder {native} is not there exactly once");
        }
        if !body.contains("void IDisposable.Dispose()") {
            bail!("{N}: {matched_cls}: no IDisposable.Dispose()");
        }
        let line = lines[0];
        let indent_len = line.len() - line.trim_start_matches([' ', '\t']).len();
        let indent = &line[..indent_len];
        let repl = format!("{indent}((System.IDisposable)this).Dispose(); {TAG}: fault handler ({why})");
        let new_body = body.replace(line, &repl);
        let out = format!("{}{}{}", &s[..d], new_body, &s[end..]);
        tree.set(rel, out);
        done += 1;
    }
    Ok((0,
        format!("{N}: iterator fault handlers (SosigBody, SosigBrain, Player): {done} applied"),
    ))
}
