use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::Result;
use regex::Regex;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::sync::LazyLock;

static LOAD: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"^(?P<ind>[ \t]*)(?:long|ulong|int|uint|float|EntityId) (?P<t>\w+) = \*\((?:long|ulong|int|uint|float)\*\)\((?P<addr>.+)\);$",
    )
    .unwrap()
});
static BASE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(?:\((?:ulong|long)\))?\(nint\)(?P<A>[\w.]+)\.m_Buffer \+ (?P<off>.+)$").unwrap()
});
static ASSIGN: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"^(?P<ind>[ \t]*)(?P<V>[\w.]+)\.(?P<f>point|normal|m_FaceID|distance|m_UV|m_Collider) = (?P<e>.+);$",
    )
    .unwrap()
});
static TEMP: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"^[ \t]*[\w.]+ (?P<t>\w+) = (?P<S>[\w.\[\]()]+)\.(?P<f>point|normal|m_FaceID|distance|m_UV|colliderEntityId|m_Collider)(?:\.\w+)?;$",
    )
    .unwrap()
});
static ZERO: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"^(?:default|0|0f|0u|0L|0\.0f|new Vector[23]\(\)|Vector[23]\.zero|new Vector2\(0f, 0f\)|new Vector3\(0f, 0f, 0f\))$",
    )
    .unwrap()
});
static CAST_PREFIX: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\((?:ulong|long|uint|int|nint)\)(.*)$").unwrap());
static WORD_START: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\w").unwrap());
static OFF_PLUS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(.*?) \+ (\d+)$").unwrap());
static OFF_MUL44: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(.*) \* 44$").unwrap());
static WORD_ALL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\b\w+\b").unwrap());
static LOWER_WORD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\b[a-z]\w*\b").unwrap());
static FIELD_SRC: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"^([\w.\[\]()]+)\.(?:point|normal|m_FaceID|distance|m_UV|colliderEntityId|m_Collider)$",
    )
    .unwrap()
});

const FIELDS: [&str; 6] = [
    "point",
    "normal",
    "m_FaceID",
    "distance",
    "m_UV",
    "m_Collider",
];

fn is_all_fields(set: &BTreeSet<String>) -> bool {
    set.len() == 6 && FIELDS.iter().all(|f| set.contains(*f))
}

fn strip_casts(x: &str) -> String {
    let mut cur = x.trim().to_string();
    loop {
        if let Some(m) = CAST_PREFIX.captures(&cur) {
            let inner = &m[1];
            if inner.starts_with('(') || WORD_START.is_match(inner) {
                cur = inner.trim().to_string();
                continue;
            }
        }
        if cur.starts_with('(') && cur.ends_with(')') {
            let mut d = 0i32;
            let bytes = cur.as_bytes();
            let mut wrapped = true;
            for (i, &ch) in bytes.iter().enumerate() {
                if ch == b'(' {
                    d += 1;
                } else if ch == b')' {
                    d -= 1;
                }
                if d == 0 && i < bytes.len() - 1 {
                    wrapped = false;
                    break;
                }
            }
            if wrapped && bytes.len() >= 2 {
                cur = cur[1..cur.len() - 1].trim().to_string();
                continue;
            }
        }
        return cur;
    }
}

fn index_of(off: &str) -> Option<(String, i64)> {
    let mut o = off.trim().to_string();
    let mut k = 0i64;
    if let Some(m) = OFF_PLUS.captures(&o) {
        if m[1].contains("* 44") {
            let k_val: i64 = m[2].parse().ok()?;
            o = m[1].to_string();
            k = k_val;
        }
    }
    let o2 = strip_casts(&o);
    let m = OFF_MUL44.captures(&o2)?;
    Some((strip_casts(&m[1]), k))
}

fn used_elsewhere(s: &str, names: &[String], a: usize, z: usize) -> bool {
    let trimmed = s[a..].trim_start_matches('\n');
    let ind = trimmed.len() - trimmed.trim_start_matches('\t').len();
    let mut rest_lines = Vec::new();
    let z_clamped = z.min(s.len());
    for line in s[z_clamped..].split('\n') {
        let stripped = line.trim_start_matches('\t');
        if stripped.starts_with('}') && line.len() - stripped.len() < ind {
            break;
        }
        rest_lines.push(line);
    }
    let rest = rest_lines.join("\n");
    names.iter().any(|n| {
        let pat = format!(r"(?<![\w.]){}\b", regex::escape(n));
        crate::lib_helpers::compile_fancy(&pat)
            .ok()
            .and_then(|re| re.is_match(&rest).ok())
            .unwrap_or(false)
    })
}

fn fold_file(s: &str) -> (String, usize, usize, usize) {
    let mut lines: Vec<String> = s.split('\n').map(String::from).collect();
    let (mut arr_n, mut copy_n, mut zero_n) = (0usize, 0usize, 0usize);
    let mut i = 0usize;

    while i < lines.len() {
        // ---- A: loads from A.m_Buffer + I * 44 + k
        if let Some(m) = LOAD.captures(&lines[i]) {
            let m_ind = m["ind"].to_string();
            if let Some(b) = BASE.captures(&m["addr"]) {
                if let Some((idx_expr, _)) = index_of(&b["off"]) {
                    let a_name = b["A"].to_string();
                    let mut temps: HashMap<String, i64> = HashMap::new();
                    let mut j = i;
                    while j < lines.len() {
                        let Some(lm) = LOAD.captures(&lines[j]) else {
                            break;
                        };
                        let Some(bb) = BASE.captures(&lm["addr"]) else {
                            break;
                        };
                        let Some((jx_expr, jx_k)) = index_of(&bb["off"]) else {
                            break;
                        };
                        if bb["A"] != a_name || jx_expr != idx_expr {
                            break;
                        }
                        temps.insert(lm["t"].to_string(), jx_k);
                        j += 1;
                    }
                    let mut assigned: BTreeSet<String> = BTreeSet::new();
                    let mut v_name: Option<String> = None;
                    let mut k = j;
                    while k < lines.len() && assigned.len() < 6 {
                        let Some(am) = ASSIGN.captures(&lines[k]) else {
                            break;
                        };
                        let cur_v = &am["V"];
                        if v_name.is_none() {
                            v_name = Some(cur_v.to_string());
                        }
                        if v_name.as_deref() != Some(cur_v) {
                            break;
                        }
                        let expr = &am["e"];
                        let has_used = WORD_ALL.find_iter(expr).any(|w| temps.contains_key(w.as_str()));
                        let has_bad_other = LOWER_WORD.find_iter(expr).any(|w| {
                            let ws = w.as_str();
                            !temps.contains_key(ws)
                                && !matches!(
                                    ws,
                                    "new"
                                        | "int"
                                        | "uint"
                                        | "long"
                                        | "ulong"
                                        | "float"
                                        | "BitConverter"
                                        | "Int32BitsToSingle"
                                )
                        });
                        if !has_used || has_bad_other {
                            break;
                        }
                        assigned.insert(am["f"].to_string());
                        k += 1;
                    }
                    let mut vals: Vec<i64> = temps.values().copied().collect();
                    vals.sort_unstable();
                    if let Some(v) = v_name {
                        if is_all_fields(&assigned) && vals == [0, 8, 16, 24, 32, 40] {
                            let joined = lines.join("\n");
                            let a = lines[..i].iter().map(|l| l.len() + 1).sum::<usize>();
                            let a = if i == 0 { 0 } else { a - 1 };
                            let block_len: usize = lines[i..k].iter().map(|l| l.len()).sum::<usize>()
                                + k.saturating_sub(i + 1);
                            let z = a + block_len + 1;
                            let names: Vec<String> = temps.keys().cloned().collect();
                            if !used_elsewhere(&joined, &names, a, z) {
                                lines.splice(
                                    i..k,
                                    std::iter::once(format!(
                                        "{m_ind}{v} = {a_name}[(int)({idx_expr})]; // REPAIRED (port/REPAIRS.md #023): RaycastHit copied field by field"
                                    )),
                                );
                                arr_n += 1;
                                i += 1;
                                continue;
                            }
                        }
                    }
                }
            }
        }

        // ---- B / C: run of V.field assignments (optionally preceded by temps read from S)
        let tstart = i;
        let mut temps: HashMap<String, String> = HashMap::new();
        while i < lines.len() {
            let Some(tm) = TEMP.captures(&lines[i]) else {
                break;
            };
            temps.insert(tm["t"].to_string(), tm["S"].to_string());
            i += 1;
        }
        if i < lines.len() {
            if let Some(am) = ASSIGN.captures(&lines[i]) {
                let v = am["V"].to_string();
                let ind = am["ind"].to_string();
                let mut assigned: BTreeMap<String, String> = BTreeMap::new();
                let mut k = i;
                while k < lines.len() && assigned.len() < 6 {
                    let Some(x) = ASSIGN.captures(&lines[k]) else {
                        break;
                    };
                    if x["V"] != v {
                        break;
                    }
                    assigned.insert(x["f"].to_string(), x["e"].trim().to_string());
                    k += 1;
                }
                let keys: BTreeSet<String> = assigned.keys().cloned().collect();
                if is_all_fields(&keys) {
                    let mut srcs: HashSet<String> = HashSet::new();
                    for e in assigned.values() {
                        if ZERO.is_match(e) {
                            srcs.insert("default".to_string());
                        } else if let Some(s_val) = temps.get(e) {
                            srcs.insert(s_val.clone());
                        } else if let Some(mm) = FIELD_SRC.captures(e) {
                            srcs.insert(mm[1].to_string());
                        } else {
                            srcs.insert("?".to_string());
                        }
                    }
                    if srcs.len() == 1 && !srcs.contains("?") {
                        let src_name = srcs.into_iter().next().unwrap();
                        let joined = lines.join("\n");
                        let a = if tstart == 0 {
                            0
                        } else {
                            lines[..tstart].iter().map(|l| l.len() + 1).sum::<usize>() - 1
                        };
                        let z = if k == 0 {
                            0
                        } else {
                            lines[..k].iter().map(|l| l.len() + 1).sum::<usize>() - 1
                        };
                        let names: Vec<String> = temps.keys().cloned().collect();
                        if !used_elsewhere(&joined, &names, a, z) {
                            lines.splice(
                                tstart..k,
                                std::iter::once(format!(
                                    "{ind}{v} = {src_name}; // REPAIRED (port/REPAIRS.md #023): RaycastHit copied field by field"
                                )),
                            );
                            if src_name == "default" {
                                zero_n += 1;
                            } else {
                                copy_n += 1;
                            }
                            i = tstart + 1;
                            continue;
                        }
                    }
                }
            }
        }
        i = tstart + 1;
    }

    (lines.join("\n"), arr_n, copy_n, zero_n)
}

pub fn run(tree: &mut SourceTree, _ctx: &NativeCtx<'_>) -> Result<(i32, String)> {
    let results = tree.par_transform_cs(|_, orig| {
        if !orig.contains("m_UV") && !orig.contains("m_Collider") {
            let left = orig.matches(".m_UV").count();
            return (None, (0usize, 0usize, 0usize, left));
        }
        let (t, a, c, z) = fold_file(orig);
        let left = t.matches(".m_UV").count();
        let changed = (t != orig).then_some(t);
        (changed, (a, c, z, left))
    });

    let (mut arr, mut copy, mut zero, mut left) = (0, 0, 0, 0);
    for (_, (a, c, z, l)) in results {
        arr += a;
        copy += c;
        zero += z;
        left += l;
    }
    Ok((
        0,
        format!(
            "023: RaycastHit copies folded {{'array': {arr}, 'copy': {copy}, 'zero': {zero}}}, m_UV uses left {left}\n"
        ),
    ))
}
