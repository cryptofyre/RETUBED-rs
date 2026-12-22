use super::NativeCtx;
use crate::lib_helpers::block_end;
use crate::vfs::SourceTree;
use anyhow::Result;
use fancy_regex::Regex as FancyRegex;
use regex::Regex;
use std::sync::LazyLock;

static AW: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\b(\w+)\._awaited (!=|==) null").unwrap());
static PM1: LazyLock<FancyRegex> = LazyLock::new(|| {
    crate::lib_helpers::compile_fancy(
        r#"(?P<x>\w+)\.m_Ptr = ProfilerUnsafeUtility\.CreateMarker\((?P<n>"(?:[^"\\]|\\.)*"), 1, MarkerFlags\.Default, 0\);\n(?P<ind>[ \t]*)(?P<y>[\w.]+) = (?P=x);"#,
    )
    .unwrap()
});
static PM2: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r#"new ProfilerMarker\s*\{\s*m_Ptr = ProfilerUnsafeUtility\.CreateMarker\((?P<n>"(?:[^"\\]|\\.)*"), 1, MarkerFlags\.Default, 0\)\s*\}"#,
    )
    .unwrap()
});
static KICK: LazyLock<FancyRegex> = LazyLock::new(|| {
    crate::lib_helpers::compile_fancy(
        r"(?s)\[AsyncStateMachine\(typeof\((?P<sm>[\w.]+)\)\)\]\n[ \t]*(?P<sig>[^\n]*?Awaitable<(?P<r>[^\n]+?)> (?P<name>\w+)\((?P<params>[^)]*)\))\n[ \t]*\{(?:(?!\n\t*\}\n).)*?_stateMachineBox",
    )
    .unwrap()
});
static PUB_FIELD: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?m)^\t+public ([\w.<>\[\], ]+?) (\w+);").unwrap());

fn sm_public_fields(s: &str, sm: &str) -> Option<Vec<String>> {
    let short = sm.rsplit('.').next().unwrap_or(sm);
    let pat = format!(r"(?:struct|class) {}\b[^\n]*\n[ \t]*\{{", regex::escape(short));
    let re = Regex::new(&pat).ok()?;
    let m = re.find(s)?;
    let start = m.end();
    let end = s
        .len()
        .min(floor_char_boundary(s, start.saturating_add(20000)));
    let body = &s[start..end];
    let move_next_pos = body.find("void MoveNext").map(|x| x as isize).unwrap_or(-1);
    let mut out = Vec::new();
    for fm in PUB_FIELD.captures_iter(body) {
        let name = &fm[2];
        if name == "CG__1__state" || name == "CG__t__builder" {
            continue;
        }
        out.push(name.to_string());
        if (fm.get(0).unwrap().start() as isize) > move_next_pos {
            break;
        }
    }
    Some(out)
}

fn floor_char_boundary(s: &str, mut idx: usize) -> usize {
    if idx >= s.len() {
        return s.len();
    }
    while idx > 0 && !s.is_char_boundary(idx) {
        idx -= 1;
    }
    idx
}

pub fn run(tree: &mut SourceTree, _ctx: &NativeCtx<'_>) -> Result<(i32, String)> {
    let results = tree.par_transform_cs(|rel, orig| {
        if !orig.contains("._awaited ")
            && !orig.contains("ProfilerUnsafeUtility.CreateMarker")
            && !orig.contains("_stateMachineBox")
        {
            return (None, (0usize, 0usize, 0usize, 0usize, Vec::new()));
        }

        let mut s = orig.to_string();
        let mut awaited = 0usize;
        let mut marker = 0usize;
        let mut kickoff = 0usize;
        let mut manual = Vec::new();

        if s.contains("._awaited ") {
            let next = AW
                .replace_all(&s, |c: &regex::Captures<'_>| {
                    awaited += 1;
                    if &c[2] == "!=" { "true" } else { "false" }
                })
                .into_owned();
            s = next;
        }

        if s.contains("ProfilerUnsafeUtility.CreateMarker") {
            let mut out = String::new();
            let mut last = 0usize;
            let mut pos = 0usize;
            let mut n1 = 0usize;
            while let Ok(Some(c)) = PM1.captures_from_pos(&s, pos) {
                let m = c.get(0).unwrap();
                let y = c.name("y").unwrap().as_str();
                let n = c.name("n").unwrap().as_str();
                out.push_str(&s[last..m.start()]);
                out.push_str(&format!("{y} = new ProfilerMarker({n});"));
                last = m.end();
                pos = m.end().max(pos + 1);
                n1 += 1;
            }
            if n1 > 0 {
                out.push_str(&s[last..]);
                s = out;
                marker += n1;
            }

            let mut n2 = 0usize;
            let next = PM2
                .replace_all(&s, |c: &regex::Captures<'_>| {
                    n2 += 1;
                    format!("new ProfilerMarker({})", &c["n"])
                })
                .into_owned();
            if n2 > 0 {
                s = next;
                marker += n2;
            }
        }

        if s.contains("_stateMachineBox") {
            loop {
                let caps = match KICK.captures(&s) {
                    Ok(Some(c)) => c,
                    _ => break,
                };
                let m = caps.get(0).unwrap();
                let sm = caps.name("sm").unwrap().as_str().to_string();
                let r = caps.name("r").unwrap().as_str().to_string();
                let name = caps.name("name").unwrap().as_str().to_string();
                let raw_sig = caps.name("sig").unwrap().as_str().to_string();
                let sig_end = caps.name("sig").unwrap().end();
                let raw_params = caps.name("params").unwrap().as_str();
                let params: Vec<String> = raw_params
                    .split(',')
                    .map(str::trim)
                    .filter(|p| !p.is_empty())
                    .filter_map(|p| p.split(' ').last().map(str::to_string))
                    .collect();

                let Some(fields) = sm_public_fields(&s, &sm) else {
                    manual.push(format!(
                        "{rel}: {name}: state machine {sm} not found in file"
                    ));
                    break;
                };

                let mut assigns = Vec::new();
                for fld in &fields {
                    if fld == "CG__4__this" {
                        assigns.push("stateMachine.CG__4__this = this;".to_string());
                    } else if params.contains(fld) {
                        assigns.push(format!("stateMachine.{fld} = {fld};"));
                    }
                }
                let missing: Vec<String> = params
                    .iter()
                    .filter(|p| !fields.contains(p))
                    .cloned()
                    .collect();

                let mut body_lines = vec![
                    format!("{sm} stateMachine = default;"),
                    format!(
                        "stateMachine.CG__t__builder = Awaitable.AwaitableAsyncMethodBuilder<{r}>.Create();"
                    ),
                ];
                body_lines.extend(assigns);
                body_lines.push("stateMachine.CG__1__state = -1;".to_string());
                body_lines.push("stateMachine.CG__t__builder.Start(ref stateMachine);".to_string());
                body_lines.push("return stateMachine.CG__t__builder.Task;".to_string());

                let line_start = s[..m.start()].rfind('\n').map_or(0, |i| i + 1);
                let tabs = &s[line_start..m.start()];
                let sig = raw_sig.replace("unsafe ", "");

                let mut new_s = String::new();
                new_s.push_str(&format!(
                    "{tabs}// REPAIRED (port/REPAIRS.md #006c): kick-off rebuilt in the standard shape.\n"
                ));
                new_s.push_str(&format!(
                    "{tabs}[AsyncStateMachine(typeof({sm}))]\n{tabs}{sig}\n{tabs}{{\n"
                ));
                for l in &body_lines {
                    new_s.push_str(&format!("{tabs}\t{l}\n"));
                }
                new_s.push_str(&format!("{tabs}}}"));

                let Some(brace_rel) = s[sig_end..].find('{') else {
                    break;
                };
                let Ok(end) = block_end(&s, sig_end + brace_rel) else {
                    break;
                };
                s.replace_range(line_start..end, &new_s);
                kickoff += 1;
                if !missing.is_empty() {
                    manual.push(format!(
                        "{rel}: {name}: params not hoisted (unused in body?): {missing:?}"
                    ));
                }
            }
        }

        let left = s.matches("_stateMachineBox").count();
        if s != orig {
            (Some(s), (awaited, marker, kickoff, left, manual))
        } else {
            (None, (awaited, marker, kickoff, left, manual))
        }
    });

    let mut tot_a = 0usize;
    let mut tot_m = 0usize;
    let mut tot_k = 0usize;
    let mut tot_left = 0usize;
    let mut notes = Vec::new();
    for (_, (a, m, k, l, n)) in results {
        tot_a += a;
        tot_m += m;
        tot_k += k;
        tot_left += l;
        notes.extend(n);
    }

    let mut log = format!(
        "006: {{'awaited': {tot_a}, 'marker': {tot_m}, 'kickoff': {tot_k}}}\n"
    );
    for x in notes {
        log.push_str(&format!("   note {x}\n"));
    }
    log.push_str(&format!("   _stateMachineBox occurrences left: {tot_left}\n"));
    Ok((0, log))
}
