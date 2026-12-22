use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Result};
use regex::Regex;
use std::collections::BTreeSet;

const N: &str = "563";
const P: &str = "Footlong/Footlong/ScopeMagnificationWheel.cs";
const TAG: &str = "// REPAIRED (port/REPAIRS.md #563)";
const W: &str = r"[A-Za-z_]\w*";
const F2I: &str = r"BitConverter\.SingleToInt32Bits";
const I2F: &str = r"BitConverter\.Int32BitsToSingle";

fn one_re<'a>(s: &'a str, pat: &str, what: &str) -> Result<regex::Captures<'a>> {
    let re = Regex::new(pat)?;
    let ms: Vec<_> = re.captures_iter(s).collect();
    if ms.len() != 1 {
        bail!("{N}: {what}: expected one, found {}", ms.len());
    }
    Ok(ms.into_iter().next().unwrap())
}

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let Some(orig) = tree.get(P) else {
        return Ok((0, format!("{N}: ScopeMagnificationWheel not in this tree - skipped")));
    };
    if orig.contains(TAG) {
        return Ok((0, format!("{N}: already applied")));
    }

    let note_cap = one_re(
        orig,
        r#"(?m)^[ \t]*__Rewind\.Note\("1 part\(s\) of this method were not recovered: lift: 0x[0-9A-F]+ Vector: instruction not modelled \(0x2E22ECE2\)"\);[ \t]*\n"#,
        "the facge gap note",
    )?;
    let note_m = note_cap.get(0).unwrap();

    let v2_re = Regex::new(&format!(
        r"(?m)^(?P<i>[ \t]*)float (?P<fallback>{W}) = (?P<center>{W}) \+ {I2F}\(\({F2I}\((?P<abs>{W})\) & (?P<mask>{W})\) \| \({F2I}\((?P<neg>{W})\) & ~(?P<mask2>{W})\)\);[ \t]*\n"
    ))?;
    let v2_matches: Vec<_> = v2_re
        .captures_iter(orig)
        .filter(|c| c.name("mask").unwrap().as_str() == c.name("mask2").unwrap().as_str())
        .collect();
    if v2_matches.len() != 1 {
        bail!(
            "{N}: the deadzone center fallback: expected one, found {}",
            v2_matches.len()
        );
    }
    let v2_cap = &v2_matches[0];
    let v2_m = v2_cap.get(0).unwrap();
    let v2_fallback = v2_cap.name("fallback").unwrap().as_str();
    let v2_center = v2_cap.name("center").unwrap().as_str();
    let v2_abs = v2_cap.name("abs").unwrap().as_str();

    let re_rest = Regex::new(&format!(
        r"\A(?P<i>[ \t]*)int (?P<rest>{W}) = \(int\)\((?P<body>[^\n]*)\);[ \t]*\n"
    ))?;
    let Some(rest_cap) = re_rest.captures(&orig[v2_m.end()..]) else {
        bail!("{N}: the step past the deadzone (int select) does not follow the center fallback");
    };
    let rest_m = rest_cap.get(0).unwrap();
    let rest_end = v2_m.end() + rest_m.end();
    let rest_ind = rest_cap.name("i").unwrap().as_str();
    let rest_name = rest_cap.name("rest").unwrap().as_str();
    let rest_body = rest_cap.name("body").unwrap().as_str();

    let re_masks = Regex::new(&format!(
        r"& ~\(\(uint\){F2I}\(({W})\) \| \(\(ulong\)\(uint\){F2I}\(({W})\) << 32\)\)"
    ))?;
    let masks: Vec<(String, String)> = re_masks
        .captures_iter(rest_body)
        .map(|c| (c[1].to_string(), c[2].to_string()))
        .collect();
    let uniq: BTreeSet<(&str, &str)> = masks
        .iter()
        .map(|(a, b)| (a.as_str(), b.as_str()))
        .collect();
    if uniq.len() != 1 {
        bail!("{N}: the step select is not masked by the bits of two locals ({masks:?})");
    }
    let &(d19, d20) = uniq.iter().next().unwrap();

    let re_cen = Regex::new(&format!(
        r"\A(?P<i>[ \t]*)float (?P<newc>{W}) = {I2F}\(\({F2I}\({}\) & ~{F2I}\({}\)\) \| \({F2I}\((?P<target>{W})\) & {F2I}\({}\)\)\) \+ {I2F}\({}\);[ \t]*\n",
        regex::escape(v2_fallback),
        regex::escape(d19),
        regex::escape(d19),
        regex::escape(rest_name)
    ))?;
    let Some(cen_cap) = re_cen.captures(&orig[rest_end..]) else {
        bail!("{N}: the new deadzone center (float select) does not follow the step select");
    };
    let cen_m = cen_cap.get(0).unwrap();
    let cen_end = rest_end + cen_m.end();
    let cen_ind = cen_cap.name("i").unwrap().as_str();
    let cen_newc = cen_cap.name("newc").unwrap().as_str();
    let target = cen_cap.name("target").unwrap().as_str();

    let before = &orig[..v2_m.start()];
    let _ = one_re(
        before,
        &format!(
            r"(?m)^[ \t]*float {} = {} - {};",
            regex::escape(d19),
            regex::escape(target),
            regex::escape(v2_center)
        ),
        "target - center",
    )?;
    let step_cap = one_re(
        before,
        &format!(r"(?m)^[ \t]*float {} = 0f - ({W});", regex::escape(d20)),
        "0 - step",
    )?;
    let step = step_cap.get(1).unwrap().as_str();
    let _ = one_re(
        before,
        &format!(
            r"(?m)^[ \t]*float {} = System\.Math\.Abs\({}\);",
            regex::escape(v2_abs),
            regex::escape(step)
        ),
        "|step|",
    )?;
    let dist_cap = one_re(
        before,
        &format!(
            r"(?m)^[ \t]*float ({W}) = System\.Math\.Abs\({} - {}\);",
            regex::escape(v2_center),
            regex::escape(target)
        ),
        "|center - target|",
    )?;
    let dist = dist_cap.get(1).unwrap().as_str();

    let f2i_lit = "BitConverter.SingleToInt32Bits";
    let i2f_lit = "BitConverter.Int32BitsToSingle";
    let new_rest = format!(
        "{rest_ind}int {rest_name} = {f2i_lit}(({dist} >= {v2_abs}) ? 0f : ({step} + ((0f <= {d20}) ? {dist} : (0f - {dist})))); {TAG}: facge 0x2E22ECE2 lane 1, |center - target| >= |step| -> 0, else MoveTowards(step, 0, |center - target|)\n"
    );
    let new_cen = format!(
        "{cen_ind}float {cen_newc} = (({v2_abs} >= System.Math.Abs({d19})) ? {target} : {v2_fallback}) + {i2f_lit}({rest_name}); {TAG}: facge lane 0, |step| >= |target - center| -> target, else the center moved by |step| (MoveTowards); faddp adds the rest\n"
    );

    if note_m.end() > v2_m.end() {
        bail!("{N}: unexpected gap note position relative to deadzone selects");
    }
    let s = format!(
        "{}{}{}{}{}",
        &orig[..note_m.start()],
        &orig[note_m.end()..v2_m.end()],
        new_rest,
        new_cen,
        &orig[cen_end..]
    );
    tree.set(P.to_string(), s);
    Ok((
        0,
        format!("{N}: ScopeMagnificationWheel.Update deadzone selects (facge) repaired, gap note dropped"),
    ))
}
