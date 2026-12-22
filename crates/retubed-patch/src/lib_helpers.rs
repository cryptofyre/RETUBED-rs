use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Context, Result};
use fancy_regex::Regex as FancyRegex;
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Anchor {
    pub spec: String,
    pub line: usize,
    pub lines: usize,
    pub offset: usize,
    pub length: usize,
    pub first: String,
    pub block: String,
    pub text: String,
}

impl Anchor {
    pub fn parse(spec: &str) -> Result<Self> {
        let parts: Vec<&str> = spec.split(':').collect();
        if parts.len() != 8 || parts[0] != "A1" {
            bail!("not an anchor: {spec:?}");
        }
        Ok(Self {
            spec: spec.to_string(),
            line: parts[1].parse()?,
            lines: parts[2].parse()?,
            offset: parts[3].parse()?,
            length: parts[4].parse()?,
            first: parts[5].to_string(),
            block: parts[6].to_string(),
            text: parts[7].to_string(),
        })
    }
}

/// Lowercase SHA-256 hex truncated to `n` chars (matches `_lib._h`).
pub fn anchor_hash(s: &str, n: usize) -> String {
    let mut h = Sha256::new();
    h.update(s.as_bytes());
    hex::encode(h.finalize())[..n].to_string()
}

/// Resolve an `Anchor` inside `text`, returning the exact original substring from the player's tree.
/// Note: `offset` and `length` are Unicode char offsets matching Python `str` slicing.
pub fn resolve(text: &str, a: &Anchor) -> Option<String> {
    let lines: Vec<&str> = text.split('\n').collect();

    let check_at = |i: usize| -> Option<String> {
        if i + a.lines > lines.len() {
            return None;
        }
        let block = lines[i..i + a.lines].join("\n");
        if anchor_hash(&block, 24) != a.block {
            return None;
        }
        let old: String = block.chars().skip(a.offset).take(a.length).collect();
        if old.chars().count() == a.length && anchor_hash(&old, 24) == a.text {
            Some(old)
        } else {
            None
        }
    };

    if a.line >= 1 {
        if let Some(found) = check_at(a.line - 1) {
            return Some(found);
        }
    }
    for (i, line) in lines.iter().enumerate() {
        if anchor_hash(line, 16) == a.first {
            if let Some(found) = check_at(i) {
                return Some(found);
            }
        }
    }
    None
}

/// Compute the anchor of `text[pos..pos + byte_len]`.
pub fn make_anchor(text: &str, pos: usize, byte_len: usize) -> String {
    let ls = text[..pos].rfind('\n').map_or(0, |i| i + 1);
    let line = text[..ls].bytes().filter(|&b| b == b'\n').count();
    let end = text[pos + byte_len..]
        .find('\n')
        .map_or(text.len(), |i| pos + byte_len + i);
    let block = &text[ls..end];
    let nlines = block.bytes().filter(|&b| b == b'\n').count() + 1;
    let first = block.split('\n').next().unwrap_or("");
    let old = &text[pos..pos + byte_len];
    let char_off = text[ls..pos].chars().count();
    let char_len = old.chars().count();
    format!(
        "A1:{}:{}:{}:{}:{}:{}:{}",
        line + 1,
        nlines,
        char_off,
        char_len,
        anchor_hash(first, 16),
        anchor_hash(block, 24),
        anchor_hash(old, 24)
    )
}

/// Byte index just past the `}` matching the `{` at `open_brace` (matches `_lib._block_end`).
pub fn block_end(s: &str, open_brace: usize) -> Result<usize> {
    let b = s.as_bytes();
    let n = b.len();
    let mut depth = 0i32;
    let mut i = open_brace;
    while i < n {
        let c = b[i];
        if c == b'/' && i + 1 < n && b[i + 1] == b'/' {
            i = b[i..].iter().position(|&x| x == b'\n').map_or(n, |d| i + d);
            continue;
        }
        if c == b'/' && i + 1 < n && b[i + 1] == b'*' {
            i = b[i..]
                .windows(2)
                .position(|w| w == b"*/")
                .map_or(n, |d| i + d + 2);
            continue;
        }
        if c == b'"' {
            let verbatim = i > 0 && b[i - 1] == b'@';
            i += 1;
            while i < n {
                if !verbatim && b[i] == b'\\' {
                    i += 2;
                    continue;
                }
                if b[i] == b'"' {
                    if verbatim && i + 1 < n && b[i + 1] == b'"' {
                        i += 2;
                        continue;
                    }
                    break;
                }
                i += 1;
            }
            i += 1;
            continue;
        }
        if c == b'\'' {
            i += 1;
            while i < n && b[i] != b'\'' {
                i += if b[i] == b'\\' { 2 } else { 1 };
            }
            i += 1;
            continue;
        }
        if c == b'{' {
            depth += 1;
        } else if c == b'}' {
            depth -= 1;
            if depth == 0 {
                return Ok(i + 1);
            }
        }
        i += 1;
    }
    bail!("unbalanced braces")
}

fn swallow_leading_attributes(s: &str, mut line_start: usize) -> usize {
    while line_start > 0 {
        let prev_end = line_start - 1;
        let prev_start = s[..prev_end].rfind('\n').map_or(0, |i| i + 1);
        if s[prev_start..prev_end].trim().starts_with('[') {
            line_start = prev_start;
        } else {
            break;
        }
    }
    line_start
}

pub fn remove_type(s: &str, decl: &str) -> Result<String> {
    let i = s
        .find(decl)
        .ok_or_else(|| anyhow::anyhow!("declaration not found: {decl}"))?;
    let line_start = swallow_leading_attributes(s, s[..i].rfind('\n').map_or(0, |p| p + 1));
    let brace = s[i..]
        .find('{')
        .map(|d| i + d)
        .ok_or_else(|| anyhow::anyhow!("missing opening brace for {decl}"))?;
    let mut end = block_end(s, brace)?;
    if s[end..].starts_with('\n') {
        end += 1;
    }
    if s[end..].starts_with('\n') {
        end += 1;
    }
    Ok(format!("{}{}", &s[..line_start], &s[end..]))
}

/// Compile a `fancy_regex::Regex` with a generous backtrack limit (100x default)
/// so large recovered `.cs` files do not hit the 1,000,000-step default limit.
pub fn compile_fancy(pattern: &str) -> std::result::Result<FancyRegex, fancy_regex::Error> {
    fancy_regex::RegexBuilder::new(pattern)
        .backtrack_limit(100_000_000)
        .build()
}

pub fn replace_method(s: &str, sig_regex: &str, new_text: &str) -> Result<String> {
    let re = compile_fancy(sig_regex)?;
    let mut matches = Vec::new();
    let mut pos = 0usize;
    while let Some(m) = re.find_from_pos(s, pos)? {
        matches.push((m.start(), m.end()));
        pos = m.end().max(pos + 1);
    }
    if matches.len() != 1 {
        bail!("{sig_regex:?}: {} matches", matches.len());
    }
    let (ms, me) = matches[0];
    let line_start = swallow_leading_attributes(s, s[..ms].rfind('\n').map_or(0, |p| p + 1));
    let brace = s[me..]
        .find('{')
        .map(|d| me + d)
        .ok_or_else(|| anyhow::anyhow!("missing opening brace for {sig_regex:?}"))?;
    let end = block_end(s, brace)?;
    Ok(format!(
        "{}{}{}",
        &s[..line_start],
        new_text.trim_end_matches('\n'),
        &s[end..]
    ))
}

/// Remove a compiler-generated state machine type and replace its kickoff method (matches `_lib.relift`).
pub fn relift(
    tree: &mut SourceTree,
    rel: &str,
    state_machine_decl: &str,
    kickoff_regex: &str,
    new_method: &str,
    tag: &str,
) -> Result<(bool, String)> {
    let s = tree
        .get(rel)
        .with_context(|| format!("{tag}: missing file {rel}"))?
        .to_string();
    if !s.contains(state_machine_decl) {
        return Ok((false, format!("{tag}: already applied")));
    }
    let s = remove_type(&s, state_machine_decl)?;
    let s = replace_method(&s, kickoff_regex, new_method)?;
    tree.set(rel.to_string(), s);
    Ok((true, format!("{tag}: applied")))
}

/// Read a text file normalizing CRLF/CR to LF (matching Python's universal newlines `open().read()`).
pub fn read_text_lf(path: &Path) -> Result<String> {
    let raw = fs::read_to_string(path).with_context(|| format!("read {}", path.display()))?;
    let s = raw.strip_prefix('\u{feff}').unwrap_or(&raw);
    Ok(s.replace("\r\n", "\n").replace('\r', "\n"))
}

/// Resolve a per-game-build table `<name>.<version>.<ext>` in `derived_dir` then `patches_dir`.
pub fn build_table_path(ctx: &NativeCtx<'_>, name: &str, ext: &str) -> Result<PathBuf> {
    let fn_name = format!("{name}.{}.{ext}", ctx.game_version);
    if let Some(d) = ctx.derived_dir {
        let p = d.join(&fn_name);
        if p.exists() {
            return Ok(p);
        }
    }
    let p = ctx.patches_dir.join(&fn_name);
    if p.exists() {
        return Ok(p);
    }
    bail!(
        "{name}: no table {fn_name} in derived_dir ({:?}) or patches_dir ({})",
        ctx.derived_dir,
        ctx.patches_dir.display()
    );
}

/// Write a patch report file to `report_dir` (or `patches_dir` if unset).
pub fn write_report(ctx: &NativeCtx<'_>, filename: &str, content: &str) -> Result<()> {
    let dir = ctx.report_dir.unwrap_or(ctx.patches_dir);
    fs::create_dir_all(dir)?;
    fs::write(dir.join(filename), content)
        .with_context(|| format!("write report {}", dir.join(filename).display()))?;
    Ok(())
}

/// Sentinel returned when an anchor cannot be resolved (matches `_lib._MISS`).
pub const ANCHOR_MISS: &str = "\0anchor-not-found\0";

/// Resolve an anchor spec in `text`, returning `None` if missing (does not fail).
pub fn resolve_spec(text: &str, spec: &str) -> Result<Option<String>> {
    let a = Anchor::parse(spec)?;
    Ok(resolve(text, &a))
}

/// Resolve an anchor spec (`A1:...`) or return a plain literal unchanged (matches `_lib.resolve`).
/// On anchor miss, returns `ANCHOR_MISS` so occurrence checks fail cleanly.
pub fn resolve_or_literal(text: &str, old_or_anchor: &str) -> Result<String> {
    if old_or_anchor.starts_with("A1:") {
        let a = Anchor::parse(old_or_anchor)?;
        Ok(resolve(text, &a).unwrap_or_else(|| ANCHOR_MISS.to_string()))
    } else {
        Ok(old_or_anchor.to_string())
    }
}

/// Resolve an anchor spec (`A1:...`) or plain literal, returning an error if the anchor is not found.
pub fn resolve_required(text: &str, old_or_anchor: &str, label: &str) -> Result<String> {
    if old_or_anchor.starts_with("A1:") {
        let a = Anchor::parse(old_or_anchor)?;
        resolve(text, &a).ok_or_else(|| anyhow::anyhow!("{label}: anchor not found: {old_or_anchor}"))
    } else {
        Ok(old_or_anchor.to_string())
    }
}

/// Replace an exact single occurrence of an anchor or literal substring.
pub fn replace_once(s: &str, old_or_anchor: &str, new_text: &str, label: &str) -> Result<String> {
    let old = resolve_or_literal(s, old_or_anchor)?;
    let count = s.matches(&old).count();
    if count != 1 {
        bail!("{label}: expected 1 match, found {count}");
    }
    Ok(s.replacen(&old, new_text, 1))
}

/// Replace an exact expected number of occurrences of an anchor or literal substring.
pub fn replace_exact(
    s: &str,
    old_or_anchor: &str,
    new_text: &str,
    expected: usize,
    label: &str,
) -> Result<String> {
    let old = resolve_or_literal(s, old_or_anchor)?;
    let count = s.matches(&old).count();
    if count != expected {
        bail!("{label}: expected {expected} match(es), found {count}");
    }
    Ok(s.replace(&old, new_text))
}

/// Resolve an anchor/literal method signature, escape it for regex, and replace the full method.
pub fn replace_method_anchored(
    s: &str,
    anchor_or_literal: &str,
    new_text: &str,
    label: &str,
) -> Result<String> {
    let sig = resolve_required(s, anchor_or_literal, label)?;
    let escaped = regex::escape(&sig);
    replace_method(s, &escaped, new_text)
        .with_context(|| format!("{label}: replace_method_anchored failed"))
}

/// Replace a single regex match with a literal string (NO `$` capture expansion).
pub fn regex_replace_once_literal(
    s: &str,
    pattern: &str,
    replacement: &str,
    label: &str,
) -> Result<String> {
    let re = compile_fancy(pattern)?;
    let mut matches = Vec::new();
    let mut pos = 0usize;
    while let Some(m) = re.find_from_pos(s, pos)? {
        matches.push((m.start(), m.end()));
        pos = m.end().max(pos + 1);
    }
    if matches.len() != 1 {
        bail!("{label}: expected 1 regex match, found {}", matches.len());
    }
    let (ms, me) = matches[0];
    Ok(format!("{}{}{}", &s[..ms], replacement, &s[me..]))
}

/// Format an `f64` matching Python's `repr(float(v)) + 'f'` (e.g. `0.0` -> `"0.0f"`).
pub fn py_float_repr_f(v: f64) -> String {
    let mut s = v.to_string();
    if v.is_finite() && !s.contains('.') && !s.contains('e') && !s.contains('E') {
        s.push_str(".0");
    }
    s.push('f');
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn anchor_make_and_resolve_with_shift() {
        let orig = "line1\n  foo(bar);\n  baz();\nline4\n";
        let pos = orig.find("foo(bar);").unwrap();
        let spec = make_anchor(orig, pos, "foo(bar);".len());
        let a = Anchor::parse(&spec).unwrap();
        assert_eq!(resolve(orig, &a).as_deref(), Some("foo(bar);"));

        let shifted = "extra1\nextra2\n".to_string() + orig;
        assert_eq!(resolve(&shifted, &a).as_deref(), Some("foo(bar);"));
    }

    #[test]
    fn block_end_ignores_strings_and_comments() {
        let s = "void F() { /* } */ string x = \"}\"; string y = @\"\"\"}\"; { } } tail";
        let brace = s.find('{').unwrap();
        let end = block_end(s, brace).unwrap();
        assert_eq!(&s[end..], " tail");
    }

    #[test]
    fn replace_helpers_and_float_repr() {
        let orig = "class C {\n  [Attr]\n  void Foo() { return; }\n  void Bar() { int x = 1; }\n}\n";
        let pos = orig.find("void Foo()").unwrap();
        let spec = make_anchor(orig, pos, "void Foo()".len());

        let out = replace_method_anchored(orig, &spec, "  void Foo() { int y = 2; }", "t").unwrap();
        assert!(!out.contains("[Attr]"));
        assert!(out.contains("int y = 2;"));
        assert!(out.contains("void Bar()"));

        let r1 = replace_once(orig, "int x = 1;", "int x = 2;", "t").unwrap();
        assert!(r1.contains("int x = 2;"));
        assert!(replace_once(orig, "missing", "x", "t").is_err());

        let r2 = regex_replace_once_literal(orig, r"int x = \d+;", "string s = $\"{x}\";", "t").unwrap();
        assert!(r2.contains("string s = $\"{x}\";"));

        let r3 = replace_exact("a b a", "a", "z", 2, "t").unwrap();
        assert_eq!(r3, "z b z");
        assert!(replace_exact("a b a", "a", "z", 1, "t").is_err());

        assert_eq!(py_float_repr_f(0.0), "0.0f");
        assert_eq!(py_float_repr_f(-0.0), "-0.0f");
        assert_eq!(py_float_repr_f(1.0), "1.0f");
        assert_eq!(py_float_repr_f(0.5), "0.5f");
        assert_eq!(py_float_repr_f(-0.125), "-0.125f");
    }

    #[test]
    fn compile_fancy_and_large_global_patches_stress() {
        let re = compile_fancy(r"(?m)^(\t+)internal (static )?(?=[^\n]*\bCG_)").unwrap();
        let mut big = String::with_capacity(2_300_000);
        big.push_str("public class Stress\n{\n");
        let pad = "\t[Attr]\n\tinternal void Pad(int a)\n\t{\n\t\tint y = a;\n\t}\n";
        while big.len() < 2_200_000 {
            big.push_str(pad);
        }
        big.push_str("\tinternal static void CG_X()\n\t{\n\t}\n");
        big.push_str("\tpublic void VecTest<T>(NativeList<T> list) where T : struct\n\t{\n");
        big.push_str("\t\tVector3 a = Vector3.zeroVector;\n");
        big.push_str("\t\tVector3 b = ref Vector3.oneVector;\n");
        big.push_str("\t\tVector3.upVector.x = 1f;\n");
        big.push_str("\t\tQuaternion q = Quaternion.identityQuaternion;\n");
        big.push_str("\t\tref Foo f = ref c.ValueRO;\n");
        big.push_str("\t\tref readonly Foo g = ref c.ValueRO;\n");
        big.push_str("\t}\n}\n");

        // compile_fancy works past byte 2,200,000
        let m = re.find_from_pos(&big, 2_190_000).unwrap();
        assert!(m.is_some());

        let tmp = tempfile::tempdir().unwrap();
        let mut tree = SourceTree::load_from_disk(tmp.path()).unwrap();
        tree.set("Asm/Stress.cs", big);
        let mut ctx = NativeCtx {
            patches_dir: tmp.path(),
            game_version: "v200599",
            keep_going: false,
            report_dir: Some(tmp.path()),
            derived_dir: None,
            libil2cpp_path: None,
            rewrite_pcvr: false,
            gate: None,
        };

        for patch in [
            "011_global_unity_math_internals.py",
            "012_global_ref_locals_to_engine_statics.py",
            "022_global_unmanaged_constraint.py",
            "034_global_entities_accessor_copies.py",
        ] {
            let entry = crate::native::lookup_entry(patch).expect("patch registered");
            let (rc, log) = (entry.func)(&mut tree, &mut ctx).unwrap();
            assert_eq!(rc, 0, "{patch}: {log}");
            if patch == "011_global_unity_math_internals.py" {
                let mid = tree.get("Asm/Stress.cs").unwrap();
                assert!(mid.contains("Vector3 a = Vector3.zero;"));
                assert!(mid.contains("Vector3 b = ref Vector3.oneVector;"));
                assert!(mid.contains("Vector3.upVector.x = 1f;"));
            }
        }

        let out = tree.get("Asm/Stress.cs").unwrap();
        assert!(out.contains("Vector3 a = Vector3.zero;"));
        assert!(out.contains("Vector3 b = ref Vector3.oneVector;"));
        assert!(out.contains("Vector3.up.x = 1f;"));
        assert!(out.contains("Quaternion q = Quaternion.identity;"));
        assert!(out.contains("where T : unmanaged"));
        assert!(out.contains("ref readonly Foo f = ref c.ValueRO;"));
        assert!(out.contains("ref readonly Foo g = ref c.ValueRO;"));
    }
}
