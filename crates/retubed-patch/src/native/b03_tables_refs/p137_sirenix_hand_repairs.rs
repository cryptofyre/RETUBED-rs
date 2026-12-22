use crate::lib_helpers::{build_table_path, read_text_lf};
use crate::native::NativeCtx;
use crate::sirenix_tables;
use crate::vfs::SourceTree;
use anyhow::{bail, Context, Result};
use regex::Regex;
use std::sync::LazyLock;

const TAG: &str = "// REPAIRED (port/REPAIRS.md #137)";
const D: &str = "Sirenix.Serialization/Sirenix/Serialization";

static PRIV_PREFIX_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(private (?:static )?)").unwrap());

fn sub(s: String, old: &str, new: &str, what: &str, count: usize) -> Result<String> {
    let found = s.matches(old).count();
    if found != count {
        bail!("137: {what} x{found}");
    }
    Ok(s.replace(old, new))
}

pub fn run(tree: &mut SourceTree, ctx: &NativeCtx<'_>) -> Result<(i32, String)> {
    if !tree.has_assembly("Sirenix.Serialization") {
        return Ok((0, "137: no Sirenix in the tree".to_string()));
    }

    let volatile_files: &[(&str, &[&str])] = &[
        (
            "Utilities/Cache_1.cs",
            &["private static int THREAD_LOCK_TOKEN;"],
        ),
        ("Buffer_1.cs", &["private bool isFree;"]),
        (
            "SerializationConfig.cs",
            &[
                "private DebugContext debugContext;",
                "private ISerializationPolicy serializationPolicy;",
            ],
        ),
        (
            "SerializationPolicies.cs",
            &[
                "private static ISerializationPolicy everythingPolicy;",
                "private static ISerializationPolicy unityPolicy;",
                "private static ISerializationPolicy strictPolicy;",
            ],
        ),
    ];

    for (subpath, decls) in volatile_files {
        let rel = format!("{D}/{subpath}");
        let mut s = tree
            .get(&rel)
            .with_context(|| format!("137: missing file {rel}"))?
            .to_string();
        for dcl in *decls {
            let new_dcl = PRIV_PREFIX_RE.replace(dcl, "${1}volatile ");
            let old_line = format!("\t\t{dcl}\n");
            let new_line =
                format!("\t\t{new_dcl} {TAG}: volatile (not kept by IL2CPP metadata)\n");
            s = sub(s, &old_line, &new_line, &format!("{rel}: {dcl}"), 1)?;
        }
        tree.set(rel, s);
    }

    let dec_old = "\t\t\t\tdecimal result = 0m;\n\
                   \t\t\t\tdecimal value15 = 0m;\n\
                   \t\t\t\tReadDecimal(out value15);\n\
                   \t\t\t\tresult.flags = value15.flags;\n\
                   \t\t\t\tresult.hi = value15.hi;\n\
                   \t\t\t\tresult.lo = (int)value15.Low64;\n\
                   \t\t\t\tresult.mid = (int)(value15.Low64 >> 32);\n\
                   \t\t\t\tresult.ulomidLE = value15.Low64;\n\
                   \t\t\t\treturn result;";
    let dec_new = format!(
        "\t\t\t\tdecimal value15 = 0m; {TAG}: the 16-byte copy\n\
         \t\t\t\tReadDecimal(out value15);\n\
         \t\t\t\treturn value15;"
    );

    for reader in ["JsonDataReader.cs", "SerializationNodeDataReader.cs"] {
        let rel = format!("{D}/{reader}");
        let s = tree
            .get(&rel)
            .with_context(|| format!("137: missing file {rel}"))?
            .to_string();
        let s = sub(s, dec_old, &dec_new, &format!("{rel}: decimal reader"), 1)?;
        tree.set(rel, s);
    }

    let table_path = build_table_path(ctx, "137_sirenix_hand_bodies", "cs.txt")?;
    let text = read_text_lf(&table_path)?;
    let (n, nf, removed) = sirenix_tables::apply_table(tree, &text, TAG, "137")?;

    Ok((
        0,
        format!(
            "137: volatile x7, decimal readers x2; {n} table bodies in {nf} files ({removed} orphaned compiler-generated types dropped)"
        ),
    ))
}
