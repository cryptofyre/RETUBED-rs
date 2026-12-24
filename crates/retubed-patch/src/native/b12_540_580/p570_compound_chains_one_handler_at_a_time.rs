use crate::lib_helpers::block_end;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Result};
use regex::Regex;
use std::collections::BTreeSet;

const N: &str = "570";
const P: &str = "Footlong/Footlong/Interactable.cs";
const TAG: &str = "// REPAIRED (port/REPAIRS.md #570)";
const W: &str = r"[A-Za-z_]\w*";

fn find_method<'a>(s: &'a str, name: &str) -> Result<(usize, usize, &'a str)> {
    let re = Regex::new(&format!(
        r"private void {name}\(CompoundRigidbody (?P<p>{W})\)\s*\{{"
    ))?;
    let ms: Vec<_> = re.captures_iter(s).collect();
    if ms.len() != 1 {
        bail!("{N}: Interactable.{name}(CompoundRigidbody) x{}", ms.len());
    }
    let m0 = ms[0].get(0).unwrap();
    let a = m0.end() - 1;
    let b = block_end(s, a)?;
    Ok((a, b, ms[0].name("p").unwrap().as_str()))
}

fn field_of(s: &str, ev: &str) -> Result<String> {
    let re = Regex::new(&format!(
        r"(?m)^[ \t]*private InteractEvent m_{};",
        regex::escape(ev)
    ))?;
    if re.find_iter(s).count() != 1 {
        bail!("{N}: no single backing field for {ev}");
    }
    Ok(format!("m_{ev}"))
}

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let Some(orig) = tree.get(P) else {
        return Ok((0, format!("{N}: Interactable not in this tree - skipped")));
    };
    if orig.contains(TAG) {
        return Ok((0, format!("{N}: already applied")));
    }
    let (a1, b1, _) = find_method(orig, "AddedToCompound")?;
    let (a2, b2, _) = find_method(orig, "RemovedFromCompound")?;
    if orig[a1..b1].contains("OnParentGrabbed") && orig[a2..b2].contains("OnParentGrabbed") {
        return Ok((
            0,
            format!("{N}: Interactable uses single-method OnParent* wrappers (upstream v200609+)"),
        ));
    }

    let mut s = orig.to_string();
    let nl = if s.contains("\r\n") { "\r\n" } else { "\n" };

    for helper in ["RecompAddChain", "RecompRemoveChain"] {
        let re_h = Regex::new(&format!(r"\b{helper}\b"))?;
        if re_h.is_match(&s) {
            bail!("{N}: {helper} already in the file");
        }
    }

    let re_parent_field = Regex::new(r"^m_OnParent\w+$")?;
    let mut edits: Vec<(usize, usize, String)> = Vec::new();
    let mut helpers_at: Option<usize> = None;

    for (name, op) in [("AddedToCompound", "+"), ("RemovedFromCompound", "-")] {
        let (a, b, par) = find_method(&s, name)?;
        let body = &s[a..b];
        let rx = Regex::new(&format!(
            r"(?m)^(?P<i>[ \t]*){}\.(?P<o>{W})\.(?P<ev>{W}) {}= this\.(?P<f>{W});[ \t]*\r?$",
            regex::escape(par),
            regex::escape(op)
        ))?;
        let st: Vec<_> = rx.captures_iter(body).collect();
        if st.len() != 6 {
            bail!("{N}: {name}: expected six chain statements, found {}", st.len());
        }
        let owners: BTreeSet<&str> = st.iter().map(|m| m.name("o").unwrap().as_str()).collect();
        let evs: BTreeSet<&str> = st.iter().map(|m| m.name("ev").unwrap().as_str()).collect();
        let fs: BTreeSet<&str> = st.iter().map(|m| m.name("f").unwrap().as_str()).collect();
        if owners.len() != 1 || evs.len() != 6 || fs.len() != 6 {
            bail!("{N}: {name}: the statements do not pair six events of one Interactable with six fields");
        }
        if st
            .iter()
            .any(|m| !re_parent_field.is_match(m.name("f").unwrap().as_str()))
        {
            bail!("{N}: {name}: a field is not a parent-handler chain");
        }

        let owner = *owners.iter().next().unwrap();
        let tgt = format!("{par}.{owner}");
        for (k, m) in st.iter().enumerate() {
            let mm = m.get(0).unwrap();
            let i = m.name("i").unwrap().as_str();
            let ev = m.name("ev").unwrap().as_str();
            let f = m.name("f").unwrap().as_str();
            let tag = if k == 0 {
                format!(" {TAG}: one handler at a time (a deliberate deviation)")
            } else {
                String::new()
            };
            let text = if op == "+" {
                format!("{i}RecompAddChain(this.{f}, h => {tgt}.{ev} += h);{tag}")
            } else {
                let fld = field_of(&s, ev)?;
                format!(
                    "{i}RecompRemoveChain({tgt}.{fld}, this.{f}, h => {tgt}.{ev} -= h, h => {tgt}.{ev} += h);{tag}"
                )
            };
            let line_end = if mm.end() > mm.start() && body.as_bytes()[mm.end() - 1] == b'\r' {
                mm.end() - 1
            } else {
                mm.end()
            };
            edits.push((a + mm.start(), a + line_end, text));
        }
        if name == "RemovedFromCompound" {
            helpers_at = Some(b);
        }
    }

    let Some(helpers_at) = helpers_at else {
        bail!("{N}: RemovedFromCompound not found");
    };

    let line_start = s[..helpers_at.saturating_sub(1)]
        .rfind('\n')
        .map_or(0, |k| k + 1);
    let re_ind = Regex::new(r"^[ \t]*")?;
    let ind = re_ind.find(&s[line_start..]).map_or("", |m| m.as_str());
    let b2 = format!("{ind}\t");
    let b3 = format!("{b2}\t");

    let helpers = [
        String::new(),
        String::new(),
        format!("{ind}{TAG}: a deliberate deviation from the original, which adds and removes each chain as one delegate."),
        format!("{ind}// Removing a chain of two or more that way can leave a one-handler multicast list, and the next single removal"),
        format!("{ind}// from it throws InvalidOperationException (on Quest too): Throwable.OnDestroy of a compound stopped there."),
        format!("{ind}// The chain goes on one handler at a time: the same list as Delegate.Combine makes."),
        format!("{ind}private static void RecompAddChain(InteractEvent chain, Action<InteractEvent> add)"),
        format!("{ind}{{"),
        format!("{b2}if ((object)chain == null)"),
        format!("{b2}{{"),
        format!("{b3}return;"),
        format!("{b2}}}"),
        format!("{b2}Delegate[] each = chain.GetInvocationList();"),
        format!("{b2}for (int i = 0; i < each.Length; i++)"),
        format!("{b2}{{"),
        format!("{b3}add((InteractEvent)each[i]);"),
        format!("{b2}}}"),
        format!("{ind}}}"),
        String::new(),
        format!("{ind}// The chain comes off where Delegate.Remove takes it: the last place its handlers stand together in order (when the"),
        format!("{ind}// event holds one handler and the chain two or more, that handler goes if the chain holds it). The handlers from"),
        format!("{ind}// the end of the list down to that place come off one at a time, those after the chain go back in order: the same"),
        format!("{ind}// handlers in the same order as Delegate.Remove leaves, always a well-formed delegate."),
        format!("{ind}private static void RecompRemoveChain(InteractEvent have, InteractEvent chain, Action<InteractEvent> remove, Action<InteractEvent> add)"),
        format!("{ind}{{"),
        format!("{b2}if ((object)have == null || (object)chain == null)"),
        format!("{b2}{{"),
        format!("{b3}return;"),
        format!("{b2}}}"),
        format!("{b2}Delegate[] list = have.GetInvocationList();"),
        format!("{b2}Delegate[] take = chain.GetInvocationList();"),
        format!("{b2}if (list.Length == 1 && take.Length > 1)"),
        format!("{b2}{{"),
        format!("{b3}if (Array.IndexOf(take, list[0]) >= 0)"),
        format!("{b3}{{"),
        format!("{b3}\tremove((InteractEvent)list[0]);"),
        format!("{b3}}}"),
        format!("{b3}return;"),
        format!("{b2}}}"),
        format!("{b2}int at = -1;"),
        format!("{b2}for (int i = list.Length - take.Length; i >= 0; i--)"),
        format!("{b2}{{"),
        format!("{b3}int j = 0;"),
        format!("{b3}while (j < take.Length && list[i + j].Equals(take[j]))"),
        format!("{b3}{{"),
        format!("{b3}\tj++;"),
        format!("{b3}}}"),
        format!("{b3}if (j == take.Length)"),
        format!("{b3}{{"),
        format!("{b3}\tat = i;"),
        format!("{b3}\tbreak;"),
        format!("{b3}}}"),
        format!("{b2}}}"),
        format!("{b2}if (at < 0)"),
        format!("{b2}{{"),
        format!("{b3}return;"),
        format!("{b2}}}"),
        format!("{b2}for (int i = list.Length - 1; i >= at; i--)"),
        format!("{b2}{{"),
        format!("{b3}remove((InteractEvent)list[i]);"),
        format!("{b2}}}"),
        format!("{b2}for (int i = at + take.Length; i < list.Length; i++)"),
        format!("{b2}{{"),
        format!("{b3}add((InteractEvent)list[i]);"),
        format!("{b2}}}"),
        format!("{ind}}}"),
    ];

    edits.push((helpers_at, helpers_at, helpers.join(nl)));
    edits.sort_by(|x, y| y.0.cmp(&x.0));
    for (a, b, text) in edits {
        s.replace_range(a..b, &text);
    }

    let re_using = Regex::new(r"(?m)^using System;")?;
    if !re_using.is_match(&s) {
        bail!("{N}: Interactable.cs does not use System (Action, Delegate, Array)");
    }

    tree.set(P.to_string(), s);
    Ok((
        0,
        format!("{N}: Interactable.AddedToCompound / RemovedFromCompound add and remove the six parent-handler chains one handler at a time"),
    ))
}
