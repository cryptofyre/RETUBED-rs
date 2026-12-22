use crate::lib_helpers::{block_end, remove_type, replace_method};
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Context, Result};
use regex::Regex;

const N: &str = "540";
const TAG: &str = "// REPAIRED (port/REPAIRS.md #540)";
const P: &str = "Footlong/Footlong/ResourcePooper.cs";

fn state_machine(s: &str, name: &str) -> Result<(String, String, String)> {
    let re = Regex::new(&format!(
        r"private struct (CG_{name}_d__\d+) : IAsyncStateMachine"
    ))?;
    let matches: Vec<_> = re.captures_iter(s).collect();
    if matches.len() != 1 {
        bail!("{N}: {name} state machine x{}", matches.len());
    }
    let m = matches[0].get(0).unwrap();
    let sm = matches[0].get(1).unwrap().as_str().to_string();
    let decl = m.as_str().to_string();
    let a = s[m.end()..]
        .find('{')
        .map(|d| m.end() + d)
        .with_context(|| format!("{N}: {name} state machine missing opening brace"))?;
    let attr = format!("[AsyncStateMachine(typeof({sm}))]");
    if s.matches(&attr).count() != 1 {
        bail!("{N}: {name} kick-off attribute not found exactly once");
    }
    let end = block_end(s, a)?;
    Ok((decl, sm, s[a..end].to_string()))
}

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let Some(orig) = tree.get(P) else {
        return Ok((0, format!("{N}: Footlong not in this tree - nothing to do")));
    };
    let mut s = orig.to_string();
    if s.contains(TAG) {
        return Ok((0, format!("{N}: already applied")));
    }

    let (dp_decl, dp_sm, dp) = state_machine(&s, "DoPooping")?;
    let re_busy_true = Regex::new(r"\b\w+\.IsPooping = true;")?;
    let re_guard = Regex::new(r"if \(\(bool\)\w+\._vendOS && \(bool\)\w+\._vendOS\.Vendo\)")?;
    let re_busy_false = Regex::new(r"\b\w+\.IsPooping = false;")?;

    let sets_busy = re_busy_true.is_match(&dp);
    let guard = re_guard.is_match(&dp);
    if !re_busy_false.is_match(&dp) {
        bail!("{N}: DoPooping: no finally clearing IsPooping");
    }

    let head = if sets_busy && !guard {
        format!(
            "\t\t\t{TAG}: re-lifted from <DoPooping>d__42.MoveNext (0x4E099BC); try regions from its LSDA\n\t\t\tIsPooping = true;"
        )
    } else if guard && !sets_busy {
        format!(
            "\t\t\t{TAG}: re-lifted from <DoPooping>d__42.MoveNext (v200596 0x4E12730); try regions from its LSDA\n\t\t\tif (!_vendOS || !_vendOS.Vendo)\n\t\t\t{{\n\t\t\t\treturn;\n\t\t\t}}"
        )
    } else {
        bail!(
            "{N}: DoPooping: unknown shape (sets IsPooping {sets_busy}, tests _vendOS / Vendo {guard})"
        );
    };

    let new_dp = format!(
        "\t\tprivate async Awaitable DoPooping(Currencies? limitCurrencies)
\t\t{{
{head}
\t\t\twhile (!_vendOS.Vendo.IsSpawnShelfFullyExtended)
\t\t\t{{
\t\t\t\t_vendOS.Vendo.shouldSpawnShelfExtend.Set(1f);
\t\t\t\tawait Awaitable.NextFrameAsync();
\t\t\t}}
\t\t\tif (_gridNeedsReset)
\t\t\t{{
\t\t\t\tResetGrid();
\t\t\t\t_gridNeedsReset = false;
\t\t\t}}
\t\t\tCancellationToken cancelToken = destroyCancellationToken;
\t\t\ttry
\t\t\t{{
\t\t\t\tCurrencies currentCurrencies = _vendOS.GetCurrency();
\t\t\t\tif (!await PoopResourceType(_meatConfig, currentCurrencies.Meat, limitCurrencies.HasValue ? new int?(limitCurrencies.GetValueOrDefault().Meat) : null, (int amount) => new Currencies
\t\t\t\t{{
\t\t\t\t\tMeat = amount,
\t\t\t\t\tMetal = 0,
\t\t\t\t\tMustard = 0,
\t\t\t\t\tMoney = 0
\t\t\t\t}}, cancelToken) || !await PoopResourceType(_metalConfig, currentCurrencies.Metal, limitCurrencies.HasValue ? new int?(limitCurrencies.GetValueOrDefault().Metal) : null, (int amount) => new Currencies
\t\t\t\t{{
\t\t\t\t\tMeat = 0,
\t\t\t\t\tMetal = amount,
\t\t\t\t\tMustard = 0,
\t\t\t\t\tMoney = 0
\t\t\t\t}}, cancelToken) || !await PoopResourceType(_mustardConfig, currentCurrencies.Mustard, limitCurrencies.HasValue ? new int?(limitCurrencies.GetValueOrDefault().Mustard) : null, (int amount) => new Currencies
\t\t\t\t{{
\t\t\t\t\tMeat = 0,
\t\t\t\t\tMetal = 0,
\t\t\t\t\tMustard = amount,
\t\t\t\t\tMoney = 0
\t\t\t\t}}, cancelToken))
\t\t\t\t{{
\t\t\t\t\tOnCannotPoop?.Invoke();
\t\t\t\t}}
\t\t\t}}
\t\t\tcatch (OperationCanceledException)
\t\t\t{{
\t\t\t\tUnityEngine.Debug.Log(\"Resource pooper destroyed - cancelling poop.\");
\t\t\t}}
\t\t\tfinally
\t\t\t{{
\t\t\t\tIsPooping = false;
\t\t\t}}
\t\t}}
"
    );

    let (pr_decl, pr_sm, pr) = state_machine(&s, "PoopResources")?;
    let re_pr_new = Regex::new(r"if \(\w+\.IsPooping \|\| \w+\._poopTask != null\)")?;
    let pr_new = re_pr_new.is_match(&pr);
    let pr_replacement = if pr_new {
        let re_pr_clear = Regex::new(r"\w+\._poopTask = null;\s*\w+\.IsPooping = false;")?;
        let re_pr_start = Regex::new(
            r"\w+\.IsPooping = true;\s*Currencies\? \w+ = targetCurrencies;\s*\w+\._poopTask = \w+\.DoPooping\(\w+\);",
        )?;
        if !(pr.contains("exception handling not reconstructed")
            && re_pr_clear.is_match(&pr)
            && re_pr_start.is_match(&pr))
        {
            bail!(
                "{N}: PoopResources: the _poopTask / IsPooping shape is not the one this repair was derived from"
            );
        }
        Some(format!(
            "\t\tpublic async Awaitable PoopResources(Currencies? targetCurrencies = null)
\t\t{{
\t\t\t{TAG}: re-lifted from <PoopResources>d__40.MoveNext (v200596 0x4E13904); its finally runs on the exception path too
\t\t\tif (IsPooping || _poopTask != null)
\t\t\t{{
\t\t\t\treturn;
\t\t\t}}
\t\t\tIsPooping = true;
\t\t\t_poopTask = DoPooping(targetCurrencies);
\t\t\ttry
\t\t\t{{
\t\t\t\tawait _poopTask;
\t\t\t}}
\t\t\tfinally
\t\t\t{{
\t\t\t\t_poopTask = null;
\t\t\t\tIsPooping = false;
\t\t\t}}
\t\t}}
"
        ))
    } else if pr.contains("exception handling not reconstructed") {
        bail!("{N}: PoopResources lost its exception handling but has an unknown shape");
    } else {
        None
    };

    s = remove_type(&s, &dp_decl)?;
    s = replace_method(
        &s,
        r"private Awaitable DoPooping\(Currencies\? limitCurrencies\)",
        &new_dp,
    )
    .with_context(|| format!("{N}: DoPooping kick-off"))?;
    if s.contains(&dp_sm) {
        bail!("{N}: DoPooping state machine still referenced");
    }

    let mut what =
        "ResourcePooper.DoPooping re-lifted (finally clears IsPooping; canceled withdraw logs and ends)"
            .to_string();
    if let Some(pr_new_text) = pr_replacement {
        s = remove_type(&s, &pr_decl)?;
        s = replace_method(
            &s,
            r"public Awaitable PoopResources\(Currencies\? targetCurrencies = null\)",
            &pr_new_text,
        )
        .with_context(|| format!("{N}: PoopResources kick-off"))?;
        if s.contains(&pr_sm) {
            bail!("{N}: PoopResources state machine still referenced");
        }
        what.push_str(
            "; PoopResources re-lifted (its finally clears _poopTask / IsPooping after a failed withdraw too)",
        );
    }

    tree.set(P.to_string(), s);
    Ok((0, format!("{N}: {what}")))
}
