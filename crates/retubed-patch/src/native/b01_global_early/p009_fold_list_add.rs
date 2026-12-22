use crate::lib_helpers::block_end;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::Result;
use fancy_regex::Regex as FancyRegex;
use regex::Regex;
use std::sync::LazyLock;

static TYPED: LazyLock<FancyRegex> = LazyLock::new(|| {
    crate::lib_helpers::compile_fancy(
        r"if \(\(uint\)(?<items>\w+)\.Length > \(uint\)(?<c>\w+)\)\s*\{\s*(?<L>[\w.]+)\._size = \k<c> \+ 1;\s*\k<items>\[\k<c>\] = (?<v>[^;]+);\s*\}\s*else\s*\{\s*\k<L>\.AddWithResize\(\k<v>\);\s*\}",
    )
    .unwrap()
});
static GEN_IF: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"if \(\(uint\)(?P<items>\w+)\.Length > \(uint\)(?P<c>\w+)\)\s*\{").unwrap());
static OPAQUE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r#"if \(\(uint\)__Rewind\.Opaque<int>\("[^"]*"\) > \(uint\)\w+\)\s*\{\s*__Rewind\.Effect\("__store4\([^"]*"\);\s*__Rewind\.Effect\("__store8\([^"]*"\);\s*\}\s*else\s*\{\s*(?P<L>[^;{}]+?)\.AddWithResize\((?P<v>[^;]+)\);\s*\}"#,
    )
    .unwrap()
});
static ELSE_OPEN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\s*else\s*\{").unwrap());
static DECL_TMP: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[\w.<>\[\](), ]+? (\w+) = (.+);$").unwrap());

fn scope_end(s: &str, pos: usize) -> usize {
    let mut depth = 0i32;
    let bytes = s.as_bytes();
    for (i, &b) in bytes.iter().enumerate().skip(pos) {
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

fn drop_helpers(s: &str, start: usize, l_name: &str, names: &[String]) -> String {
    let mut win_start = start;
    for _ in 0..8 {
        if win_start > 0 {
            win_start = s[..win_start - 1].rfind('\n').map_or(0, |i| i + 1);
        } else {
            win_start = 0;
        }
    }
    let window = &s[win_start..start];
    let el = regex::escape(l_name);
    let mut pats = vec![
        format!(r"[ \t]*{el}\._version\+\+;\n"),
        format!(r"[ \t]*{el}\._version = {el}\._version \+ 1;\n"),
    ];
    for n in names {
        pats.push(format!(
            r"(?m)^[ \t]*[\w.<>\[\], ()]+ {} = {el}\.(?:_items|_size|Count);\n",
            regex::escape(n)
        ));
    }
    let mut new = window.to_string();
    for p in pats {
        let re = Regex::new(&p).unwrap();
        new = re.replace(&new, "").into_owned();
    }
    for n in names {
        let assigned = Regex::new(&format!(r"\b{} = ", regex::escape(n))).unwrap();
        if !assigned.is_match(&new) {
            let guard = Regex::new(&format!(r"(?m)^[ \t]*if \({} != null\)\n", regex::escape(n)))
                .unwrap();
            new = guard.replace_all(&new, "").into_owned();
        }
    }
    format!("{}{new}{}", &s[..win_start], &s[start..])
}

pub fn run(tree: &mut SourceTree, _ctx: &NativeCtx<'_>) -> Result<(i32, String)> {
    let results = tree.par_transform_cs(|_, orig| {
        if !orig.contains("AddWithResize") {
            return (None, (0usize, 0usize, 0usize, 0usize, 0usize));
        }
        let mut s = orig.to_string();
        let mut typed = 0usize;
        let mut opaque = 0usize;
        let mut general = 0usize;
        let mut manual = 0usize;

        while let Ok(Some(caps)) = TYPED.captures(&s) {
            let m0 = caps.get(0).unwrap();
            let ms = m0.start();
            let me = m0.end();
            let l_name = caps.name("L").unwrap().as_str().to_string();
            let v_val = caps.name("v").unwrap().as_str().to_string();
            let items = caps.name("items").unwrap().as_str().to_string();
            let c_name = caps.name("c").unwrap().as_str().to_string();
            let rep = format!("{l_name}.Add({v_val});");
            let end = scope_end(&s, me);
            let rest = &s[me..end];
            let mut names = Vec::new();
            for n in [items, c_name] {
                let re = Regex::new(&format!(r"\b{}\b", regex::escape(&n))).unwrap();
                if !re.is_match(rest) {
                    names.push(n);
                }
            }
            s.replace_range(ms..me, &rep);
            s = drop_helpers(&s, ms, &l_name, &names);
            typed += 1;
        }

        let s_op = OPAQUE
            .replace_all(&s, |caps: &regex::Captures| {
                opaque += 1;
                format!("{}.Add({});", caps["L"].trim(), &caps["v"])
            })
            .into_owned();
        s = s_op;

        let mut pos = 0usize;
        while pos <= s.len() {
            let Some(m) = GEN_IF.captures_at(&s, pos) else {
                break;
            };
            let m0 = m.get(0).unwrap();
            let ms = m0.start();
            let me = m0.end();
            pos = me;
            let items = m["items"].to_string();
            let c_name = m["c"].to_string();
            let then_open = me - 1;
            let Ok(then_end) = block_end(&s, then_open) else {
                continue;
            };
            let after = &s[then_end..];
            let Some(em) = ELSE_OPEN.find(after) else {
                continue;
            };
            let else_open = then_end + em.end() - 1;
            let Ok(else_end) = block_end(&s, else_open) else {
                continue;
            };
            let then_stmts: Vec<&str> = s[then_open + 1..then_end - 1]
                .split(';')
                .map(str::trim)
                .filter(|x| !x.is_empty())
                .collect();
            let size_re =
                Regex::new(&format!(r"^([\w.]+)\._size = {} \+ 1$", regex::escape(&c_name)))
                    .unwrap();
            let lm = then_stmts.first().and_then(|st| size_re.captures(st));
            let elem_re = Regex::new(&format!(
                r"^{}\[{}\]",
                regex::escape(&items),
                regex::escape(&c_name)
            ))
            .unwrap();
            let Some(lm) = lm else {
                manual += 1;
                continue;
            };
            if !then_stmts[1..].iter().all(|x| elem_re.is_match(x)) {
                manual += 1;
                continue;
            }
            let l_name = lm[1].to_string();
            let else_body = &s[else_open + 1..else_end - 1];
            let add_needle = format!("{l_name}.AddWithResize(");
            if !else_body.contains(&add_needle) || else_body.matches("AddWithResize").count() != 1 {
                manual += 1;
                continue;
            }
            let ind_start = s[..ms].rfind('\n').map_or(0, |i| i + 1);
            let ind = s[ind_start..ms].to_string();
            let mut lines: Vec<String> = else_body
                .trim()
                .split('\n')
                .map(|x| x.trim().to_string())
                .filter(|x| !x.is_empty())
                .collect();
            if lines.len() == 2 {
                if let Some(dm) = DECL_TMP.captures(&lines[0]) {
                    let expected = format!("{l_name}.AddWithResize({});", &dm[1]);
                    if lines[1] == expected {
                        let expr = dm[2].to_string();
                        lines = vec![format!("{l_name}.Add({expr});")];
                    }
                }
            }
            let rep = lines
                .join(&format!("\n{ind}"))
                .replace(&add_needle, &format!("{l_name}.Add("));
            let rest = &s[else_end..scope_end(&s, else_end)];
            let mut names = Vec::new();
            for n in [items, c_name] {
                let re = Regex::new(&format!(r"\b{}\b", regex::escape(&n))).unwrap();
                if !re.is_match(rest) {
                    names.push(n);
                }
            }
            s.replace_range(ms..else_end, &rep);
            s = drop_helpers(&s, ms, &l_name, &names);
            general += 1;
            pos = ms;
        }

        let typed_left = s.matches("AddWithResize").count();
        let changed = (s != orig).then_some(s);
        (changed, (typed, opaque, general, manual, typed_left))
    });

    let (mut t, mut o, mut g, mut m, mut l) = (0, 0, 0, 0, 0);
    for (_, (ti, oi, gi, mi, li)) in results {
        t += ti;
        o += oi;
        g += gi;
        m += mi;
        l += li;
    }
    Ok((
        0,
        format!("009: {{'typed': {t}, 'opaque': {o}, 'general': {g}, 'manual': {m}, 'typed_left': {l}}}\n"),
    ))
}
