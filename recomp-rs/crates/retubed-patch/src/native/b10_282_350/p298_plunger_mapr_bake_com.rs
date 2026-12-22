use crate::lib_helpers::replace_once;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Result};
use fancy_regex::Regex as FancyRegex;

const TAG: &str = "// REPAIRED (port/REPAIRS.md #298)";

fn remove_notes(s: &str, p: &str, note_prefixes: &[&str]) -> Result<String> {
    let mut lines: Vec<&str> = s.split('\n').collect();
    for &pre in note_prefixes {
        let hits: Vec<usize> = lines
            .iter()
            .enumerate()
            .filter_map(|(n, l)| l.trim_start_matches('\t').starts_with(pre).then_some(n))
            .collect();
        if hits.len() != 1 {
            let preview: String = pre.chars().take(60).collect();
            bail!("298: {p} note x{}: {preview}", hits.len());
        }
        lines.remove(hits[0]);
    }
    Ok(lines.join("\n"))
}

fn count_fancy(s: &str, re: &FancyRegex) -> usize {
    let mut count = 0usize;
    let mut pos = 0usize;
    while let Ok(Some(m)) = re.find_from_pos(s, pos) {
        count += 1;
        pos = m.end().max(pos + 1);
    }
    count
}

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let mut msgs = Vec::new();

    // 1. CertificationPlungerInteraction.Update dead zone
    let p1 = "Footlong/Footlong/CertificationPlungerInteraction.cs";
    if let Some(orig) = tree.get(p1) {
        if orig.contains(TAG) {
            msgs.push(format!("298: {p1} already applied"));
        } else {
            let re = crate::lib_helpers::compile_fancy(
                r#"\(System\.Math\.Abs\(0f - (\w+)\) <= 0\.2f\) \? 0f : \(\1 \+ BitConverter\.Int32BitsToSingle\(__Rewind\.Opaque<int>\("__load4\(\(\(conv\.u8\(!\(\(0f <= \(0f - \w+\)\)\)\) << 2\) \+ (\d+)L\)\)"\)\)\)\);\n"#,
            )?;
            let n = count_fancy(orig, &re);
            if n != 1 {
                bail!("298: {p1} x{n}");
            }
            let s = re
                .replace_all(orig, |caps: &fancy_regex::Captures| {
                    let m1 = &caps[1];
                    let addr: u64 = caps[2].parse().unwrap();
                    format!(
                        "(System.Math.Abs(0f - {m1}) <= 0.2f) ? 0f : ({m1} + ((!(0f <= 0f - {m1})) ? -0.2f : 0.2f))); {TAG}: table 0x{addr:X} = {{0.2f, -0.2f}}, index (0 - t < 0)\n"
                    )
                })
                .into_owned();
            let s = remove_notes(
                &s,
                p1,
                &["__Rewind.Note(\"1 part(s) of this method were not recovered: load: address without a typed base\");"],
            )?;
            tree.set(p1, s);
            msgs.push("298: CertificationPlungerInteraction.Update dead zone".into());
        }
    } else {
        msgs.push(format!("298: {p1} not in this tree"));
    }

    // 2. Mapr.UpdateDisplay sprites
    let p2 = "Footlong/Footlong/Mapr.cs";
    if let Some(orig) = tree.get(p2) {
        if orig.contains(TAG) {
            msgs.push(format!("298: {p2} already applied"));
        } else {
            let re1 = crate::lib_helpers::compile_fancy(
                r#"(\t+)(\w+) = __Rewind\.Opaque<Sprite>\("__load8\(\(\w+ \+ 32L\)\)"\);\n\t+goto (IL_\w+);\n"#,
            )?;
            let n1 = count_fancy(orig, &re1);
            if n1 != 1 {
                bail!("298: {p2} x{n1}: join");
            }
            let mut sprite = String::new();
            let caps1 = re1.captures(orig)?.unwrap();
            sprite.push_str(&caps1[2]);
            let s = re1
                .replace_all(orig, |caps: &fancy_regex::Captures| {
                    format!(
                        "{}goto {}; {TAG}: the element load (array + i * 8 + 0x20) is in the two branches\n",
                        &caps[1], &caps[3]
                    )
                })
                .into_owned();

            let re2 = crate::lib_helpers::compile_fancy(
                r"ref Sprite (\w+) = ref (\w+)\[(Math\.Mod\(\(int\)\w+, noiseSprites\.Length\)) \+ -4\];\n",
            )?;
            let n2 = count_fancy(&s, &re2);
            if n2 != 1 {
                bail!("298: {p2} x{n2}: noiseSprites");
            }
            let s = re2
                .replace_all(&s, |caps: &fancy_regex::Captures| {
                    format!(
                        "{sprite} = {}[{}]; {TAG}: 0x4EAD140..0x4EAD158\n",
                        &caps[2], &caps[3]
                    )
                })
                .into_owned();

            let re3 = crate::lib_helpers::compile_fancy(
                r"(?<=\t)\w+ = ref (\w+)\[((\w+) - \3 / (\w+) \* \4) \+ -4\];\n",
            )?;
            let n3 = count_fancy(&s, &re3);
            if n3 != 1 {
                bail!("298: {p2} x{n3}: loadingSprites");
            }
            let s = re3
                .replace_all(&s, |caps: &fancy_regex::Captures| {
                    format!(
                        "{sprite} = {}[{}]; {TAG}: 0x4EAD1E8..0x4EAD1FC\n",
                        &caps[1], &caps[2]
                    )
                })
                .into_owned();

            let s = remove_notes(
                &s,
                p2,
                &["__Rewind.Note(\"2 part(s) of this method were not recovered: load: indexed access through a ref; address computation: indexed access through a ref\");"],
            )?;
            tree.set(p2, s);
            msgs.push("298: Mapr.UpdateDisplay sprites".into());
        }
    } else {
        msgs.push(format!("298: {p2} not in this tree"));
    }

    // 3. MaterialSwapWhenBaking.UpdateMat
    let p3 = "Footlong/Footlong/MaterialSwapWhenBaking.cs";
    if let Some(orig) = tree.get(p3) {
        if orig.contains(TAG) {
            msgs.push(format!("298: {p3} already applied"));
        } else {
            let s = replace_once(
                orig,
                "\t\t\t\t\tsharedMaterials[materialIndex] = __Rewind.Opaque<Material>(\"__load8(__address(__reference_arithmetic((this + (!(this.bakingReflections) ? (!(this.baking) ? 32L : 48L) : 56L)))))\");\n",
                &format!(
                    "\t\t\t\t\tsharedMaterials[materialIndex] = ((!bakingReflections) ? ((!baking) ? defaultMaterial : bakeMaterial) : reflectionBakeMaterial); {TAG}: this + 0x20 / 0x30 / 0x38\n"
                ),
                "298: MaterialSwapWhenBaking.UpdateMat",
            )?;
            let s = remove_notes(
                &s,
                p3,
                &["__Rewind.Note(\"3 part(s) of this method were not recovered: load: indexed access into Footlong.MaterialSwapWhenBaking;"],
            )?;
            tree.set(p3, s);
            msgs.push("298: MaterialSwapWhenBaking.UpdateMat".into());
        }
    } else {
        msgs.push(format!("298: {p3} not in this tree"));
    }

    // 4. PhysicsUtility.CenterOfMass metadata flag
    let p4 = "Footlong/Footlong/PhysicsUtility.cs";
    if let Some(orig) = tree.get(p4) {
        if orig.contains(TAG) {
            msgs.push(format!("298: {p4} already applied"));
        } else {
            let re = crate::lib_helpers::compile_fancy(
                r#"(\t+)__Rewind\.Effect\("__store1\(conv\.u8\(m\d+\), 1\)"\);\n\t+(\w+ = \w+;)\n"#,
            )?;
            let n = count_fancy(orig, &re);
            if n != 1 {
                bail!("298: {p4} x{n}");
            }
            let s = re
                .replace_all(orig, |caps: &fancy_regex::Captures| {
                    format!(
                        "{}{} {TAG}: the removed store was IL2CPP's metadata-init flag (0x4E028EC..0x4E028FC)\n",
                        &caps[1], &caps[2]
                    )
                })
                .into_owned();
            let s = remove_notes(
                &s,
                p4,
                &["__Rewind.Note(\"4 part(s) of this method were not recovered: load: absolute address 0x"],
            )?;
            tree.set(p4, s);
            msgs.push("298: PhysicsUtility.CenterOfMass metadata flag".into());
        }
    } else {
        msgs.push(format!("298: {p4} not in this tree"));
    }

    Ok((0, msgs.join("; ")))
}
