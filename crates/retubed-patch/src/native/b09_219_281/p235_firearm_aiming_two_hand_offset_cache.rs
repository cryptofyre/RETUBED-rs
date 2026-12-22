use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Result};
use regex::{NoExpand, Regex};

const P: &str = "Footlong/Footlong/FirearmAiming.cs";
const TAG: &str = "// REPAIRED (port/REPAIRS.md #235)";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    if !tree.exists(P) {
        return Ok((0, "235: Footlong not in this tree".into()));
    }
    let s = tree.get(P).unwrap().to_string();
    if s.contains(TAG) {
        return Ok((0, "235: already applied".into()));
    }

    let rx = crate::lib_helpers::compile_fancy(
        r#"(?m)^\t\t\tInput\.XRHand (\w+) = _heldHand0\.xrHand;\n((?:\t\t\tlong \w+ = \(\(\1 != Input\.XRHand\.Left\) \? __Rewind\.Opaque<long>\("__frame\(\)"\) : __Rewind\.Opaque<long>\("__frame\(\)"\)\);\n){2}(?:\t\t\t[^\n]*\n)*?\t\t\t_twoHandOffsetCacheR\.rotation = new Quaternion\([^\n]*\n)"#,
    )?;
    let mut matches = Vec::new();
    let mut pos = 0usize;
    while let Ok(Some(c)) = rx.captures_from_pos(&s, pos) {
        let m0 = c.get(0).unwrap();
        let hand = c.get(1).unwrap().as_str().to_string();
        let m2 = c.get(2).unwrap();
        matches.push((
            m0.start(),
            m2.start(),
            m2.end(),
            hand,
            m2.as_str().to_string(),
        ));
        pos = m0.end().max(pos + 1);
    }
    if matches.len() != 1 {
        bail!("235: offset cache x{}", matches.len());
    }
    let (m_start, r_start, r_end, hand, region) = matches.pop().unwrap();

    let lg_re = Regex::new(&format!(
        r"\t\t\tGrip (\w+) = \(\({} != Input\.XRHand\.Left\) \? _heldGrip1 : _heldGrip0\);\n",
        regex::escape(&hand)
    ))?;
    let lgs: Vec<_> = lg_re.captures_iter(&region).collect();
    if lgs.len() != 1 {
        bail!("235: the left-grip select x{}", lgs.len());
    }
    let lg0 = lgs[0].get(1).unwrap().as_str().to_string();
    let rg = format!("\t\t\t_twoHandOffsetCacheRGrip = (({hand} != Input.XRHand.Left) ? _heldGrip0 : _heldGrip1);\n");
    let lg_store = format!("\t\t\t_twoHandOffsetCacheLGrip = {lg0};\n");
    if region.matches(&lg_store).count() != 1 || region.matches(&rg).count() != 1 {
        bail!("235: the grip stores are not in the offset cache block");
    }

    let rest = lg_re
        .replace_all(&region, NoExpand(""))
        .replace(&lg_store, "")
        .replace(&rg, "");
    let line_ok_re = Regex::new(
        r#"^\t\t\t(?:long \w+ = [^\n]*__Rewind\.Opaque<long>\("__(?:frame\(\)|load8)[^\n]*|_twoHandOffsetCache[LR]\.(?:position|rotation)(?:\.[xyz])? = [^\n]*)$"#,
    )?;
    for line in rest.lines() {
        if !line_ok_re.is_match(line) {
            let preview: String = line.trim().chars().take(60).collect();
            bail!("235: unexpected statement in the offset cache block: {preview}");
        }
    }

    let g0 = s[..m_start]
        .rfind("Quaternion.Inverse(_grip0HoldPose.rotation)")
        .ok_or_else(|| anyhow::anyhow!("235: the two hold poses x0"))?;
    let poses_re = Regex::new(r"(?m)^\t\t\t(\w+) = new Pose\(\w+, \w+\);\n")?;
    let poses: Vec<_> = poses_re.captures_iter(&s[g0..m_start]).collect();
    if poses.len() != 2 {
        bail!("235: the two hold poses x{}", poses.len());
    }
    let p0 = poses[0].get(0).unwrap();
    let p1 = poses[1].get(0).unwrap();
    let between = &s[g0 + p0.end()..g0 + p1.start()];
    if !between.contains("_grip1HoldPose.position") || between.contains("_grip0HoldPose.position") {
        bail!("235: the second hold pose is not built from _grip1HoldPose");
    }
    let pose_g0 = poses[0].get(1).unwrap().as_str();
    let pose_g1 = poses[1].get(1).unwrap().as_str();

    let new_block = format!(
        "\t\t\tGrip {lg0} = (({hand} != Input.XRHand.Left) ? _heldGrip1 : _heldGrip0);\n\
\t\t\t_twoHandOffsetCacheL = (({hand} != Input.XRHand.Left) ? {pose_g1} : {pose_g0}); {TAG}: x8 = Left ? sp+0x150 (grip0) : sp+0x130 (grip1)\n\
\t\t\t_twoHandOffsetCacheLGrip = {lg0};\n\
{}\n\
\t\t\t_twoHandOffsetCacheR = (({hand} != Input.XRHand.Left) ? {pose_g0} : {pose_g1}); {TAG}: x24 = Left ? sp+0x130 (grip1) : sp+0x150 (grip0)\n",
        rg.trim_end_matches('\n')
    );

    let out = format!("{}{}{}", &s[..r_start], new_block, &s[r_end..]);
    tree.set(P, out);
    Ok((0,
        "235: FirearmAiming.ApplyAiming two-hand offset cache".into(),
    ))
}
