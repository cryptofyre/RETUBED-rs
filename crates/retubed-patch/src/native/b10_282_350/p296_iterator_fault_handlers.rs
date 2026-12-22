use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Result};

const TAG: &str = "// REPAIRED (port/REPAIRS.md #296)";
const S3: &str = "if (CG__1__state == -3 || CG__1__state == 1 || CG__1__state == 2) { CG__m__Finally1(); }";
const S1: &str = "if (CG__1__state == 1 || CG__1__state == -3) { CG__m__Finally1(); }";

const SITES: &[(&str, &[(&str, &str, &str)])] = &[
    (
        "Footlong/Footlong/VendOS/WienRpedia/WienRpediaPageView.cs",
        &[("40FF9AC", "410EBAC", S3)],
    ),
    (
        "Footlong/Footlong/WristMenuNotificationPanel.cs",
        &[("40F7FC0", "4107094", S1)],
    ),
];

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let mut msgs = Vec::new();

    for &(p, sites) in SITES {
        let Some(orig) = tree.get(p) else {
            msgs.push(format!("296: {p} not in this tree"));
            continue;
        };
        if orig.contains(TAG) {
            msgs.push(format!("296: {p} already applied"));
            continue;
        }
        let mut lines: Vec<String> = orig.split('\n').map(str::to_string).collect();
        for &(old, new, code) in sites {
            let needle = format!("__Rewind.Effect(\"__native_0x{old}(__frame(),");
            let hits: Vec<usize> = lines
                .iter()
                .enumerate()
                .filter_map(|(n, l)| l.trim_start_matches('\t').starts_with(&needle).then_some(n))
                .collect();
            if hits.len() != 1 {
                bail!("296: {p} 0x{old} x{}", hits.len());
            }
            let idx = hits[0];
            let trimmed = lines[idx].trim_start_matches('\t');
            let ind = &lines[idx][..lines[idx].len() - trimmed.len()];
            lines[idx] = format!("{ind}{code} {TAG}: fault handler 0x{new} (Rewind 0x{old})");
        }
        tree.set(p, lines.join("\n"));
        msgs.push(format!("296: {p} {} fault handler(s)", sites.len()));
    }

    Ok((0, msgs.join("; ")))
}
