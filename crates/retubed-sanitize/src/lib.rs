use anyhow::{Context, Result};
use fancy_regex::Regex as FancyRegex;
use rayon::prelude::*;
use regex::Regex;
use std::borrow::Cow;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use walkdir::WalkDir;

static IL2CPP_USING: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?m)^using Unity\.IL2CPP\.Metadata;\r?\n").unwrap());
static SAIT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(__StaticArrayInitTypeSize)=(\d+)").unwrap());
fn compile_fancy(pattern: &str) -> FancyRegex {
    fancy_regex::RegexBuilder::new(pattern)
        .backtrack_limit(100_000_000)
        .build()
        .unwrap()
}

static SELF_AS: LazyLock<FancyRegex> = LazyLock::new(|| {
    compile_fancy(
        r"\((?P<t>[\w.]+<[\w, .]+>)\)System\.Runtime\.CompilerServices\.Unsafe\.As<(?P=t), [\w.]+<[, ]*>>\(ref this\)",
    )
});
static REF_ADD: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\(ref \*\(byte\*\)(?P<a>\w+)\) \+ \(ref (?P<b>\w+)\)").unwrap());
static CG_DOTTED: LazyLock<FancyRegex> = LazyLock::new(|| {
    compile_fancy(
        r"(?<![A-Za-z0-9_])<([^<>\s]*[-.][^<>\s]*(?:<[^<>\s]*>[^<>\s]*)?|[^<>\s]*<[^<>\s]*>[^<>\s]*[-.][^<>\s]*)>([A-Za-z0-9_][A-Za-z0-9_|]*)",
    )
});
static CG: LazyLock<FancyRegex> = LazyLock::new(|| {
    compile_fancy(r"(?<![A-Za-z0-9_])<([A-Za-z0-9_]*)>([A-Za-z0-9_][A-Za-z0-9_|]*)")
});
static BARE: LazyLock<FancyRegex> =
    LazyLock::new(|| compile_fancy(r"(?<![A-Za-z0-9_])<(PrivateImplementationDetails|Module)>"));
static DOLLAR: LazyLock<FancyRegex> = LazyLock::new(|| {
    compile_fancy(r"(?<=[A-Za-z0-9_])\$(?=[A-Za-z_])|(?<![A-Za-z0-9_\x22@])\$(?=[A-Za-z_])")
});
static HASH: LazyLock<FancyRegex> =
    LazyLock::new(|| compile_fancy(r"(?<![A-Za-z0-9_])([0-9][0-9A-F]{63})(?![A-Za-z0-9_])"));
static NON_IDENT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[^A-Za-z0-9_]").unwrap());

#[derive(Debug, Default, Clone)]
pub struct SanitizeStats {
    pub il2cpp_using: usize,
    pub self_as: usize,
    pub ref_add: usize,
    pub cg_dotted: usize,
    pub cg: usize,
    pub bare: usize,
    pub sait: usize,
    pub dollar: usize,
    pub hash: usize,
}

impl SanitizeStats {
    pub fn merge(&mut self, other: &Self) {
        self.il2cpp_using += other.il2cpp_using;
        self.self_as += other.self_as;
        self.ref_add += other.ref_add;
        self.cg_dotted += other.cg_dotted;
        self.cg += other.cg;
        self.bare += other.bare;
        self.sait += other.sait;
        self.dollar += other.dollar;
        self.hash += other.hash;
    }

    pub fn as_sorted_entries(&self) -> Vec<(&'static str, usize)> {
        let mut v = vec![
            ("using Unity.IL2CPP.Metadata", self.il2cpp_using),
            ("Unsafe.As(ref this) to an open generic", self.self_as),
            ("byte-ref arithmetic", self.ref_add),
            ("compiler-generated (dotted)", self.cg_dotted),
            ("compiler-generated", self.cg),
            ("bare <Name>", self.bare),
            ("StaticArrayInitTypeSize", self.sait),
            ("$ in identifier", self.dollar),
            ("digit-leading hash field", self.hash),
        ];
        v.retain(|(_, c)| *c > 0);
        v.sort_by(|a, b| b.1.cmp(&a.1));
        v
    }
}

#[derive(Debug, Clone)]
pub struct SanitizeReport {
    pub files: usize,
    pub stats: SanitizeStats,
}

/// Splits C# text into `(is_code, slice)` chunks matching `_analysis/compile_gate/sanitize.py`.
pub fn split_code(text: &str) -> Vec<(bool, &str)> {
    let bytes = text.as_bytes();
    let n = bytes.len();
    let mut i = 0usize;
    let mut start = 0usize;
    let mut out = Vec::new();

    while i < n {
        let c = bytes[i];
        let nxt = if i + 1 < n { bytes[i + 1] } else { 0 };
        let j = if c == b'/' && nxt == b'/' {
            match memchr_byte(bytes, b'\n', i) {
                Some(k) => k,
                None => n,
            }
        } else if c == b'/' && nxt == b'*' {
            match find_sub(bytes, b"*/", i + 2) {
                Some(k) => k + 2,
                None => n,
            }
        } else if c == b'"'
            || ((c == b'@' || c == b'$') && nxt == b'"')
            || ((c == b'@' || c == b'$')
                && (nxt == b'@' || nxt == b'$')
                && i + 2 < n
                && bytes[i + 2] == b'"')
        {
            let q = memchr_byte(bytes, b'"', i).unwrap_or(n);
            let verbatim = bytes[i..q].contains(&b'@');
            let mut k = q + 1;
            while k < n {
                if verbatim {
                    if bytes[k] == b'"' {
                        if k + 1 < n && bytes[k + 1] == b'"' {
                            k += 2;
                            continue;
                        }
                        k += 1;
                        break;
                    }
                } else {
                    if bytes[k] == b'\\' {
                        k += 2;
                        continue;
                    }
                    if bytes[k] == b'"' || bytes[k] == b'\n' {
                        k += 1;
                        break;
                    }
                }
                k += 1;
            }
            k.min(n)
        } else if c == b'\'' {
            let mut k = i + 1;
            while k < n && bytes[k] != b'\'' && bytes[k] != b'\n' {
                k += if bytes[k] == b'\\' { 2 } else { 1 };
            }
            (k + 1).min(n)
        } else {
            i += 1;
            continue;
        };

        if start < i {
            out.push((true, &text[start..i]));
        }
        out.push((false, &text[i..j]));
        i = j;
        start = j;
    }
    if start < n {
        out.push((true, &text[start..n]));
    }
    out
}

#[inline]
fn memchr_byte(hay: &[u8], needle: u8, from: usize) -> Option<usize> {
    hay[from..].iter().position(|&b| b == needle).map(|d| from + d)
}

#[inline]
fn find_sub(hay: &[u8], needle: &[u8], from: usize) -> Option<usize> {
    if needle.is_empty() || from + needle.len() > hay.len() {
        return None;
    }
    hay[from..]
        .windows(needle.len())
        .position(|w| w == needle)
        .map(|d| from + d)
}

fn fancy_replace_all<F>(re: &FancyRegex, text: &str, mut f: F) -> (String, usize)
where
    F: FnMut(&fancy_regex::Captures<'_>) -> String,
{
    let mut out = String::new();
    let mut last = 0usize;
    let mut count = 0usize;
    let mut pos = 0usize;
    while let Ok(Some(caps)) = re.captures_from_pos(text, pos) {
        let m = caps.get(0).unwrap();
        out.push_str(&text[last..m.start()]);
        out.push_str(&f(&caps));
        last = m.end();
        pos = if m.end() > m.start() {
            m.end()
        } else {
            match text[m.end()..].chars().next() {
                Some(ch) => m.end() + ch.len_utf8(),
                None => break,
            }
        };
        count += 1;
    }
    if count == 0 {
        return (text.to_string(), 0);
    }
    out.push_str(&text[last..]);
    (out, count)
}

pub fn fix_code(chunk: &str, stats: &mut SanitizeStats) -> String {
    let mut s: Cow<'_, str> = Cow::Borrowed(chunk);

    if s.contains("using Unity.IL2CPP.Metadata;") {
        let mut n = 0usize;
        let next = IL2CPP_USING.replace_all(&s, |_: &regex::Captures<'_>| {
            n += 1;
            ""
        });
        if n > 0 {
            stats.il2cpp_using += n;
            s = Cow::Owned(next.into_owned());
        }
    }

    if s.contains("Unsafe.As<") {
        let (next, n) = fancy_replace_all(&SELF_AS, &s, |_| "this".to_string());
        if n > 0 {
            stats.self_as += n;
            s = Cow::Owned(next);
        }
    }

    if s.contains("(ref *(byte*)") {
        let mut n = 0usize;
        let next = REF_ADD.replace_all(&s, |caps: &regex::Captures<'_>| {
            n += 1;
            format!(
                "(byte*)System.Runtime.CompilerServices.Unsafe.AsPointer(ref {}) + {}",
                &caps["b"], &caps["a"]
            )
        });
        if n > 0 {
            stats.ref_add += n;
            s = Cow::Owned(next.into_owned());
        }
    }

    if s.contains('<') {
        let (next, n) = fancy_replace_all(&CG_DOTTED, &s, |caps| {
            let g1 = caps.get(1).unwrap().as_str();
            let g2 = caps.get(2).unwrap().as_str();
            format!(
                "CG_{}_{}",
                NON_IDENT.replace_all(g1, "_"),
                g2.replace('|', "_")
            )
        });
        if n > 0 {
            stats.cg_dotted += n;
            s = Cow::Owned(next);
        }

        loop {
            let (next, n) = fancy_replace_all(&CG, &s, |caps| {
                let g1 = caps.get(1).unwrap().as_str();
                let g2 = caps.get(2).unwrap().as_str();
                format!("CG_{g1}_{}", g2.replace('|', "_"))
            });
            if n == 0 {
                break;
            }
            stats.cg += n;
            s = Cow::Owned(next);
        }

        let (next, n) = fancy_replace_all(&BARE, &s, |caps| {
            let g1 = caps.get(1).unwrap().as_str();
            format!("CG_{g1}")
        });
        if n > 0 {
            stats.bare += n;
            s = Cow::Owned(next);
        }
    }

    if s.contains("__StaticArrayInitTypeSize=") {
        let mut n = 0usize;
        let next = SAIT.replace_all(&s, |caps: &regex::Captures<'_>| {
            n += 1;
            format!("{}_{}", &caps[1], &caps[2])
        });
        if n > 0 {
            stats.sait += n;
            s = Cow::Owned(next.into_owned());
        }
    }

    if s.contains('$') {
        let (next, n) = fancy_replace_all(&DOLLAR, &s, |_| "_".to_string());
        if n > 0 {
            stats.dollar += n;
            s = Cow::Owned(next);
        }
    }

    if s.len() >= 64 {
        let (next, n) = fancy_replace_all(&HASH, &s, |caps| {
            let g1 = caps.get(1).unwrap().as_str();
            format!("H_{g1}")
        });
        if n > 0 {
            stats.hash += n;
            s = Cow::Owned(next);
        }
    }

    s.into_owned()
}

pub fn sanitize_text(text: &str, stats: &mut SanitizeStats) -> String {
    let chunks = split_code(text);
    let mut out = String::with_capacity(text.len());
    for (is_code, ch) in chunks {
        if is_code {
            out.push_str(&fix_code(ch, stats));
        } else {
            out.push_str(ch);
        }
    }
    out
}

pub fn sanitize_tree(src: &Path, dst: &Path) -> Result<SanitizeReport> {
    if dst.is_dir() {
        fs::remove_dir_all(dst).with_context(|| format!("remove {}", dst.display()))?;
    }
    fs::create_dir_all(dst).with_context(|| format!("create {}", dst.display()))?;

    let cs_files: Vec<(PathBuf, PathBuf)> = WalkDir::new(src)
        .into_iter()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_file() && e.file_name().to_string_lossy().ends_with(".cs"))
        .map(|e| {
            let p = e.into_path();
            let rel = p.strip_prefix(src).unwrap().to_path_buf();
            (p, rel)
        })
        .collect();

    let per_file_stats: Vec<SanitizeStats> = cs_files
        .par_iter()
        .map(|(p, rel)| -> Result<SanitizeStats> {
            // Python sanitize.py reads without newline='' (universal newlines: \r\n and \r -> \n)
            // and writes with newline='', so match that normalization byte-for-byte.
            let raw = fs::read_to_string(p).with_context(|| format!("read {}", p.display()))?;
            let text = if raw.contains('\r') {
                raw.replace("\r\n", "\n").replace('\r', "\n")
            } else {
                raw
            };
            let mut st = SanitizeStats::default();
            let res = sanitize_text(&text, &mut st);
            let q = dst.join(rel);
            if let Some(parent) = q.parent() {
                fs::create_dir_all(parent)?;
            }
            fs::write(&q, res).with_context(|| format!("write {}", q.display()))?;
            Ok(st)
        })
        .collect::<Result<Vec<_>>>()?;

    let mut total = SanitizeStats::default();
    for st in &per_file_stats {
        total.merge(st);
    }

    Ok(SanitizeReport {
        files: cs_files.len(),
        stats: total,
    })
}

pub fn format_log(dst: &Path, report: &SanitizeReport) -> String {
    let mut lines = vec![format!("{} files -> {}", report.files, dst.display())];
    for (k, v) in report.stats.as_sorted_entries() {
        lines.push(format!("  {v:7}  {k}"));
    }
    lines.join("\n") + "\n"
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn sanitize_matches_python_byte_for_byte() {
        let td = tempdir().unwrap();
        let src = td.path().join("src");
        let dst_rs = td.path().join("rs");
        fs::create_dir_all(src.join("Asm")).unwrap();

        let h64 = "0".repeat(64);
        let sample = format!(
            concat!(
                "using Unity.IL2CPP.Metadata;\n",
                "using System;\n",
                "// <Comment>d__1 should not change\n",
                "/* <Block>d__2 $Foo should not change */\n",
                "class <PrivateImplementationDetails> {{\n",
                "  struct __StaticArrayInitTypeSize=151 {{}}\n",
                "  static __StaticArrayInitTypeSize=151 {h};\n",
                "  string s1 = \"<Str>d__3 $Bar\";\n",
                "  string s2 = @\"<Verb>d__4 \"\"escaped\"\" \\\";\n",
                "  string s3 = $\"<Interp>d__5 {{x}}\";\n",
                "  char c1 = '<';\n",
                "  int <x>k__BackingField;\n",
                "  int <>1__state;\n",
                "  class <<Outer>g__Inner|3_0>d__9 {{}}\n",
                "  class <System-Collections-Generic-IEnumerable<System-Object>-GetEnumerator>d__25 {{}}\n",
                "  class <.cctor>b__0 {{}}\n",
                "  void Foo$PostfixBurstDelegate() {{ $BurstDirectCall(); }}\n",
                "  unsafe void Ptr(int a, int b) {{ var p = (ref *(byte*)a) + (ref b); }}\n",
                "  Foo<int> Self() {{ return (Foo<int>)System.Runtime.CompilerServices.Unsafe.As<Foo<int>, Foo<>>(ref this); }}\n",
                "}}\n",
                "class <Module> {{}}\n"
            ),
            h = h64
        );
        fs::write(src.join("Asm").join("Sample.cs"), &sample).unwrap();

        let crlf_sample = "using Unity.IL2CPP.Metadata;\r\nclass C { int <a1>k__BackingField; }\r\n";
        fs::write(src.join("Asm").join("Crlf.cs"), crlf_sample).unwrap();

        let rep = sanitize_tree(&src, &dst_rs).unwrap();
        assert_eq!(rep.files, 2);

        let sample_out = fs::read_to_string(dst_rs.join("Asm").join("Sample.cs")).unwrap();
        assert!(!sample_out.contains("\r\n"), "CRLF should be normalized to LF");
        assert!(sample_out.contains("\"<Str>d__3 $Bar\""), "string literals must stay untouched");
        assert!(sample_out.contains("@\"<Verb>d__4 \"\"escaped\"\" \\\""), "verbatim strings must stay untouched");
        assert!(sample_out.contains("$\"<Interp>d__5 {x}\""), "interpolated strings must stay untouched");
        assert!(!sample_out.contains("<x>k__BackingField"), "compiler-generated backing field names must be sanitized");
        assert!(!sample_out.contains("<>1__state"), "state machine field names must be sanitized");
        assert!(sample_out.contains("CG_x_k__BackingField"), "backing field should rename to CG_x_k__BackingField");
        assert!(sample_out.contains("CG__1__state"), "state field should rename to CG__1__state");
        assert!(sample_out.contains("Foo_PostfixBurstDelegate"), "Burst delegate symbol should replace $");

        let crlf_out = fs::read_to_string(dst_rs.join("Asm").join("Crlf.cs")).unwrap();
        assert!(!crlf_out.contains("\r\n"), "CRLF must be normalized to LF");
        assert!(crlf_out.contains("CG_a1_k__BackingField"));
    }
}
