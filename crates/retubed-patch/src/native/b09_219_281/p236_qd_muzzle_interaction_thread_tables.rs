use crate::lib_helpers::block_end;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Result};
use fancy_regex::Captures as FancyCaps;

const P: &str = "Footlong/Footlong/QDMuzzleInteraction.cs";
const TAG: &str = "// REPAIRED (port/REPAIRS.md #236)";
const OPQ: &str = r#"__Rewind\.Opaque<int>\("__load4\("#;
const NOTE: &str = r#"(?m)^\t+__Rewind\.Note\("\d+ part\(s\) of this method were not recovered: load: address without a typed base"\);\n"#;
const LOAD_IDX: &str =
    r#"__Rewind\.Opaque<int>\("__load4\(\(\(conv\.u8\(\(\w+ == \w+\)\) << 2\) \+ (?<t3>\d+)L\)\)"\);\n"#;

fn find_one<'t>(rx: &str, b: &'t str, what: &str) -> Result<FancyCaps<'t>> {
    let re = crate::lib_helpers::compile_fancy(rx)?;
    let mut found = Vec::new();
    let mut pos = 0usize;
    while let Ok(Some(c)) = re.captures_from_pos(b, pos) {
        let m = c.get(0).unwrap();
        let next = m.end().max(pos + 1);
        found.push(c);
        pos = next;
    }
    if found.len() != 1 {
        bail!("236: {what} x{}", found.len());
    }
    Ok(found.pop().unwrap())
}

fn sub1(rx: &str, b: &str, repl: &str, what: &str) -> Result<String> {
    let c = find_one(rx, b, what)?;
    let m = c.get(0).unwrap();
    Ok(format!("{}{}{}", &b[..m.start()], repl, &b[m.end()..]))
}

fn edit_method(
    s: &mut String,
    sig: &str,
    what: &str,
    f: impl FnOnce(String) -> Result<String>,
) -> Result<()> {
    let c = find_one(sig, s, &format!("{what} method"))?;
    let m = c.get(0).unwrap();
    let a = m.end()
        + s[m.end()..]
            .find('{')
            .ok_or_else(|| anyhow::anyhow!("236: {what} missing opening brace"))?;
    let e = block_end(s, a)?;
    let b = f(s[a..e].to_string())?;
    if b.contains("__Rewind.Opaque") {
        bail!("236: {what}: a table load is left");
    }
    *s = format!("{}{}{}", &s[..a], b, &s[e..]);
    Ok(())
}

fn update(mut b: String) -> Result<String> {
    b = sub1(
        &format!(r"{NOTE}(?=\t+bool \w+ = grabPoint\.IsBeingHeld;)"),
        &b,
        "",
        "Update note",
    )?;
    let d = find_one(
        r"(\w+) = \(.+\) \* \(-1f / \(4f \* \(float\)System\.Math\.PI\)\) \* \w+;",
        &b,
        "Update delta",
    )?
    .get(1)
    .unwrap()
    .as_str()
    .to_string();
    let tu = find_one(r"(\w+) = turns;", &b, "Update turns")?
        .get(1)
        .unwrap()
        .as_str()
        .to_string();

    let t1_rx = format!(
        r#"int (\w+) = {OPQ}\(\(conv\.u8\(!\(\(0f <= \w+\)\)\) << 2\) \+ (\d+)L\)\)"\);\n"#
    );
    let (m_start, m_end, v1, t1) = {
        let c = find_one(&t1_rx, &b, "Update T1")?;
        let m = c.get(0).unwrap();
        let t1: u64 = c.get(2).unwrap().as_str().parse()?;
        (m.start(), m.end(), c.get(1).unwrap().as_str().to_string(), t1)
    };
    b = format!(
        "{}int {v1} = BitConverter.SingleToInt32Bits((0f <= {d}) ? 0.1f : (-0.1f)); {TAG}: T1 0x{t1:X}[delta < 0]\n{}",
        &b[..m_start],
        &b[m_end..]
    );

    // spinsInPlace: total = rotationDegrees / 360
    let spins_rx = format!(
        r#"bool (?<f>\w+) = !\(0f <= {d_esc}\);\n\t+float (?<tot>\w+) = rotationDegrees / 360f;\n\t+\w+ = System\.Math\.Abs\(\k<tot>\);\n(?<ind>\t+)int (?<v3>\w+) = {OPQ}\(\(\w+ == \w+\) \? \(\(conv\.u8\(\w+\) << 2\) \+ (?<t1>\d+)L\) : \(\(conv\.u8\(\w+\) << 2\) \+ (?<t2>\d+)L\)\)\)"\);\n\t+int (?<v4>\w+) = {LOAD_IDX}"#,
        d_esc = regex::escape(&d)
    );
    let (ind_start, m_end, t2, t3, f, tot, ind, v3, v4) = {
        let c = find_one(&spins_rx, &b, "Update spins tables")?;
        let t1_s = c.name("t1").unwrap().as_str();
        if t1_s.parse::<u64>()? != t1 {
            bail!("236: Update spins tables: T1 {t1_s} != {t1}");
        }
        (
            c.name("ind").unwrap().start(),
            c.get(0).unwrap().end(),
            c.name("t2").unwrap().as_str().parse::<u64>()?,
            c.name("t3").unwrap().as_str().parse::<u64>()?,
            c.name("f").unwrap().as_str().to_string(),
            c.name("tot").unwrap().as_str().to_string(),
            c.name("ind").unwrap().as_str().to_string(),
            c.name("v3").unwrap().as_str().to_string(),
            c.name("v4").unwrap().as_str().to_string(),
        )
    };
    b = format!(
        "{}{ind}int {v3} = BitConverter.SingleToInt32Bits(({tu} == {tot}) ? ((!{f}) ? 0.1f : (-0.1f)) : ((!{f}) ? 0.025f : (-0.025f))); {TAG}: (turns == total) ? T1 : T2 (0x{t2:X}), [delta < 0]\n{ind}int {v4} = BitConverter.SingleToInt32Bits(({tu} == {tot}) ? 0.2f : 0.05f); {TAG}: T3 0x{t3:X}[turns == total]\n{}",
        &b[..ind_start],
        &b[m_end..]
    );

    // threaded: the table address is computed into a long, then loaded
    let addr_rx = r"(?m)^\t+long (\w+) = \(long\)\(\(\w+ != \w+\) \? \(\(\(\w+ \? 1uL : 0uL\) << 2\) \+ (\d+)L\) : \(\(\(\w+ \? 1uL : 0uL\) << 2\) \+ (\d+)L\)\);\n";
    let (m_start, m_end) = {
        let c = find_one(addr_rx, &b, "Update table address")?;
        let a2: u64 = c.get(2).unwrap().as_str().parse()?;
        let a3: u64 = c.get(3).unwrap().as_str().parse()?;
        if (a2, a3) != (t2, t1) {
            bail!("236: Update table address: other tables");
        }
        let m = c.get(0).unwrap();
        (m.start(), m.end())
    };
    b = format!("{}{}", &b[..m_start], &b[m_end..]);

    let tot_rx = format!(
        r"float (?<tot>\w+) = \(\(\w+ == 0f\) \? 0f : \(threadLength / \w+\)\);\n\t+bool (?<f>\w+) = !\(0f <= {d_esc}\);\n",
        d_esc = regex::escape(&d)
    );
    let (f, tot) = {
        let c = find_one(&tot_rx, &b, "Update thread total")?;
        (
            c.name("f").unwrap().as_str().to_string(),
            c.name("tot").unwrap().as_str().to_string(),
        )
    };
    let thr_rx =
        format!(r#"(?<ind>\t+)int (?<v5>\w+) = {OPQ}\w+\)"\);\n\t+int (?<v6>\w+) = {LOAD_IDX}"#);
    let (m_start, m_end, ind, v5, v6) = {
        let c = find_one(&thr_rx, &b, "Update thread tables")?;
        if c.name("t3").unwrap().as_str().parse::<u64>()? != t3 {
            bail!("236: Update thread tables: other T3");
        }
        let m = c.get(0).unwrap();
        (
            m.start(),
            m.end(),
            c.name("ind").unwrap().as_str().to_string(),
            c.name("v5").unwrap().as_str().to_string(),
            c.name("v6").unwrap().as_str().to_string(),
        )
    };
    b = format!(
        "{}{ind}int {v5} = BitConverter.SingleToInt32Bits(({tu} != {tot}) ? ((!{f}) ? 0.025f : (-0.025f)) : ((!{f}) ? 0.1f : (-0.1f))); {TAG}: (turns == total) ? T1 : T2, [delta < 0]\n{ind}int {v6} = BitConverter.SingleToInt32Bits(({tu} == {tot}) ? 0.2f : 0.05f); {TAG}: T3[turns == total]\n{}",
        &b[..m_start],
        &b[m_end..]
    );
    Ok(b)
}

fn update_transform(mut b: String) -> Result<String> {
    b = sub1(
        &format!(r"{NOTE}(?=\t+EventReference \w+ = default;)"),
        &b,
        "",
        "UpdateTransform note",
    )?;
    let tu = find_one(r"\bturns = (\w+);", &b, "UpdateTransform turns")?
        .get(1)
        .unwrap()
        .as_str()
        .to_string();

    let spins_rx = format!(
        r"float (?<tot>\w+) = rotationDegrees / 360f;\n\t+\w+ = System\.Math\.Abs\(\k<tot>\);\n(?<ind>\t+)int (?<v>\w+) = {LOAD_IDX}"
    );
    let (ind_start, m_end, ind, v, tot, t3) = {
        let c = find_one(&spins_rx, &b, "UpdateTransform spins T3")?;
        (
            c.name("ind").unwrap().start(),
            c.get(0).unwrap().end(),
            c.name("ind").unwrap().as_str().to_string(),
            c.name("v").unwrap().as_str().to_string(),
            c.name("tot").unwrap().as_str().to_string(),
            c.name("t3").unwrap().as_str().parse::<u64>()?,
        )
    };
    b = format!(
        "{}{ind}int {v} = BitConverter.SingleToInt32Bits(({tu} == {tot}) ? 0.2f : 0.05f); {TAG}: T3 0x{t3:X}[turns == total]\n{}",
        &b[..ind_start],
        &b[m_end..]
    );

    let p = find_one(
        r"float (\w+) = threadPitch;\n\t+if \(\1 != 0f\)\n",
        &b,
        "UpdateTransform pitch",
    )?
    .get(1)
    .unwrap()
    .as_str()
    .to_string();

    let thr_rx = format!(
        r"(?<ind>\t+)int (?<v>\w+) = {LOAD_IDX}(?=\t+if \({p_esc} == 0f\))",
        p_esc = regex::escape(&p)
    );
    let (m_start, m_end, ind, v) = {
        let c = find_one(&thr_rx, &b, "UpdateTransform thread T3")?;
        let m = c.get(0).unwrap();
        (
            m.start(),
            m.end(),
            c.name("ind").unwrap().as_str().to_string(),
            c.name("v").unwrap().as_str().to_string(),
        )
    };
    b = format!(
        "{}{ind}int {v} = BitConverter.SingleToInt32Bits(({tu} == (({p} == 0f) ? 0f : (threadLength / {p}))) ? 0.2f : 0.05f); {TAG}: T3[turns == total]\n{}",
        &b[..m_start],
        &b[m_end..]
    );
    Ok(b)
}

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    if !tree.exists(P) {
        return Ok((0, "236: Footlong not in this tree".into()));
    }
    let mut s = tree.get(P).unwrap().to_string();
    if s.contains(TAG) {
        return Ok((0, "236: already applied".into()));
    }

    edit_method(&mut s, r"public void Update\(\)", "Update", update)?;
    edit_method(
        &mut s,
        r"\bvoid UpdateTransform\(bool playAudio = true\)",
        "UpdateTransform",
        update_transform,
    )?;

    tree.set(P, s);
    Ok((0,
        "236: QDMuzzleInteraction.ThreadedComponent thread step / dead-zone tables".into(),
    ))
}
