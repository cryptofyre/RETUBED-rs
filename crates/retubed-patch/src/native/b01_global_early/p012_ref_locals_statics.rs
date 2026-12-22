use crate::lib_helpers::compile_fancy;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::Result;
use fancy_regex::Regex as FancyRegex;
use regex::Regex;
use std::sync::LazyLock;

static STATIC_F: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"^(Vector[234]|Quaternion)\.(zero|one|up|down|left|right|forward|back|identity|positiveInfinity|negativeInfinity)(?:Vector|Quaternion)\b(.*)$",
    )
    .unwrap()
});
static DECL: LazyLock<FancyRegex> = LazyLock::new(|| {
    compile_fancy(r"ref (?<t>[\w.<>]+) (?<n>\w+) = ref __Rewind\.Unset<\k<t>>\.Value;").unwrap()
});
static VEC_PLAIN: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"\b(Vector[234])\.(zero|one|up|down|left|right|forward|back|positiveInfinity|negativeInfinity)Vector\b",
    )
    .unwrap()
});
static QI_PLAIN: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\bQuaternion\.identityQuaternion\b").unwrap());
static LEFT_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\b(?:Vector[234]|Quaternion)\.\w+(?:Vector|Quaternion)\b").unwrap());

fn scope_end(s: &str, pos: usize) -> usize {
    let mut depth = 0i32;
    for (i, &b) in s.as_bytes().iter().enumerate().skip(pos) {
        if b == b'{' {
            depth += 1;
        } else if b == b'}' {
            if depth == 0 {
                return i;
            }
            depth -= 1;
        }
    }
    s.len()
}

pub fn run(tree: &mut SourceTree, _ctx: &NativeCtx<'_>) -> Result<(i32, String)> {
    // Pass 1: ref locals bound to engine static fields -> value locals
    let r1 = tree.par_transform_cs(|_, orig| {
        if !orig.contains("Vector") || !orig.contains("ref __Rewind.Unset") {
            return (None, (0usize, 0usize));
        }
        let mut s = orig.to_string();
        let mut converted = 0usize;
        let mut skipped = 0usize;
        let mut pos = 0usize;

        while let Ok(Some(m)) = DECL.captures_from_pos(&s, pos) {
            let m0 = m.get(0).unwrap();
            let ms = m0.start();
            let me = m0.end();
            pos = me;
            let n = m.name("n").unwrap().as_str().to_string();
            let t = m.name("t").unwrap().as_str().to_string();
            let end = scope_end(&s, me);
            let body = &s[me..end];

            let bind_re = Regex::new(&format!(r"\b{} = ref ([^;]+);", regex::escape(&n))).unwrap();
            let binds: Vec<String> = bind_re
                .captures_iter(body)
                .map(|c| c[1].trim().to_string())
                .collect();
            if binds.is_empty() {
                continue;
            }
            if !binds.iter().all(|b| STATIC_F.is_match(b)) {
                continue;
            }
            let write_pat = format!(
                r"(?<![\w.]){}\s*(?:=(?![=\s]*ref\b)(?!=)|\+=|-=|\*=|/=|\+\+|--)|\b(?:ref|out|in) {}\b",
                regex::escape(&n),
                regex::escape(&n)
            );
            let writes = compile_fancy(&write_pat)
                .ok()
                .and_then(|re| re.is_match(body).ok())
                .unwrap_or(false);
            if writes {
                skipped += 1;
                continue;
            }
            let body2 = bind_re
                .replace_all(body, |bc: &regex::Captures| {
                    let sm = STATIC_F.captures(bc[1].trim()).unwrap();
                    format!("{n} = {}.{}{};", &sm[1], &sm[2], &sm[3])
                })
                .into_owned();
            let rep = format!("{t} {n} = default;");
            let tail = s[end..].to_string();
            s = format!("{}{rep}{body2}{tail}", &s[..ms]);
            pos = ms + rep.len();
            converted += 1;
        }

        let changed = (s != orig).then_some(s);
        (changed, (converted, skipped))
    });

    let (mut converted, mut skipped) = (0usize, 0usize);
    for (_, (c, sk)) in r1 {
        converted += c;
        skipped += sk;
    }

    // Pass 2: remaining non-ref uses of the private static fields
    let r2 = tree.par_transform_cs(|_, orig| {
        if !orig.contains("Vector") && !orig.contains("Quaternion.identityQuaternion") {
            let left = if orig.contains("Vector") || orig.contains("Quaternion") {
                LEFT_RE.find_iter(orig).count()
            } else {
                0
            };
            return (None, (0, left));
        }
        let mut k = 0usize;
        let s1 = if orig.contains("Vector") {
            VEC_PLAIN
                .replace_all(orig, |caps: &regex::Captures| {
                    let m0 = caps.get(0).unwrap();
                    if orig[..m0.start()].ends_with("ref ") {
                        return m0.as_str().to_string();
                    }
                    k += 1;
                    format!(
                        "{}.{}",
                        caps.get(1).map_or("", |m| m.as_str()),
                        caps.get(2).map_or("", |m| m.as_str())
                    )
                })
                .into_owned()
        } else {
            orig.to_string()
        };
        let mut k2 = 0usize;
        let s2 = if s1.contains("Quaternion.identityQuaternion") {
            QI_PLAIN
                .replace_all(&s1, |caps: &regex::Captures| {
                    let m0 = caps.get(0).unwrap();
                    if s1[..m0.start()].ends_with("ref ") {
                        return m0.as_str().to_string();
                    }
                    k2 += 1;
                    "Quaternion.identity".to_string()
                })
                .into_owned()
        } else {
            s1
        };
        let left = if s2.contains("Vector") || s2.contains("Quaternion") {
            LEFT_RE.find_iter(&s2).count()
        } else {
            0
        };
        let changed = (k > 0 || k2 > 0).then_some(s2);
        (changed, (k + k2, left))
    });

    let (mut plain, mut left) = (0usize, 0usize);
    for (_, (p, l)) in r2 {
        plain += p;
        left += l;
    }

    Ok((
        0,
        if plain > 0 {
            format!(
                "012: {{'converted': {converted}, 'skipped': {skipped}, 'converted_plain': {plain}, 'left': {left}}}\n"
            )
        } else {
            format!("012: {{'converted': {converted}, 'skipped': {skipped}, 'left': {left}}}\n")
        },
    ))
}
