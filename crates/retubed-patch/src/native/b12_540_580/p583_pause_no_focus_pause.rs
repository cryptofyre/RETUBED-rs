use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Result};
use regex::Regex;

const N: &str = "583";
const P: &str = "Footlong/Footlong/Pause.cs";
const TAG: &str = "// PORT (port/REPAIRS.md #583)";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let Some(orig) = tree.get(P) else {
        return Ok((0, format!("{N}: Pause not in this tree - skipped")));
    };
    if orig.contains(TAG) {
        return Ok((0, format!("{N}: already applied")));
    }

    let mut s = orig.to_string();
    let nl = if s.contains("\r\n") { "\r\n" } else { "\n" };

    let re_focus =
        Regex::new(r"(?m)^([ \t]*)private void OnApplicationFocus\(bool (\w+)\)\s*\r?\n([ \t]*)\{")?;
    let focus_matches: Vec<_> = re_focus.captures_iter(&s).collect();
    if focus_matches.len() != 1 {
        bail!(
            "{N}: expected one OnApplicationFocus declaration, found {}",
            focus_matches.len()
        );
    }

    let re_pause =
        Regex::new(r"(?m)^([ \t]*)private void OnApplicationPause\(bool (\w+)\)\s*\r?\n([ \t]*)\{")?;
    let pause_matches: Vec<_> = re_pause.captures_iter(&s).collect();
    if pause_matches.len() != 1 {
        bail!(
            "{N}: expected one OnApplicationPause declaration, found {}",
            pause_matches.len()
        );
    }

    let fm_full = focus_matches[0].get(0).unwrap();
    let fm_ind = focus_matches[0].get(1).unwrap().as_str();
    let pm_full = pause_matches[0].get(0).unwrap();
    let pm_ind = pause_matches[0].get(1).unwrap().as_str();
    let pm_arg = pause_matches[0].get(2).unwrap().as_str();

    let mut edits = vec![
        (
            pm_full.end(),
            format!(
                "{nl}{pm_ind}\tif (PortIgnoreFocusPause) {{ if ({pm_arg}) LogWatcher.ForceFlushLog(); return; }} {TAG}"
            ),
        ),
        (
            fm_full.end(),
            format!("{nl}{fm_ind}\tif (PortIgnoreFocusPause) return; {TAG}"),
        ),
        (
            fm_full.start(),
            format!(
                "{fm_ind}{TAG}: keep running when the desktop window loses focus (pass -pcvr-focus-pause to opt back in){nl}{fm_ind}public static bool PortIgnoreFocusPause = true;{nl}{nl}"
            ),
        ),
    ];
    edits.sort_by(|a, b| b.0.cmp(&a.0));
    for (pos, text) in edits {
        s.insert_str(pos, &text);
    }

    tree.set(P.to_string(), s);
    Ok((
        0,
        format!(
            "{N}: Pause - ignore desktop OnApplicationFocus/OnApplicationPause by default (PortIgnoreFocusPause = true)"
        ),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    fn make_ctx<'a>(patches_dir: &'a Path) -> NativeCtx<'a> {
        NativeCtx {
            patches_dir,
            game_version: "v200599",
            keep_going: false,
            report_dir: None,
            derived_dir: None,
            libil2cpp_path: None,
            rewrite_pcvr: false,
            gate: None,
        }
    }

    #[test]
    fn patches_pause_and_is_idempotent() {
        let dir = tempfile::tempdir().unwrap();
        let mut tree = SourceTree::load_from_disk(dir.path()).unwrap();
        let sample = concat!(
            "namespace Footlong\n{\n",
            "\tpublic class Pause\n\t{\n",
            "\t\tprivate void OnApplicationFocus(bool hasFocus)\n\t\t{\n",
            "\t\t\tif (!hasFocus) PauseGame();\n\t\t}\n\n",
            "\t\tprivate void OnApplicationPause(bool pauseStatus)\n\t\t{\n",
            "\t\t\tif (pauseStatus) { PauseGame(); LogWatcher.ForceFlushLog(); }\n\t\t}\n",
            "\t}\n}\n",
        );
        tree.set(P, sample.to_string());

        let mut ctx = make_ctx(dir.path());
        let (rc, msg) = run(&mut tree, &mut ctx).unwrap();
        assert_eq!(rc, 0);
        assert!(msg.contains("PortIgnoreFocusPause = true"));

        let out = tree.get(P).unwrap().to_string();
        assert!(out.contains("public static bool PortIgnoreFocusPause = true;"));
        assert!(out.contains("if (PortIgnoreFocusPause) return; // PORT (port/REPAIRS.md #583)"));
        assert!(out.contains("if (PortIgnoreFocusPause) { if (pauseStatus) LogWatcher.ForceFlushLog(); return; } // PORT (port/REPAIRS.md #583)"));
        assert!(out.contains("if (!hasFocus) PauseGame();"));

        let (rc2, msg2) = run(&mut tree, &mut ctx).unwrap();
        assert_eq!(rc2, 0);
        assert_eq!(msg2, "583: already applied");
        assert_eq!(tree.get(P).unwrap(), out);
    }
}
