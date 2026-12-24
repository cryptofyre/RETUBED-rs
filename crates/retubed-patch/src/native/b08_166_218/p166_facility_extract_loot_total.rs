use crate::lib_helpers::block_end;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Result};
use regex::Regex;

const P: &str = "Footlong/Footlong/Facility.cs";
const TAG: &str = "// REPAIRED (port/REPAIRS.md #166)";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let Some(s) = tree.get(P) else {
        return Ok((0, "166: Footlong not in tree".into()));
    };
    let s = s.to_string();
    if s.contains(TAG) {
        return Ok((0, "166: already applied".into()));
    }
    let re = Regex::new(r"public void ExtractLoot\(List<Storable> storedLoot\)")?;
    let matches: Vec<(usize, usize)> = re.find_iter(&s).map(|m| (m.start(), m.end())).collect();
    if matches.len() != 1 {
        bail!("166: ExtractLoot x{}", matches.len());
    }
    let (a, me) = matches[0];
    let open = s[me..]
        .find('{')
        .map(|d| me + d)
        .ok_or_else(|| anyhow::anyhow!("166: ExtractLoot missing opening brace"))?;
    let b = block_end(&s, open)?;
    let mut body = s[a..b].to_string();

    // v200596+: totals accumulated through a by-ref display struct; the catch keeps no total (nothing to repair)
    let re_ref = Regex::new(r"\bref \w+\)")?;
    let re_tot = Regex::new(r"\.totalLootValue\b")?;
    let re_catch_assign = Regex::new(r"catch \(Exception \w+\)\s*\{[^{}]*\bnum\d* = num\d*;")?;
    if (re_ref.is_match(&body) && re_tot.is_match(&body) && !re_catch_assign.is_match(&body))
        || body.contains("ref totalLootValue")
    {
        return Ok((
            0,
            "166: ExtractLoot keeps its totals via ref parameters / display struct (v200596+): no lost assignment, nothing to do".into(),
        ));
    }

    // v200584: the running total in num3, the catch's copy in num
    let t7 = "\t\t\t\t\t";
    let old = format!(
        "{t7}try\n{t7}{{\n{t7}\tGameObject gameObject = storedLoot[num2].gameObject;\n{t7}\tCompoundObjectState compoundObjectState = ObjectSerialization.SaveObjectState(gameObject);\n"
    );
    let cnt = body.matches(&old).count();
    if cnt != 1 {
        bail!("166: ExtractLoot try head x{cnt}");
    }
    let new_text = format!(
        "{t7}try\n{t7}{{\n{t7}\tnum = num3; {TAG}: the catch's total ([sp+0xC]) is the current one on every path (pad 0x50742D8)\n{t7}\tGameObject gameObject = storedLoot[num2].gameObject;\n{t7}\tCompoundObjectState compoundObjectState = ObjectSerialization.SaveObjectState(gameObject);\n"
    );
    body = body.replace(&old, &new_text);
    tree.set(P, format!("{}{}{}", &s[..a], body, &s[b..]));
    Ok((0, "166: Facility.ExtractLoot running total on the catch path".into()))
}
