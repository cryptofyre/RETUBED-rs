use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Context, Result};
use fancy_regex::Regex as FancyRegex;
use std::sync::LazyLock;

const TAG: &str = "// REPAIRED (port/REPAIRS.md #370)";
const FILES: &[(&str, usize)] = &[
    ("Footlong/Footlong/AI/SosigBehavior.cs", 1),
    ("Footlong/Footlong/AI/SosigBehaviorCombat.cs", 2),
    ("Footlong/Footlong/AI/SosigBehaviorExplode.cs", 1),
    ("Footlong/Footlong/AI/SosigBehaviorFlee.cs", 1),
];

static RX: LazyLock<FancyRegex> = LazyLock::new(|| {
    crate::lib_helpers::compile_fancy(
        r"(\t+)bool canSee = (?:default\(Threat\)|\w+)\.canSee;\n((?:\1float \w+ = Vector3\.up\.[xyz];\n){0,3})(\1(?:Threat )?(\w+) = \w+\.MainThreat;\n)(\1\4\.lastSeenPosition\.y = \w+;\n)",
    )
    .unwrap()
});

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    if !tree.exists("Footlong/Footlong/AI/SosigBehavior.cs") {
        return Ok((0, "370: Footlong not in this tree".to_string()));
    }
    let mut total = 0usize;
    for &(rel, want) in FILES {
        let s = tree
            .get(rel)
            .with_context(|| format!("370: missing {rel}"))?
            .to_string();
        if s.contains(TAG) {
            continue;
        }
        let mut out = String::with_capacity(s.len() + want * 96);
        let mut pos = 0usize;
        let mut found = 0usize;
        while let Some(caps) = RX.captures_from_pos(&s, pos)? {
            let m = caps.get(0).unwrap();
            let ind = caps.get(1).unwrap().as_str();
            let mid = caps.get(2).unwrap().as_str();
            let asg = caps.get(3).unwrap().as_str();
            let t = caps.get(4).unwrap().as_str();
            let back = caps.get(5).unwrap().as_str();
            out.push_str(&s[pos..m.start()]);
            out.push_str(mid);
            out.push_str(asg);
            out.push_str(back);
            out.push_str(&format!(
                "{ind}bool canSee = {t}.canSee; {TAG}: the copied threat's +0x18\n"
            ));
            pos = m.end();
            found += 1;
        }
        if found != want {
            bail!("370: {rel}: {found} sites, expected {want}");
        }
        out.push_str(&s[pos..]);
        tree.set(rel.to_string(), out);
        total += want;
    }
    Ok((
        0,
        format!("370: threat position uses the copied threat's canSee ({total} sites)"),
    ))
}
