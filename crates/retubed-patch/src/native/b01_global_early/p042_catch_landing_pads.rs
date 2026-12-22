use crate::lib_helpers::{block_end, write_report};
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::Result;
use fancy_regex::Regex as FancyRegex;
use regex::Regex;
use std::sync::LazyLock;

static CATCH: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"catch \(Exception (\w+)\)\s*\{").unwrap());
static LOOP_HDR: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?s)^(?:(?:while|for|foreach|switch)\s*\(.*\)\s*|do\s*)$").unwrap());
static WS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s+").unwrap());
static TRY_OPEN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^try\s*\{").unwrap());
static IF_MOVENEXT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\s*if \((?P<cond>[^\n]*MoveNext\(\))\)\s*\{").unwrap());
static TRAILING_CONT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\n([ \t]*)continue;\s*$").unwrap());
static WHILE_TRUE_END: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"while \(true\)\s*\{$").unwrap());
static NOOP: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"^(?:global::)?(?:[\w.]+\.)?(?:NativeArray<.*>(?:\.ReadOnly)?|NativeSlice<.*>|List<.*>|HashSet<.*>|Queue<.*>|Stack<.*>|Dictionary<.*>(?:\.KeyCollection|\.ValueCollection)?)\.Enumerator$",
    )
    .unwrap()
});
static PTR_DISPOSE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\(\((?P<t>.+)\*\)\(&(?P<v>\w+)\)\)->Dispose\(\);$").unwrap());
static VAR_DISPOSE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(\w+)\.Dispose\(\);$").unwrap());
static BAD_DECL_KW: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\s*(?:return|else|case)\b").unwrap());
static TYPE_DECL: LazyLock<FancyRegex> = LazyLock::new(|| {
    crate::lib_helpers::compile_fancy(
        r"(?m)^(?<ind>\t*)(?:(?:public|private|internal|protected|static|unsafe|readonly|partial|sealed|abstract)\s+)*(?:struct|class)\s+\w+[^\n{;]*\n\k<ind>\{",
    )
    .unwrap()
});
static BURST_ATTR_END: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\[BurstCompile[^\]]*\]\s*$").unwrap());
static HAS_DISPOSE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"Dispose\(\);").unwrap());

fn norm(t: &str) -> String {
    WS.replace_all(t, " ").trim().to_string()
}

fn find_try(s: &str, close_end: usize) -> Option<(usize, usize)> {
    let mut pos = close_end;
    loop {
        let i = s[..pos].rfind("try")?;
        pos = i;
        let Some(m) = TRY_OPEN.find(&s[i..]) else {
            continue;
        };
        if i > 0 {
            if let Some(prev) = s[..i].chars().next_back() {
                if prev.is_alphanumeric() || prev == '_' {
                    continue;
                }
            }
        }
        let open = i + m.end() - 1;
        if block_end(s, open).ok() == Some(close_end) {
            return Some((i, open));
        }
    }
}

fn body_level_break(body: &str) -> bool {
    let mut stack: Vec<bool> = Vec::new();
    let mut i = 0usize;
    let b = body.as_bytes();
    let n = b.len();
    while i < n {
        let c = b[i];
        if c == b'"' {
            let mut j = i + 1;
            while j < n && b[j] != b'"' {
                j += if b[j] == b'\\' { 2 } else { 1 };
            }
            i = j + 1;
            continue;
        }
        if c == b'{' {
            let prev = body[..i].trim_end();
            let ls = [
                prev.rfind('\n'),
                prev.rfind(';'),
                prev.rfind('}'),
                prev.rfind('{'),
            ]
            .into_iter()
            .flatten()
            .max()
            .map_or(0, |p| p + 1);
            stack.push(LOOP_HDR.is_match(prev[ls..].trim()));
        } else if c == b'}' {
            stack.pop();
        } else if c == b'b' && body[i..].starts_with("break;") {
            let word_before = i > 0
                && body[..i]
                    .chars()
                    .next_back()
                    .is_some_and(|ch| ch.is_alphanumeric() || ch == '_');
            if !word_before && !stack.iter().any(|&x| x) {
                return true;
            }
        }
        i += 1;
    }
    false
}

enum RewriteA {
    None,
    Break,
    Replaced(String),
}

fn rewrite_a(s: &str, cm_start: usize, cm_end: usize, x: &str) -> RewriteA {
    let c_open = cm_end - 1;
    let Ok(c_end) = block_end(s, c_open) else {
        return RewriteA::None;
    };
    let cb = norm(&s[c_open + 1..c_end - 1]);
    let ex = regex::escape(x);
    let pm_re = Regex::new(&format!(
        r"^(?P<d>[^;{{}}]*Dispose\(\);) if \({ex} == null\) \{{ (?P<n>goto \w+;|break;|return;) \}} (?:(?P<v>\w+) = {ex}; (?:break;|goto \w+;)|throw;)$"
    ))
    .unwrap();
    let Some(pm) = pm_re.captures(&cb) else {
        return RewriteA::None;
    };
    let d = pm["d"].to_string();
    let n = pm["n"].to_string();
    let lab = n
        .strip_prefix("goto ")
        .and_then(|r| r.strip_suffix(';'))
        .map(String::from);

    let k = s[..cm_start].trim_end().len();
    if k == 0 || s.as_bytes()[k - 1] != b'}' {
        return RewriteA::None;
    }
    let Some((t_start, t_open)) = find_try(s, k) else {
        return RewriteA::None;
    };
    let inner = &s[t_open + 1..k - 1];
    let Some(im) = IF_MOVENEXT.captures(inner) else {
        return RewriteA::None;
    };
    let cond = im["cond"].to_string();
    let if_open = t_open + 1 + im.get(0).unwrap().end() - 1;
    let Ok(if_end) = block_end(s, if_open) else {
        return RewriteA::None;
    };
    if !s[if_end..k - 1].trim().is_empty() {
        return RewriteA::None;
    }
    let mut body = &s[if_open + 1..if_end - 1];
    let Some(bm) = TRAILING_CONT.find(body) else {
        return RewriteA::None;
    };
    body = &body[..bm.start()];
    if body_level_break(body) {
        return RewriteA::Break;
    }
    let before = s[..t_start].trim_end();
    if !WHILE_TRUE_END.is_match(before) {
        return RewriteA::None;
    }
    let after = &s[c_end..];
    let am_re = Regex::new(&format!(r"^\s*{}[ \t]*\n", regex::escape(&d))).unwrap();
    let Some(am) = am_re.find(after) else {
        return RewriteA::None;
    };
    let tail_start = c_end + am.end();
    let n_re = Regex::new(&format!(r"^[ \t]*{}", regex::escape(&n))).unwrap();
    if !n_re.is_match(&s[tail_start..]) {
        return RewriteA::None;
    }
    let gm_end = lab.as_ref().and_then(|l| {
        let el = regex::escape(l);
        let re = Regex::new(&format!(r"^[ \t]*goto {el};\s*\n[ \t]*{el}:[ \t]*\n")).unwrap();
        re.find(&s[tail_start..]).map(|m| m.end())
    });
    let ind_start = s[..t_start].rfind('\n').map_or(0, |i| i + 1);
    let ind = &s[ind_start..t_start];
    let new_block = format!(
        "try\n{ind}{{\n{ind}\twhile ({cond})\n{ind}\t{{{body}\n{ind}\t}}\n{ind}}}\n{ind}finally\n{ind}{{\n{ind}\t{d}\n{ind}}}\n"
    );
    let rest = if let (Some(l), Some(ge)) = (&lab, gm_end) {
        let rest_after = &s[tail_start + ge..];
        let goto_re = Regex::new(&format!(r"\bgoto {};", regex::escape(l))).unwrap();
        let others = goto_re.find_iter(&s[..t_start]).count() + goto_re.find_iter(rest_after).count();
        if others > 0 {
            format!("{ind}{l}:\n{rest_after}")
        } else {
            rest_after.to_string()
        }
    } else {
        s[tail_start..].to_string()
    };
    RewriteA::Replaced(format!("{}{new_block}{rest}", &s[..t_start]))
}

fn drop_noop(s: &str, cm_start: usize, cm_end: usize, x: &str) -> Option<String> {
    let c_open = cm_end - 1;
    let c_end = block_end(s, c_open).ok()?;
    let cb = norm(&s[c_open + 1..c_end - 1]);
    let ex = regex::escape(x);
    let pm_re = Regex::new(&format!(
        r"^(?P<d>[^;{{}}]*Dispose\(\);) if \({ex} == null\) \{{ [^{{}}]* \}} (?:throw;|\w+ = {ex}; (?:break;|goto \w+;))$"
    ))
    .unwrap();
    let pm = pm_re.captures(&cb)?;
    let d = &pm["d"];
    let typ = if let Some(tm) = PTR_DISPOSE.captures(d) {
        tm["t"].to_string()
    } else if let Some(vm) = VAR_DISPOSE.captures(d) {
        let decl_re = Regex::new(&format!(
            r"([\w.:<>\[\], ]+?)[ \t]+{}\b[ \t]*(?:=|;)",
            regex::escape(&vm[1])
        ))
        .unwrap();
        let last = decl_re
            .captures_iter(&s[..cm_start])
            .filter(|m| !BAD_DECL_KW.is_match(&m[1]))
            .last()?;
        last[1]
            .trim()
            .rsplit('\n')
            .next()
            .unwrap_or("")
            .trim()
            .to_string()
    } else {
        return None;
    };
    if !NOOP.is_match(&typ) {
        return None;
    }
    let k = s[..cm_start].trim_end().len();
    let (t_start, t_open) = find_try(s, k)?;
    Some(format!("{}{}{}", &s[..t_start], &s[t_open..k], &s[c_end..]))
}

fn in_burst_type(s: &str, pos: usize) -> bool {
    let mut best: Option<usize> = None;
    for m in TYPE_DECL.find_iter(&s[..pos]).flatten() {
        if let Ok(end) = block_end(s, m.end() - 1) {
            if m.start() < pos && pos < end {
                best = Some(m.start());
            }
        }
    }
    let Some(bs) = best else {
        return false;
    };
    let mut h_start = bs.saturating_sub(400);
    while h_start > 0 && !s.is_char_boundary(h_start) {
        h_start -= 1;
    }
    let head = &s[h_start..bs];
    BURST_ATTR_END.is_match(head)
}

fn drop_burst_store(s: &str, cm_start: usize, cm_end: usize, x: &str) -> Option<String> {
    let c_open = cm_end - 1;
    let c_end = block_end(s, c_open).ok()?;
    let cb = norm(&s[c_open + 1..c_end - 1]);
    let re = Regex::new(&format!(r"^\w+ = {}; (?:break;|goto \w+;)$", regex::escape(x))).unwrap();
    if !re.is_match(&cb) || !in_burst_type(s, cm_start) {
        return None;
    }
    let k = s[..cm_start].trim_end().len();
    let (t_start, t_open) = find_try(s, k)?;
    Some(format!("{}{}{}", &s[..t_start], &s[t_open..k], &s[c_end..]))
}

pub fn run(tree: &mut SourceTree, ctx: &NativeCtx<'_>) -> Result<(i32, String)> {
    let results = tree.par_transform_cs(|rel, orig| {
        if !orig.contains("catch (Exception") {
            return (None, (0usize, 0usize, 0usize, 0usize, Vec::new()));
        }
        let mut s = orig.to_string();
        let (mut rewritten, mut dropped, mut burst, mut manual_n) = (0, 0, 0, 0);
        let mut manual = Vec::new();
        let mut pos = 0usize;

        while pos <= s.len() {
            let Some(cm) = CATCH.captures_at(&s, pos) else {
                break;
            };
            let m0 = cm.get(0).unwrap();
            let cm_start = m0.start();
            let cm_end = m0.end();
            let x = cm[1].to_string();

            let ra = rewrite_a(&s, cm_start, cm_end, &x);
            let is_break = matches!(ra, RewriteA::Break);
            if let RewriteA::Replaced(ns) = ra {
                s = ns;
                rewritten += 1;
                pos = cm_start;
                continue;
            }
            if let Some(ns) = drop_noop(&s, cm_start, cm_end, &x) {
                s = ns;
                dropped += 1;
                pos = cm_start.saturating_sub(20);
                while pos > 0 && !s.is_char_boundary(pos) {
                    pos -= 1;
                }
                continue;
            }
            if let Some(ns) = drop_burst_store(&s, cm_start, cm_end, &x) {
                s = ns;
                burst += 1;
                pos = cm_start.saturating_sub(20);
                while pos > 0 && !s.is_char_boundary(pos) {
                    pos -= 1;
                }
                continue;
            }
            let mut look_end = (cm_end + 200).min(s.len());
            while look_end < s.len() && !s.is_char_boundary(look_end) {
                look_end += 1;
            }
            if HAS_DISPOSE.is_match(&s[cm_end..look_end]) {
                manual_n += 1;
                let line = s[..cm_start].bytes().filter(|&b| b == b'\n').count() + 1;
                let suffix = if is_break { " (body-level break)" } else { "" };
                manual.push(format!("{rel}:{line}{suffix}"));
            }
            pos = cm_end;
        }

        let changed = (s != orig).then_some(s);
        (changed, (rewritten, dropped, burst, manual_n, manual))
    });

    let (mut rewritten, mut dropped, mut burst, mut manual_n) = (0, 0, 0, 0);
    let mut manual = Vec::new();
    for (_, (r, d, b, m, ml)) in results {
        rewritten += r;
        dropped += d;
        burst += b;
        manual_n += m;
        manual.extend(ml);
    }

    let mut report = manual.join("\n");
    report.push('\n');
    write_report(ctx, "042_manual.txt", &report)?;

    Ok((
        0,
        format!(
            "042: {{'rewritten': {rewritten}, 'dropped': {dropped}, 'burst': {burst}, 'manual': {manual_n}}}\n"
        ),
    ))
}
