use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::Result;
use fancy_regex::Regex as FancyRegex;
use std::sync::LazyLock;

static PAT: LazyLock<FancyRegex> = LazyLock::new(|| {
    crate::lib_helpers::compile_fancy(
        r"(?m)^(?<ind>[ \t]*)ref (?<T>[\w.<>\[\], ]+?) (?<v>\w+) = ref __Rewind\.Unset<\k<T>>\.Value;",
    )
    .unwrap()
});

pub fn run(tree: &mut SourceTree, _ctx: &NativeCtx<'_>) -> Result<(i32, String)> {
    let results = tree.par_transform_cs(|_, orig| {
        if !orig.contains("__Rewind.Unset<") {
            return (None, 0usize);
        }
        let mut k = 0usize;
        let out = PAT
            .replace_all(orig, |m: &fancy_regex::Captures| {
                k += 1;
                let ind = m.name("ind").unwrap().as_str();
                let t = m.name("T").unwrap().as_str();
                let v = m.name("v").unwrap().as_str();
                format!(
                    "{ind}{t} {v}__unset = default;\n{ind}ref {t} {v} = ref {v}__unset; // REPAIRED (port/REPAIRS.md #040)"
                )
            })
            .into_owned();
        let changed = (k > 0).then_some(out);
        (changed, k)
    });

    let n: usize = results.into_iter().map(|(_, k)| k).sum();
    Ok((0, format!("040: ref locals re-scoped {n}\n")))
}
