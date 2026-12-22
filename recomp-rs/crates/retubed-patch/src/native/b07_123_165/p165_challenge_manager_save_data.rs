use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Context, Result};
use fancy_regex::Captures;

const P: &str = "Footlong/Challenge_Manager.cs";
const TAG: &str = "// REPAIRED (port/REPAIRS.md #165)";
const LAST: &str = r#"__Rewind\.Opaque<long>\("__load8\(__address\(\(__address\(__reference_arithmetic\(\(t(\d+) \+ \(\(\(conv\.u8\(t\1\.Length\) << 32\) \+ -4294967296L\) >> 29\)\)\)\) \+ 32L\)\)\)"\)"#;

fn sub_count<F>(s: &str, pattern: &str, what: &str, expected: usize, mut repl: F) -> Result<String>
where
    F: FnMut(&Captures<'_>) -> String,
{
    let re = crate::lib_helpers::compile_fancy(pattern)?;
    let mut count = 0usize;
    let out = re
        .replace_all(s, |caps: &Captures<'_>| {
            count += 1;
            repl(caps)
        })
        .into_owned();
    if count != expected {
        bail!("165: {what}: {count} matches, expected {expected}");
    }
    Ok(out)
}

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    if !tree.exists(P) {
        return Ok((0, "165: Footlong not in tree".to_string()));
    }
    let s = tree
        .get(P)
        .with_context(|| format!("165: missing {P}"))?
        .to_string();
    if s.contains(TAG) {
        return Ok((0, "165: already applied".to_string()));
    }

    // LoadDefinitions
    let s = sub_count(
        &s,
        r#"(\t+)long bits = __Rewind\.Opaque<long>\("__load8\(\(t21 \+ 40L\)\)"\);\n(\t+)LocalizedString id = challengeDefinition\.id;\n\t+__Rewind\.Reference<Dictionary<string, int>>\(bits\)\.TryGetValue\(id, out value\);"#,
        "LoadDefinitions Scores",
        1,
        |caps| {
            format!(
                "{}Dictionary<string, int> scores = num10_obj.Scores; {TAG}: ldr x23, [x21, #0x28]\n\
                 {}LocalizedString id = challengeDefinition.id;\n\
                 {}scores.TryGetValue(id, out value);",
                &caps[1], &caps[2], &caps[2]
            )
        },
    )?;

    // LoadChallenge(ChallengeDefinition)
    let s = sub_count(
        &s,
        r#"__Rewind\.Opaque<Dictionary<string, int>>\("__load8\(\(t27 \+ 40L\)\)"\)\.TryGetValue\(challenge\.id\.mTerm, out value\);"#,
        "LoadChallenge Scores",
        1,
        |_| format!("num10_obj.Scores.TryGetValue(challenge.id.mTerm, out value); {TAG}: ldr x0, [x0, #0x28]"),
    )?;

    // GetChallengeScore: the key (last element of the split id) and the lookup
    let pat_gcs_key = format!(r"long bits = {LAST};\n(\t+)string key;");
    let s = sub_count(&s, &pat_gcs_key, "GetChallengeScore key", 1, |caps| {
        format!(
            "string last = array[array.Length - 1]; {TAG}: the split id's last element\n{}string key;",
            &caps[2]
        )
    })?;
    let s = sub_count(
        &s,
        r"string text = __Rewind\.Reference<string>\(bits\) \+ num3;",
        "GetChallengeScore ipsec key",
        1,
        |_| "string text = last + num3;".to_string(),
    )?;
    let s = sub_count(
        &s,
        r"key = __Rewind\.Reference<string>\(bits\);",
        "GetChallengeScore key uses",
        2,
        |_| "key = last;".to_string(),
    )?;
    let s = sub_count(
        &s,
        r#"return \(\(IReadOnlyDictionary<string, int>\)__Rewind\.Opaque<object>\("__load8\(\(t18 \+ 40L\)\)"\)\)\.GetValueOrDefault\(key, 0\);"#,
        "GetChallengeScore lookup",
        1,
        |_| format!("return ((IReadOnlyDictionary<string, int>)num12_obj.Scores).GetValueOrDefault(key, 0); {TAG}: ldr x0, [x0, #0x28]"),
    )?;

    // ClearProgress
    let s = sub_count(
        &s,
        r#"__Rewind\.Opaque<Dictionary<string, int>>\("__load8\(\(t13 \+ 40L\)\)"\)\.Clear\(\);\n(\t+)__Rewind\.Opaque<Dictionary<string, int>>\("__load8\(\(t13 \+ 48L\)\)"\)\.Clear\(\);"#,
        "ClearProgress Scores/Medals",
        1,
        |caps| {
            format!(
                "bits_obj.Scores.Clear(); {TAG}: +0x28\n{}bits_obj.Medals.Clear(); {TAG}: +0x30",
                &caps[1]
            )
        },
    )?;

    // IsChallengeComplete
    let pat_icc_key = format!(r"long bits = {LAST};\n(\t+)LocalizedString localizedString = challengeDefinitionID;");
    let s = sub_count(&s, &pat_icc_key, "IsChallengeComplete key", 1, |caps| {
        format!(
            "string last = array[array.Length - 1]; {TAG}: the split id's last element\n{}LocalizedString localizedString = challengeDefinitionID;",
            &caps[2]
        )
    })?;
    let s = sub_count(
        &s,
        r#"__Rewind\.Opaque<Dictionary<string, int>>\("__load8\(\(t16 \+ 40L\)\)"\)\.TryGetValue\(__Rewind\.Reference<string>\(bits\), out value\);"#,
        "IsChallengeComplete lookup 1",
        1,
        |_| format!("num11_obj.Scores.TryGetValue(last, out value); {TAG}: ldr x0, [x20, #0x28]"),
    )?;
    let s = sub_count(
        &s,
        r#"long bits2 = __Rewind\.Opaque<long>\("__load8\(\(t16 \+ 40L\)\)"\);\n(\t+)__Rewind\.Reference<Dictionary<string, int>>\(bits2\)\.TryGetValue\(__Rewind\.Reference<string>\(bits\) \+ "0", out value\);"#,
        "IsChallengeComplete lookup 0",
        1,
        |_| format!("num11_obj.Scores.TryGetValue(last + \"0\", out value); {TAG}: Scores re-read"),
    )?;
    let s = sub_count(
        &s,
        r#"long bits3 = __Rewind\.Opaque<long>\("__load8\(\(t16 \+ 40L\)\)"\);\n(\t+)__Rewind\.Reference<Dictionary<string, int>>\(bits3\)\.TryGetValue\(__Rewind\.Reference<string>\(bits\) \+ "1", out value\);"#,
        "IsChallengeComplete lookup 1b",
        1,
        |_| format!("num11_obj.Scores.TryGetValue(last + \"1\", out value); {TAG}: Scores re-read"),
    )?;

    tree.set(P, s);
    Ok((
        0,
        "165: Challenge_Manager LoadDefinitions / LoadChallenge / GetChallengeScore / ClearProgress / IsChallengeComplete (Scores +0x28, Medals +0x30, split key)".to_string(),
    ))
}
