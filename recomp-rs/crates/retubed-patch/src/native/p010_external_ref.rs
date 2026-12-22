use super::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::Result;
use fancy_regex::Regex as FancyRegex;
use regex::Regex;
use std::sync::LazyLock;

static COPY: LazyLock<FancyRegex> = LazyLock::new(|| {
    crate::lib_helpers::compile_fancy(
        r"(?m)^(?P<ind>[ \t]*)(?:(?P<decl>ExternalReference(?:<[\w.]+>)?) )?(?P<v>\w+) = new ExternalReference(?:<[\w.]+>)?\((?P<x>[\w.\[\]]+)\.RefId, (?P=x)\._moduleName, (?P=x)\._objectPath, (?:\(\w+\))?(?P=x)\._cachedAsset\);\n",
    )
    .unwrap()
});
static INLINE: LazyLock<FancyRegex> = LazyLock::new(|| {
    crate::lib_helpers::compile_fancy(
        r"new ExternalReference(?:<[\w.]+>)?\((?P<x>[\w.\[\]]+)\.RefId, (?P=x)\._moduleName, (?P=x)\._objectPath, (?:\(\w+\))?(?P=x)\._cachedAsset\)",
    )
    .unwrap()
});
static LEFT_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\._(?:cachedAsset|moduleName|objectPath)\b").unwrap());

fn floor_char_boundary(s: &str, mut idx: usize) -> usize {
    if idx >= s.len() {
        return s.len();
    }
    while idx > 0 && !s.is_char_boundary(idx) {
        idx -= 1;
    }
    idx
}

pub fn run(tree: &mut SourceTree, _ctx: &NativeCtx<'_>) -> Result<(i32, String)> {
    let results = tree.par_transform_cs(|_rel, orig| {
        if !orig.contains("._cachedAsset") {
            return (None, (0usize, 0usize, 0usize));
        }
        let mut s = orig.to_string();
        let mut sub_count = 0usize;
        let mut inline_count = 0usize;

        loop {
            let mut changed = false;
            let mut pos = 0usize;
            while let Ok(Some(m)) = COPY.captures_from_pos(&s, pos) {
                let full = m.get(0).unwrap();
                let v = m.name("v").unwrap().as_str();
                let x = m.name("x").unwrap().as_str();
                let rest = &s[full.end()..];
                let assign_re = Regex::new(&format!(r"\b{} = ", regex::escape(v))).unwrap();
                let window = match assign_re.find(rest) {
                    Some(na) => &rest[..na.start()],
                    None => &rest[..floor_char_boundary(rest, 4000)],
                };
                let use_re = crate::lib_helpers::compile_fancy(&format!(
                    r"(?:\(ExternalReference(?:<[\w.]+>)?\))?\b{}\b(?!\s*=[^=])",
                    regex::escape(v)
                ))
                .unwrap();
                let mut uses = Vec::new();
                let mut upos = 0usize;
                while let Ok(Some(um)) = use_re.find_from_pos(window, upos) {
                    uses.push((um.start(), um.end()));
                    upos = um.end().max(upos + 1);
                }
                if uses.len() == 1 {
                    let (us, ue) = uses[0];
                    let a = full.end() + us;
                    let z = full.end() + ue;
                    let ms = full.start();
                    let me = full.end();
                    let x_owned = x.to_string();
                    s.replace_range(a..z, &x_owned);
                    s.replace_range(ms..me, "");
                    sub_count += 1;
                    changed = true;
                    break;
                }
                pos = full.end().max(pos + 1);
            }
            if !changed {
                break;
            }
        }

        let mut out = String::new();
        let mut last = 0usize;
        let mut pos = 0usize;
        let mut inl = 0usize;
        while let Ok(Some(m)) = INLINE.captures_from_pos(&s, pos) {
            let full = m.get(0).unwrap();
            let x = m.name("x").unwrap().as_str();
            out.push_str(&s[last..full.start()]);
            out.push_str(x);
            last = full.end();
            pos = full.end().max(pos + 1);
            inl += 1;
        }
        if inl > 0 {
            out.push_str(&s[last..]);
            s = out;
            inline_count += inl;
        }

        let left = LEFT_RE.find_iter(&s).count();
        if s != orig {
            (Some(s), (sub_count, inline_count, left))
        } else {
            (None, (sub_count, inline_count, left))
        }
    });

    let mut tot_sub = 0usize;
    let mut tot_inl = 0usize;
    let mut tot_left = 0usize;
    for (_, (a, b, c)) in results {
        tot_sub += a;
        tot_inl += b;
        tot_left += c;
    }

    Ok((
        0,
        format!(
            "010: {{'substituted': {tot_sub}, 'inline': {tot_inl}, 'left': {tot_left}}}\n"
        ),
    ))
}
