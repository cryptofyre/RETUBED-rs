use super::{fancy_subn, regex_subn};
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{Context, Result};
use fancy_regex::Regex as FancyRegex;
use regex::Regex;
use std::sync::LazyLock;

static RAW_STR: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"ref ([\w@.]+)\.GetRawStringData\(\)").unwrap());
static SPAN_PAIR: LazyLock<FancyRegex> = LazyLock::new(|| {
    crate::lib_helpers::compile_fancy(
        r"(?m)^(?<i>[ \t]*)(?<v>[\w@]+)\._pointer\._value = \(nint\)System\.Runtime\.CompilerServices\.Unsafe\.AsPointer\(ref (?<r>[\w@]+)\);\n[ \t]*\k<v>\._length = (?<n>[^;\n]+);\n",
    )
    .unwrap()
});
static AWAITER_PAIR: LazyLock<FancyRegex> = LazyLock::new(|| {
    crate::lib_helpers::compile_fancy(
        r"(?m)^(?<i>[ \t]*)(?<a>[\w@]+)\._awaitable = (?<b>[\w@]+)\._awaitable;\n[ \t]*\k<a>\._op = (?:\([^()\n]+\))?(?:\(object\))?\k<b>\._op;\n",
    )
    .unwrap()
});

pub fn run(tree: &mut SourceTree, _ctx: &NativeCtx<'_>) -> Result<(i32, String)> {
    let results = tree.par_transform_cs(|_rel, s| {
        let mut out = s.to_string();
        let mut n_span = 0usize;
        let mut n_awaiter = 0usize;

        if out.contains("GetRawStringData()") {
            let (t, k) = regex_subn(&RAW_STR, &out, |c| {
                format!(
                    "ref System.Runtime.InteropServices.MemoryMarshal.GetReference({}.AsSpan())",
                    &c[1]
                )
            });
            out = t;
            n_span += k;
        }
        if out.contains("._pointer._value = ") {
            let snapshot = out.clone();
            let (t, _) = fancy_subn(&SPAN_PAIR, &out, |m| {
                let v = m.name("v").unwrap().as_str();
                let ind = m.name("i").unwrap().as_str();
                let r = m.name("r").unwrap().as_str();
                let n = m.name("n").unwrap().as_str();
                let decl_re =
                    Regex::new(&format!(r"\b(ReadOnlySpan|Span)<[^>\n]+> {}\b", regex::escape(v)))
                        .unwrap();
                let fn_name = if decl_re
                    .captures(&snapshot)
                    .map(|c| c[1].to_string())
                    .as_deref()
                    == Some("Span")
                {
                    "CreateSpan"
                } else {
                    "CreateReadOnlySpan"
                };
                n_span += 1;
                format!(
                    "{ind}{v} = System.Runtime.InteropServices.MemoryMarshal.{fn_name}(ref {r}, {n}); // REPAIRED (port/REPAIRS.md #060)\n"
                )
            });
            out = t;
        }
        let (t, k) = fancy_subn(&AWAITER_PAIR, &out, |m| {
            format!(
                "{}{} = {};\n",
                m.name("i").unwrap().as_str(),
                m.name("a").unwrap().as_str(),
                m.name("b").unwrap().as_str()
            )
        });
        out = t;
        n_awaiter += k;

        if out == s {
            (None, (n_span, n_awaiter))
        } else {
            (Some(out), (n_span, n_awaiter))
        }
    });

    let mut span = 0usize;
    let mut awaiter = 0usize;
    for (_, (sp, aw)) in results {
        span += sp;
        awaiter += aw;
    }

    let edits: [(&str, &str, &str); 4] = [
        (
            "Footlong/Footlong/WearableMenuSlot.cs",
            r"(?<![\w.])(?<!bool )(?:Footlong\.)?IWearableMenuSlot\.Occupied\b(?! =>)",
            "((Footlong.IWearableMenuSlot)this).Occupied",
        ),
        (
            "Footlong/Footlong/MagazinePalming.cs",
            r"\(\(QuaternionTweenableVariable\)null\)\.Lerp\(",
            "Quaternion.Slerp(",
        ),
        (
            "Footlong/Footlong/SharedUI/CarouselScrollRect.cs",
            r"\.m_Velocity\b",
            ".velocity",
        ),
        (
            "Footlong/Footlong/FirearmModules/RollingBlock.cs",
            r"__Rewind\.Reference<FirearmModule>\([^()]*(?:\([^()]*\))?[^()]*\)\.PlaySound\(",
            "PlaySound(",
        ),
    ];

    let mut files = 0usize;
    for (rel, rx, rep) in edits {
        let s = tree
            .get(rel)
            .with_context(|| format!("060: missing file {rel}"))?
            .to_string();
        let re = crate::lib_helpers::compile_fancy(rx)?;
        let (t, k) = fancy_subn(&re, &s, |_| rep.to_string());
        if k > 0 {
            tree.set(rel.to_string(), t);
            files += k;
        }
    }

    Ok((
        0,
        format!("060: {{'span': {span}, 'awaiter': {awaiter}, 'files': {files}}}\n"),
    ))
}
