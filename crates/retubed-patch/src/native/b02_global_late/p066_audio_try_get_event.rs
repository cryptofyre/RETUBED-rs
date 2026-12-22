use super::fancy_subn;
use crate::lib_helpers::resolve_spec;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::Result;
use fancy_regex::Regex as FancyRegex;
use std::collections::BTreeSet;
use std::sync::LazyLock;

const ANCHOR_SPEC: &str =
    "A1:16:1:33:38:01698b1a8826a3c4:01698b1a8826a3c42ed6f58e:4d0cf48032f128b7a95c000b";

const SHIM: &str = "// Port-added (port/REPAIRS.md #066) - NOT recovered code: the game's modified FMOD integration had\n\
// RuntimeManager.TryGetEventDescription; stock FMOD for Unity 2.03.12 does not.\n\
namespace Footlong.PortCompat\n\
{\n\
\tinternal static class FmodCompat\n\
\t{\n\
\t\tpublic static bool TryGetEventDescription(FMODUnity.EventReference eventReference, out FMOD.Studio.EventDescription eventDescription)\n\
\t\t{\n\
\t\t\ttry\n\
\t\t\t{\n\
\t\t\t\teventDescription = FMODUnity.RuntimeManager.GetEventDescription(eventReference);\n\
\t\t\t\treturn eventDescription.isValid();\n\
\t\t\t}\n\
\t\t\tcatch (FMODUnity.EventNotFoundException)\n\
\t\t\t{\n\
\t\t\t\teventDescription = default;\n\
\t\t\t\treturn false;\n\
\t\t\t}\n\
\t\t}\n\
\t}\n\
}\n";

static CALL_RE: LazyLock<FancyRegex> = LazyLock::new(|| {
    crate::lib_helpers::compile_fancy(r"(?<![\w.])(?:FMODUnity\.)?RuntimeManager\.TryGetEventDescription\(").unwrap()
});

pub fn run(tree: &mut SourceTree, _ctx: &NativeCtx<'_>) -> Result<(i32, String)> {
    let paths = tree.cs_paths();
    let mut n = 0usize;
    let mut asms = BTreeSet::new();

    for rel in paths {
        let s = tree.get(&rel).unwrap().to_string();
        let Some(anc) = resolve_spec(&s, ANCHOR_SPEC)? else {
            continue;
        };
        if !s.contains(&anc) {
            continue;
        }
        let (t, k) = fancy_subn(&CALL_RE, &s, |_| {
            "global::Footlong.PortCompat.FmodCompat.TryGetEventDescription(".to_string()
        });
        if k > 0 {
            tree.set(rel.clone(), t);
            n += k;
            if let Some(asm) = rel.split('/').next() {
                asms.insert(asm.to_string());
            }
        }
    }

    for asm in &asms {
        tree.set(
            format!("{asm}/Footlong/PortCompat/Port.FmodCompat.cs"),
            SHIM.to_string(),
        );
    }

    let asms_str = if asms.is_empty() {
        "none".to_string()
    } else {
        asms.into_iter().collect::<Vec<_>>().join(", ")
    };

    Ok((
        0,
        format!("066: TryGetEventDescription -> shim: {n} sites ({asms_str})\n"),
    ))
}
