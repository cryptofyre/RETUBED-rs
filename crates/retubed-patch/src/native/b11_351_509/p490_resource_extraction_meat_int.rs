use crate::lib_helpers::block_end;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Result};
use regex::{Captures, Regex};
use std::collections::HashSet;
use std::sync::LazyLock;

const MARK: &str = "(port/REPAIRS.md #490)";
const REL: &str = "Footlong/Footlong/VendOS/RecyclR/ResourceExtractionSection.cs";

static UPDATE_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\bvoid Update\(\)").unwrap());
static PACK_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(\w+) = \(long\)\(\(uint\)\w+\.Meat \| \(\(ulong\)\(uint\)\w+\.Metal << 32\)\);")
        .unwrap()
});

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let Some(s) = tree.get(REL) else {
        return Ok((0, "490: Footlong not in this tree".to_string()));
    };
    if s.contains(MARK) {
        return Ok((0, "490: already applied".to_string()));
    }
    let matches: Vec<_> = UPDATE_RE.find_iter(s).collect();
    if matches.len() != 1 {
        bail!("490: Update x{}", matches.len());
    }
    let after = matches[0].end();
    let Some(a_rel) = s[after..].find('{') else {
        bail!("490: Update missing opening brace");
    };
    let a = after + a_rel;
    let e = block_end(s, a)?;
    let b = &s[a..e];

    let names: HashSet<&str> = PACK_RE
        .captures_iter(b)
        .map(|c| c.get(1).unwrap().as_str())
        .collect();
    if names.len() != 1 {
        let mut sorted: Vec<&str> = names.into_iter().collect();
        sorted.sort();
        let msg = if sorted.is_empty() {
            "not found".to_string()
        } else {
            format!("{sorted:?}")
        };
        bail!("490: packed Meat | Metal << 32 long: {msg}");
    }
    let l = regex::escape(names.into_iter().next().unwrap());

    let old_re = Regex::new(&format!(
        r"(?m)^(\t+\w+\.interactable = \(byte\)\(\()({l}) > 199\)( \? \(\(byte\)\w+\) : 0\) != 0;)$"
    ))?;
    let new1_re = Regex::new(&format!(
        r"(?m)^(\t+\w+\.interactable = [\w.]+ <= )({l});$"
    ))?;
    let new2_re = Regex::new(&format!(
        r"(?m)^(\t+\w+ \w+ = \(\(199 < )({l})( \|\| .*;)$"
    ))?;

    let n_old = old_re.find_iter(b).count();
    let n1 = new1_re.find_iter(b).count();
    let n2 = new2_re.find_iter(b).count();

    let (new_b, what) = match (n_old, n1, n2) {
        (2, 0, 0) => {
            let nb = old_re
                .replace_all(b, |c: &Captures<'_>| {
                    format!(
                        "{}(int){} > 199){} /* REPAIRED {MARK}: cmp w20, #0xc7 (32-bit Meat) */",
                        &c[1], &c[2], &c[3]
                    )
                })
                .into_owned();
            (nb, "meat buttons compare the 32-bit Meat amount")
        }
        (0, 1, 1) => {
            let nb = new1_re
                .replace_all(b, |c: &Captures<'_>| {
                    format!(
                        "{}(int){}; /* REPAIRED {MARK}: cmp w8, w21 (32-bit Meat) */",
                        &c[1], &c[2]
                    )
                })
                .into_owned();
            let nb = new2_re
                .replace_all(&nb, |c: &Captures<'_>| {
                    format!(
                        "{}(int){}{} /* REPAIRED {MARK}: cmp w21, #0xc7 (32-bit Meat) */",
                        &c[1], &c[2], &c[3]
                    )
                })
                .into_owned();
            (
                nb,
                "meat button and extract-everything test compare the 32-bit Meat amount",
            )
        }
        _ => {
            bail!(
                "490: Update: meat compares of the long not found as expected (two-button pairs x{n_old}, slider meat button x{n1}, extract-everything x{n2})"
            );
        }
    };

    let out = format!("{}{}{}", &s[..a], new_b, &s[e..]);
    tree.set(REL.to_string(), out);
    Ok((0, format!("490: ResourceExtractionSection.Update {what}")))
}
