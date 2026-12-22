use crate::lib_helpers::relift;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::Result;
use regex::Regex;
use std::sync::LazyLock;

const TAG: &str = "REPAIRED (port/REPAIRS.md #038)";

static GET_ENUM: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"return (System\.Collections\.Generic\.IEnumerable<[^\n;]+?>)\.GetEnumerator\(\);")
        .unwrap()
});
static ITER_CLONE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"= new (CG_\w+_d__\d+(?:<[^>\n]*>)?)\(\);(\n[ \t]*\w+\.CG__1__state = 0;)")
        .unwrap()
});

pub fn run(tree: &mut SourceTree, _ctx: &NativeCtx<'_>) -> Result<(i32, String)> {
    let m1 = format!(
        "\t\t// {TAG}: async state machine re-sugared\n\
\t\tpublic async Awaitable WaitForAllPrefabsAsync()\n\
\t\t{{\n\
\t\t\tIContentLoadRequest<GameObject>[] requests = new IContentLoadRequest<GameObject>[12]\n\
\t\t\t{{\n\
\t\t\t\t_loadRequestDirectTiny, _loadRequestDirectSmall, _loadRequestDirectMedium, _loadRequestDirectLarge, _loadRequestDirectHuge, _loadRequestDirectMassive,\n\
\t\t\t\t_loadRequestGrazingTiny, _loadRequestGrazingSmall, _loadRequestGrazingMedium, _loadRequestGrazingLarge, _loadRequestGrazingHuge, _loadRequestGrazingMassive\n\
\t\t\t}};\n\
\t\t\tfor (int i = 0; i < requests.Length; i++)\n\
\t\t\t{{\n\
\t\t\t\tawait requests[i];\n\
\t\t\t}}\n\
\t\t}}"
    );
    let (_, log_a) = relift(
        tree,
        "Footlong.Content.Definitions/Footlong/Content/ProjectileImpactEffectDef.cs",
        "private struct CG_WaitForAllPrefabsAsync_d__53 : IAsyncStateMachine",
        r"public Awaitable WaitForAllPrefabsAsync\(\)",
        &m1,
        "038a",
    )?;

    let m2 = format!(
        "\t\t// {TAG}: async state machine re-sugared; the awaited native call is Awaitable.NextFrameAsync() (inferred)\n\
\t\tpublic static async Awaitable WaitForWarmupAsync()\n\
\t\t{{\n\
\t\t\twhile (!_warmup.IsCompleted)\n\
\t\t\t{{\n\
\t\t\t\tawait Awaitable.NextFrameAsync();\n\
\t\t\t}}\n\
\t\t\t_warmup.Complete();\n\
\t\t}}"
    );
    let (_, log_b) = relift(
        tree,
        "Footlong.Content.Definitions/Footlong/Content/ShaderPrewarmDef.cs",
        "private struct CG_WaitForWarmupAsync_d__4 : IAsyncStateMachine",
        r"public static Awaitable WaitForWarmupAsync\(\)",
        &m2,
        "038b",
    )?;

    let results = tree.par_transform_cs(|_, orig| {
        let mut k1 = 0usize;
        let s1 = GET_ENUM
            .replace_all(orig, |c: &regex::Captures| {
                k1 += 1;
                format!("return (({})this).GetEnumerator();", &c[1])
            })
            .into_owned();
        let mut k2 = 0usize;
        let s2 = ITER_CLONE
            .replace_all(&s1, |c: &regex::Captures| {
                k2 += 1;
                format!("= new {}(0);{}", &c[1], &c[2])
            })
            .into_owned();
        let changed = (s2 != orig).then_some(s2);
        (changed, (k1, k2))
    });

    let (mut n1, mut n2) = (0, 0);
    for (_, (k1, k2)) in results {
        n1 += k1;
        n2 += k2;
    }

    Ok((
        0,
        format!("{log_a}\n{log_b}\n038: non-generic GetEnumerator {n1}, iterator clones {n2}\n"),
    ))
}
