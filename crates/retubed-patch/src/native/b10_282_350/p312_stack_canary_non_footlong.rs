use crate::lib_helpers::resolve_or_literal;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Result};
use fancy_regex::Regex as FancyRegex;
use std::path::Path;

const TAG: &str = "REPAIRED (port/REPAIRS.md #312)";
const LOAD: &str = "__Rewind.Opaque<long>(\"__load8((__undefined() + 40L))\")";
const FILES: &[&str] = &[
    "Footlong.Ballistics/Footlong/Ballistics/ApplySpawnPositionSystem.cs",
    "Footlong.Ballistics/Footlong/Ballistics/InfoTrailRenderSystem.cs",
    "Footlong.Ballistics/Footlong/Ballistics/ProjectilePhysicsMoveSystem.cs",
    "Footlong.Ballistics/Footlong/Ballistics/VfxTrailInitializationSystem.cs",
    "Footlong.Ballistics/Footlong/Ballistics/VfxTrailRenderSystem.cs",
    "Footlong.Damage/Footlong/Damage/IInheritDamageSource.cs",
];

fn count_fancy(s: &str, re: &FancyRegex) -> usize {
    let mut count = 0usize;
    let mut pos = 0usize;
    while let Ok(Some(m)) = re.find_from_pos(s, pos) {
        count += 1;
        pos = m.end().max(pos + 1);
    }
    count
}

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let tail_re = crate::lib_helpers::compile_fancy(
        r#"(?m)^(\t+)__Rewind\.Effect\("__StackCheckFail\(\)"\);\n\1__Rewind\.Effect\("__noreturn\(\)"\);\n"#,
    )?;
    let load_repl = format!("6004495994766836050L /* {TAG}: stack-protector canary, intact */");
    let mut msgs = Vec::new();

    for &p in FILES {
        let base = Path::new(p)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or(p);
        let Some(orig) = tree.get(p) else {
            msgs.push(format!("312: {p} not in this tree"));
            continue;
        };
        if orig.contains(TAG) {
            msgs.push(format!("312: {base} already applied"));
            continue;
        }
        let n_load = orig.matches(LOAD).count();
        let n_tail = count_fancy(orig, &tail_re);
        if n_load == 0 && n_tail == 0 {
            bail!("312: {p}: no canary load or stack-check tail");
        }
        let s = orig.replace(LOAD, &load_repl);
        let s = tail_re
            .replace_all(&s, |caps: &fancy_regex::Captures| {
                format!(
                    "{}throw new InvalidOperationException(\"__stack_chk_fail\"); // {TAG}: unreachable (the canary is intact)\n",
                    &caps[1]
                )
            })
            .into_owned();
        let using_sys = resolve_or_literal(
            &s,
            "A1:1:1:0:13:f622329f717c750f:f622329f717c750ffc8fe0c4:f622329f717c750ffc8fe0c4",
        )?;
        if !s.contains(&using_sys) {
            bail!("312: {p}: no `using System;` for InvalidOperationException");
        }
        tree.set(p, s);
        msgs.push(format!(
            "312: {base} - {n_load} canary loads, {n_tail} stack-check tails"
        ));
    }

    Ok((0, msgs.join("; ")))
}
