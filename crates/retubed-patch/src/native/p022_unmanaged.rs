use super::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::Result;
use regex::Regex;
use std::sync::LazyLock;

const NEEDS: &str = r"(?:NativeList|NativeQueue|NativeHashMap|NativeHashSet|NativeParallelHashMap|NativeParallelMultiHashMap|NativeParallelHashSet|NativeStream|NativeReference|NativeRingQueue|UnsafeList|UnsafeQueue|UnsafeHashMap|UnsafeHashSet|UnsafeParallelHashMap|UnsafeParallelMultiHashMap|UnsafePtrList|FixedList\w*)";

static SIG: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?m)^[ \t]*[^\n;{}]*\([^\n]*\)[^\n]*\bwhere [^\n]*$|^[ \t]*[^\n;{}(]*\b(?:struct|class)\s+\w+<[^\n]*\bwhere [^\n]*$",
    )
    .unwrap()
});
static WHERE_STRUCT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"where (\w+) : struct\b").unwrap());

pub fn run(tree: &mut SourceTree, _ctx: &NativeCtx<'_>) -> Result<(i32, String)> {
    let results = tree.par_transform_cs(|_rel, s| {
        if !s.contains("where ") || !s.contains(": struct") {
            return (None, 0usize);
        }
        let mut out = String::new();
        let mut last = 0usize;
        let mut count = 0usize;
        let mut changed_file = false;

        for m in SIG.find_iter(s) {
            let line = m.as_str();
            let mut line_changed = 0usize;
            let fixed = if line.contains(": struct") {
                WHERE_STRUCT
                    .replace_all(line, |c: &regex::Captures<'_>| {
                        let t = &c[1];
                        let esc = regex::escape(t);
                        let p1 = format!(r"{NEEDS}<(?:[^<>]*,\s*)?{esc}\b");
                        let p2 = format!(r"\b{esc}\*");
                        let hit = Regex::new(&p1).unwrap().is_match(line)
                            || Regex::new(&p2).unwrap().is_match(line);
                        if hit {
                            line_changed += 1;
                            format!("where {t} : unmanaged")
                        } else {
                            c[0].to_string()
                        }
                    })
                    .into_owned()
            } else {
                line.to_string()
            };

            if line_changed > 0 {
                out.push_str(&s[last..m.start()]);
                out.push_str(&fixed);
                last = m.end();
                count += line_changed;
                changed_file = true;
            }
        }

        if changed_file {
            out.push_str(&s[last..]);
            (Some(out), count)
        } else {
            (None, 0)
        }
    });

    let total: usize = results.iter().map(|(_, c)| *c).sum();
    Ok((0, format!("022: struct -> unmanaged constraints {total}\n")))
}
