use crate::lib_helpers::{replace_exact, resolve_or_literal};
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Result};

const TAG: &str = "// REPAIRED (port/REPAIRS.md #295)";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let mut msgs = Vec::new();

    let p1 = "Footlong/Footlong/VendOS/VendOS.cs";
    if let Some(orig) = tree.get(p1) {
        if orig.contains(TAG) {
            msgs.push("295: VendOS already applied".into());
        } else {
            let s = replace_exact(
                orig,
                "A1:704:2:0:152:b7e0249b3e67bcb4:b310ab1cab10dc0f39c85a5c:c886580393d61548d00a0c53",
                &format!(
                    "\t\t\tInternalCurrency = internalCurrency; {TAG}: set_InternalCurrency writes the static _sharedInternalCurrency; x0 is never read\n"
                ),
                2,
                "295: currency setters",
            )?;
            tree.set(p1, s);
            msgs.push("295: VendOS.AddCurrency / SubtractCurrency".into());
        }
    } else {
        msgs.push(format!("295: {p1} not in this tree"));
    }

    let p2 = "Footlong/Footlong/VendOS/ItemSpawner/ItemSpawnerFillableInfo.cs";
    if let Some(orig) = tree.get(p2) {
        if orig.contains(TAG) {
            msgs.push("295: ItemSpawnerFillableInfo already applied".into());
        } else {
            let mut s = orig.to_string();

            // Branch 1
            let a1 = resolve_or_literal(
                &s,
                "A1:227:3:0:88:378b8ffcde99c5f3:a89e144ee2980527f856f71a:2cc5a09dcb715e8ef6c13d81",
            )?;
            let b1 = resolve_or_literal(
                &s,
                "A1:257:2:0:37:e17c9439cdbe54f1:0ad14bb272a764c3f356ffcd:97fde525e870dc2cf8ef750d",
            )?;
            let ca1 = s.matches(&a1).count();
            let cb1 = s.matches(&b1).count();
            if ca1 != 1 || cb1 != 1 {
                bail!("295: fill branch 1 x{ca1} x{cb1}");
            }
            let i1 = s.find(&a1).unwrap();
            let j1 = s.find(&b1).unwrap();
            if i1 >= j1 {
                bail!("295: fill branch 1 order");
            }
            let repl1 = format!(
                "\t\t\t\t\tcurrentLoad = _currentLoad;\n\
\t\t\t\t\t_currentLoad = loadable8.LoadableRoundHolders[num8].RoundHolder.RoundCount() + currentLoad; {TAG}: ILoadable slot 2, element +0x20, RoundCount (0x4F43C00 -> 0x4F43D5C)\n\
\t\t\t\t\tcontinue;\n\
\t\t\t\t}}\n"
            );
            s = format!("{}{}{}", &s[..i1], repl1, &s[j1..]);

            // Branch 2
            let a2 = resolve_or_literal(
                &s,
                "A1:294:3:0:91:f70475282848885b:84aff055a46b49e6a4776c46:7cda49e2dff7a3d4f1be2d7f",
            )?;
            let b2 = "\t\t\t_checkedRoundHolders.Clear();\n";
            let ca2 = s.matches(&a2).count();
            let cb2 = s.matches(b2).count();
            if ca2 != 1 || cb2 != 1 {
                bail!("295: fill branch 2 x{ca2} x{cb2}");
            }
            let i2 = s.find(&a2).unwrap();
            let j2 = s.find(b2).unwrap();
            if i2 >= j2 {
                bail!("295: fill branch 2 order");
            }
            let repl2 = format!(
                "\t\t\t\tint currentLoad2 = _currentLoad;\n\
\t\t\t\t_currentLoad = loadable12.LoadableRoundHolders[num8].RoundHolder.RoundCount() + currentLoad2; {TAG}: 0x4F43D18..0x4F43DA0\n\
\t\t\t\tcontinue;\n\
\t\t\t\tIL_0341:\n\
\t\t\t\tdouble num37 = num23;\n\
\t\t\t\tdouble num38 = (((b & 1L) != 0L) ? num25 : num37);\n\
\t\t\t\tnum27 = num38;\n\
\t\t\t\tgoto IL_03a3;\n\
\t\t\t}}\n"
            );
            s = format!("{}{}{}", &s[..i2], repl2, &s[j2..]);

            // Note line removal
            let mut lines: Vec<&str> = s.split('\n').collect();
            let mut hits = Vec::new();
            for (n, l) in lines.iter().enumerate() {
                let prefix = resolve_or_literal(
                    l,
                    "A1:173:1:0:146:6c82ea59168e205f:6c82ea59168e205fd4805ea0:c7b812cc04b4ff125e054756",
                )?;
                if l.starts_with(&prefix) {
                    hits.push(n);
                }
            }
            if hits.len() != 1 {
                bail!("295: fill note x{}", hits.len());
            }
            lines.remove(hits[0]);
            s = lines.join("\n");

            tree.set(p2, s);
            msgs.push("295: ItemSpawnerFillableInfo.Update current load".into());
        }
    } else {
        msgs.push(format!("295: {p2} not in this tree"));
    }

    Ok((0, msgs.join("; ")))
}
