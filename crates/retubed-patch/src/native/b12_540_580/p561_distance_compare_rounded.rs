use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Result};
use regex::Regex;

const N: &str = "561";
const TAG: &str = "// REPAIRED (port/REPAIRS.md #561)";
const FILES: &[&str] = &[
    "Footlong.Ballistics/Footlong/Ballistics/RaycastHitComparer.cs",
    "Footlong/Footlong/SecuritySystem.cs",
    "Footlong/Footlong/PCG/LootPoint.cs",
];

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let re_ret = Regex::new(
        r"(?m)^(?P<indent>[ \t]*)return (?P<local>[A-Za-z_]\w*)\.CompareTo\((?P<expr>[^;\n]*[*+][^;\n]*)\);[ \t]*$",
    )?;
    let mut done: Vec<&str> = Vec::new();

    for &rel in FILES {
        let Some(orig) = tree.get(rel) else {
            continue;
        };
        if orig.contains(TAG) {
            continue;
        }
        let s = orig.to_string();
        let ms: Vec<_> = re_ret.captures_iter(&s).collect();
        if ms.len() != 1 {
            bail!("{N}: {rel}: expected one distance comparison, found {}", ms.len());
        }
        let c = &ms[0];
        let m0 = c.get(0).unwrap();
        let indent = c.name("indent").unwrap().as_str();
        let local = c.name("local").unwrap().as_str();
        let expr = c.name("expr").unwrap().as_str();

        let re_decl = Regex::new(&format!(
            r"(?m)^([ \t]*)float {} = ([^;\n]+);[ \t]*$",
            regex::escape(local)
        ))?;
        let decls: Vec<_> = re_decl.captures_iter(&s[..m0.start()]).collect();
        let Some(d) = decls.last() else {
            bail!("{N}: {rel}: no declaration of {local} before the comparison");
        };
        let d0 = d.get(0).unwrap();
        let d_indent = d.get(1).unwrap().as_str();
        let d_expr = d.get(2).unwrap().as_str();

        let other = format!("port{N}Other");
        if s.contains(&other) {
            bail!("{N}: {rel}: the name {other} is taken");
        }

        let new_return = format!(
            "{indent}float {other} = (float)({expr}); {TAG}: both distances rounded to float, then compared\n{indent}return {local} < {other} ? -1 : ({local} > {other} ? 1 : 0);"
        );
        let new_decl = format!("{d_indent}float {local} = (float)({d_expr}); {TAG}");
        let new_s = format!(
            "{}{}{}{}{}",
            &s[..d0.start()],
            new_decl,
            &s[d0.end()..m0.start()],
            new_return,
            &s[m0.end()..]
        );
        tree.set(rel.to_string(), new_s);
        let base = rel.rsplit('/').next().unwrap_or(rel);
        done.push(base);
    }

    if done.is_empty() {
        Ok((0, format!("{N}: already applied or skipped")))
    } else {
        Ok((
            0,
            format!(
                "{N}: distance comparers compare rounded floats: {}",
                done.join(", ")
            ),
        ))
    }
}
