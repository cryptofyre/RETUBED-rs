use crate::lib_helpers::block_end;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::Result;
use fancy_regex::Regex as FancyRegex;
use regex::Regex;
use std::sync::LazyLock;

static CALL: LazyLock<FancyRegex> = LazyLock::new(|| {
    crate::lib_helpers::compile_fancy(
        r#"(?:\(\(([A-Za-z_][A-Za-z0-9_.]*)\)null\)|__Rewind\.Opaque<([A-Za-z_][A-Za-z0-9_.]*)>\("__klass\(\)"\))\.(?=[A-Za-z_])"#,
    )
    .unwrap()
});
static TYPE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?m)^[ \t]*(?:\[[^\n]*\]\s*)*(?:(?:public|private|protected|internal|static|sealed|abstract|partial|readonly|unsafe|ref|new)\s+)*(?:class|struct|record)\s+(\w+)[^\n{;]*\n[ \t]*\{",
    )
    .unwrap()
});
static MEMBER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?m)^[ \t]*(?:(?:public|private|protected|internal|static|override|virtual|abstract|sealed|unsafe|async|extern|new|readonly)\s+)+[^\n;=]*\([^\n;]*\)\s*(?:where [^\n]*)?\n[ \t]*\{",
    )
    .unwrap()
});

pub fn run(tree: &mut SourceTree, _ctx: &NativeCtx<'_>) -> Result<(i32, String)> {
    let results = tree.par_transform_cs(|_rel, s| {
        if !s.contains(")null).") && !s.contains("(\"__klass()\").") {
            return (None, (0usize, 0usize, 0usize, 0usize));
        }
        let mut spans = Vec::new();
        for m in TYPE.captures_iter(s) {
            let full = m.get(0).unwrap();
            if let Ok(en) = block_end(s, full.end() - 1) {
                spans.push((full.start(), en, m[1].to_string()));
            }
        }

        let mut out = String::new();
        let mut last = 0usize;
        let mut pos = 0usize;
        let mut n_this = 0usize;
        let mut n_cg = 0usize;
        let mut n_left = 0usize;
        let mut changed = false;

        while let Ok(Some(m)) = CALL.captures_from_pos(s, pos) {
            let full = m.get(0).unwrap();
            let raw_cls = m
                .get(1)
                .or_else(|| m.get(2))
                .map(|g| g.as_str())
                .unwrap_or("");
            let cls = raw_cls.rsplit('.').next().unwrap_or(raw_cls);
            let inner = spans
                .iter()
                .filter(|sp| sp.0 < full.start() && full.start() < sp.1)
                .max_by_key(|sp| sp.0);
            let mut rep: Option<&'static str> = None;
            if let Some((st, en, name)) = inner {
                let body = &s[*st..*en];
                let member_sig = MEMBER
                    .find_iter(&s[*st..full.start()])
                    .last()
                    .map(|mm| mm.as_str())
                    .unwrap_or("");
                let prefix = format!(" {} ", member_sig.split('(').next().unwrap_or(""));
                if name == cls && !prefix.contains(" static ") {
                    rep = Some("this.");
                } else if name != cls {
                    let cg_re = Regex::new(&format!(
                        r"\b(?:public|internal|private)\s+{}\s+CG__4__this\s*;",
                        regex::escape(cls)
                    ))
                    .unwrap();
                    if cg_re.is_match(body) {
                        rep = Some("CG__4__this.");
                    }
                }
            }
            if let Some(r) = rep {
                out.push_str(&s[last..full.start()]);
                out.push_str(r);
                last = full.end();
                changed = true;
                if r == "this." {
                    n_this += 1;
                } else {
                    n_cg += 1;
                }
            } else {
                n_left += 1;
            }
            pos = full.end();
        }

        if changed {
            out.push_str(&s[last..]);
            (Some(out), (n_this, n_cg, n_left, 1usize))
        } else {
            (None, (n_this, n_cg, n_left, 0usize))
        }
    });

    let mut tot_this = 0usize;
    let mut tot_cg = 0usize;
    let mut tot_left = 0usize;
    let mut files = 0usize;
    for (_, (t, c, l, f)) in results {
        tot_this += t;
        tot_cg += c;
        tot_left += l;
        files += f;
    }

    Ok((
        0,
        format!(
            "075: null-receiver self calls {{'this': {tot_this}, 'CG__4__this': {tot_cg}, 'left': {tot_left}}} in {files} files\n"
        ),
    ))
}
