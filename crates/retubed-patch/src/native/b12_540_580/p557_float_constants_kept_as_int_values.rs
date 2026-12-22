use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Context, Result};
use regex::{Captures, Regex};

const TAG: &str = "// REPAIRED (port/REPAIRS.md #557)";

fn load(tree: &SourceTree, rel: &str) -> Option<String> {
    let s = tree.get(rel)?;
    if s.contains(TAG) {
        return None;
    }
    Some(s.to_string())
}

fn sub_exact<F>(s: &str, rel: &str, pattern: &str, expected: usize, repl: F) -> Result<String>
where
    F: Fn(&Captures<'_>) -> String,
{
    let re = Regex::new(pattern)?;
    let n = re.find_iter(s).count();
    if n != expected {
        bail!("557: {rel}: {pattern:?}: expected {expected}, found {n}");
    }
    Ok(re.replace_all(s, repl).into_owned())
}

fn retype(s: &str, rel: &str, name: &str, before: &str) -> Result<String> {
    let at = s
        .find(before)
        .with_context(|| format!("557: {rel}: {before:?} not found"))?;
    let re = Regex::new(&format!(r"\bint {};", regex::escape(name)))?;
    let last = re
        .find_iter(&s[..at])
        .last()
        .with_context(|| format!("557: {rel}: no declaration of {name} before {before:?}"))?;
    Ok(format!(
        "{}float {name}; {TAG}: a float all along (its bit patterns were kept as integer values){}",
        &s[..last.start()],
        &s[last.end()..]
    ))
}

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let mut done: Vec<&str> = Vec::new();

    // ---- GrabPoint.AlignShapeOffset: the two masked pi bit patterns of the flip rotation
    let rel = "Footlong/Footlong/GrabPoint.cs";
    if let Some(s) = load(tree, rel) {
        let s = sub_exact(
            &s,
            rel,
            r"new Vector3\(([^\n;]+?) & 0x40490FDB, ([^\n;]+?) & 0x40490FDB\)\);",
            1,
            |c| {
                format!(
                    "new Vector3(System.BitConverter.Int32BitsToSingle({} & 0x40490FDB), System.BitConverter.Int32BitsToSingle({} & 0x40490FDB))); {TAG}: the masks select the BITS of pi (a 180 degree flip) or 0",
                    &c[1], &c[2]
                )
            },
        )?;
        tree.set(rel.to_string(), s);
        done.push("GrabPoint flip");
    }

    // ---- RoomProfile.Entrance.Rotation: 3pi/2, pi, pi/2
    let rel = "Footlong/Footlong/PCG/RoomProfile.cs";
    if let Some(s) = load(tree, rel) {
        let s = retype(&s, rel, "num", "num = 1083624420;")?;
        let s = sub_exact(&s, rel, r"\bnum = 1083624420;", 1, |_| "num = 4.712389f;".to_string())?;
        let s = sub_exact(&s, rel, r"\bnum = 1078530011;", 1, |_| "num = 3.1415927f;".to_string())?;
        let s = sub_exact(&s, rel, r"\bnum = 1070141403;", 1, |_| "num = 1.5707964f;".to_string())?;
        tree.set(rel.to_string(), s);
        done.push("RoomProfile entrance yaw");
    }

    // ---- WearableMenuSlot.GetRotationAndFlatAxis: +-pi/2 in two locals
    let rel = "Footlong/Footlong/WearableMenuSlot.cs";
    if let Some(s) = load(tree, rel) {
        let s = retype(&s, rel, "num", "num = 1070141403;")?;
        let s = retype(&s, rel, "num2", "num2 = -1077342245;")?;
        let s = sub_exact(&s, rel, r"\bnum = 1070141403;", 1, |_| "num = 1.5707964f;".to_string())?;
        let s = sub_exact(&s, rel, r"\bnum = -1077342245;", 1, |_| "num = -1.5707964f;".to_string())?;
        let s = sub_exact(&s, rel, r"\bnum2 = 1070141403;", 1, |_| "num2 = 1.5707964f;".to_string())?;
        let s = sub_exact(&s, rel, r"\bnum2 = -1077342245;", 1, |_| "num2 = -1.5707964f;".to_string())?;
        tree.set(rel.to_string(), s);
        done.push("WearableMenuSlot turn");
    }

    // ---- Throwable: the multi-grab distance comparison
    let rel = "Footlong/Footlong/Throwable.cs";
    if let Some(s) = load(tree, rel) {
        let s = sub_exact(
            &s,
            rel,
            r"\(\(float\)\(long\)\(uint\)BitConverter\.SingleToInt32Bits\((\w+\.distSqr)\)\)\.CompareTo\(([^\n;]+?)\);",
            1,
            |c| {
                format!(
                    "{}.CompareTo({}); {TAG}: the distance itself (it only passed through an integer register)",
                    &c[1], &c[2]
                )
            },
        )?;
        tree.set(rel.to_string(), s);
        done.push("Throwable multi-grab sort");
    }

    // ---- AABB3.GetEdges: the twelfth edge's first corner
    let rel = "Footlong/Habrador_Computational_Geometry/AABB3.cs";
    if let Some(s) = load(tree, rel) {
        let s = sub_exact(
            &s,
            rel,
            r"(\.p1 = new MyVector3\(x, y, )num5\);",
            1,
            |c| format!("{}BitConverter.Int32BitsToSingle(num5)); {TAG}", &c[1]),
        )?;
        tree.set(rel.to_string(), s);
        done.push("AABB3 edge");
    }

    // ---- MeleeBlade.OnDrawGizmosSelected (editor only)
    let rel = "Footlong/Footlong/MeleeBlade.cs";
    if let Some(s) = load(tree, rel) {
        let s = retype(&s, rel, "num8", "num8 = 1070141403;")?;
        let s = sub_exact(&s, rel, r"\bnum8 = 1070141403;", 1, |_| "num8 = 1.5707964f;".to_string())?;
        let s = sub_exact(&s, rel, r"\bnum8 = -1077342245;", 1, |_| "num8 = -1.5707964f;".to_string())?;
        tree.set(rel.to_string(), s);
        done.push("MeleeBlade gizmo");
    }

    let msg = if done.is_empty() {
        "nothing to do".to_string()
    } else {
        done.join(", ")
    };
    Ok((0, format!("557: float constants kept as integer values: {msg}")))
}
