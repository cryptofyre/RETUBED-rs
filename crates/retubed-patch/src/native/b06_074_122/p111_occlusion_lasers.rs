use crate::lib_helpers::replace_once;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{anyhow, bail, Context, Result};
use regex::{NoExpand, Regex};

const TAG: &str = "// REPAIRED (port/REPAIRS.md #111)";

const ANCHOR_PROC_READ: &str =
    "A1:111:1:3:76:0923cd1d005c9c6d:0923cd1d005c9c6d9d7d3846:99e8c0cc52fd1adcb30aba1a";
const ANCHOR_LASER_LEN: &str =
    "A1:129:1:3:85:72be1384d25f1486:72be1384d25f148626e04fe9:75710bc2aa7d6de14fe83669";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let mut done = Vec::new();

    let default_proc = "Footlong/Footlong/PROcclusion/PROcclusionRoom.cs";
    let p_proc = if tree.exists(default_proc) {
        default_proc.to_string()
    } else {
        tree.find_by_filename("PROcclusionRoom.cs")
            .ok_or_else(|| anyhow!("111: PROcclusionRoom.cs not found in tree"))?
    };

    let s = tree
        .get(&p_proc)
        .with_context(|| format!("111: missing {p_proc}"))?
        .to_string();
    let s = replace_once(
        &s,
        ANCHOR_PROC_READ,
        &format!(
            "num = global::Footlong.PortCompat.PortBits_Footlong.Of(cachedWorldBounds.GetValueOrDefault().center); {TAG}"
        ),
        "111: PROcclusionRoom raw read",
    )?;
    let s = replace_once(
        &s,
        r#"__Rewind.Effect("__chunk()");"#,
        &format!("// (lost-chunk marker dropped: the copy is the line above) {TAG}"),
        "111: PROcclusionRoom chunk marker",
    )?;
    tree.set(p_proc, s);
    done.push("PROcclusionRoom.DoesBoundsTouchRoom");

    let p_laser = "Footlong/Footlong/LaserRaycasts.cs";
    let s = tree
        .get(p_laser)
        .with_context(|| format!("111: missing {p_laser}"))?
        .to_string();
    let re_empty = Regex::new(
        r#"\n[ \t]*if \(__Rewind\.Opaque<int>\("__undefined\(\)"\) == 0\)\n[ \t]*\{\n[ \t]*\}"#,
    )?;
    let n_empty = re_empty.find_iter(&s).count();
    if n_empty != 1 {
        bail!("111: LaserRaycasts empty guard: {n_empty}");
    }
    let s = re_empty.replace_all(&s, NoExpand("")).into_owned();

    let mut lines: Vec<String> = s.split('\n').map(String::from).collect();
    let idx: Vec<usize> = lines
        .iter()
        .enumerate()
        .filter(|(_, l)| l.contains("PortRaw_Footlong.Of(ref commands).m_Buffer + num4 * 52"))
        .map(|(i, _)| i)
        .collect();
    if idx.len() != 7 || idx[idx.len() - 1] - idx[0] != 6 {
        bail!("111: LaserRaycasts raw stores: {idx:?}");
    }
    let ind_len = lines[idx[0]]
        .bytes()
        .take_while(|&b| b == b' ' || b == b'\t')
        .count();
    let ind = lines[idx[0]][..ind_len].to_string();
    let repl_line = format!(
        "{ind}commands[(int)num4] = raycastCommand; {TAG}: the struct store IL2CPP inlined"
    );
    lines.splice(idx[0]..=idx[idx.len() - 1], std::iter::once(repl_line));
    let s = lines.join("\n");

    let s = replace_once(
        &s,
        ANCHOR_LASER_LEN,
        &format!("int length2 = scheduledCount; {TAG} (num5 == scheduledCount after the loop)"),
        "111: LaserRaycasts length",
    )?;
    tree.set(p_laser, s);
    done.push("LaserRaycasts.Schedule");

    Ok((0, format!("111: {}", done.join(", "))))
}
