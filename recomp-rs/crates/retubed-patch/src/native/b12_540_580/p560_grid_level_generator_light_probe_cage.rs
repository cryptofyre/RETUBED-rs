use crate::lib_helpers::block_end;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Context, Result};
use regex::{NoExpand, Regex};

const P: &str = "Footlong/Footlong/PCG/GridLevelGenerator.cs";
const TAG: &str = "// REPAIRED (port/REPAIRS.md #560)";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let Some(orig) = tree.get(P) else {
        return Ok((0, "560: GridLevelGenerator not in the tree".to_string()));
    };

    let re_sm = Regex::new(r"private struct CG_CreateLightProbes_d__\d+ : IAsyncStateMachine")?;
    let ms: Vec<_> = re_sm.find_iter(orig).collect();
    if ms.len() != 1 {
        bail!("560: CreateLightProbes state machine x{}", ms.len());
    }
    let a = ms[0].start();
    let open = orig[ms[0].end()..]
        .find('{')
        .map(|d| ms[0].end() + d)
        .context("560: CreateLightProbes state machine missing opening brace")?;
    let b = block_end(orig, open)?;
    let body = &orig[a..b];
    if body.contains(TAG) {
        return Ok((0, "560: already applied".to_string()));
    }

    let re_pass = Regex::new(
        r"(?m)^([ \t]*)float (\w+);\n[ \t]*long (\w+);\n[ \t]*float (\w+);\n[ \t]*long (\w+);\n[ \t]*if \((\w+) >= 1\)[ \t]*\n",
    )?;
    let Some(caps) = re_pass.captures(body) else {
        bail!("560: the bounds pass (float / long / float / long, if (count >= 1)) not found");
    };
    let m0 = caps.get(0).unwrap();
    let ind = caps.get(1).unwrap().as_str();
    let ez = caps.get(2).unwrap().as_str();
    let exy = caps.get(3).unwrap().as_str();
    let cz = caps.get(4).unwrap().as_str();
    let cxy = caps.get(5).unwrap().as_str();
    let count = caps.get(6).unwrap().as_str();

    let i1 = body[m0.end()..]
        .find('{')
        .map(|d| m0.end() + d)
        .context("560: missing if block opening brace")?;
    let e1 = block_end(body, i1)?;

    let re_else = Regex::new(r"\A\s*else\s*")?;
    let Some(m2) = re_else.find(&body[e1..]) else {
        bail!("560: the bounds pass has no else branch");
    };
    let else_brace = e1 + m2.end();
    if body.as_bytes().get(else_brace) != Some(&b'{') {
        bail!("560: the bounds pass has no else branch");
    }
    let e2 = block_end(body, else_brace)?;

    let loop_txt = &body[i1..e1];
    let other = &body[else_brace..e2];

    let re_mistyped = Regex::new(r"\bfloat \w+ = \(long\)\(")?;
    if !re_mistyped.is_match(loop_txt) {
        bail!("560: the bounds pass has no float register pair typed as float (shape changed?)");
    }

    let re_arr = Regex::new(r"\b(\w+)\[\w+\]\.position\.z\b")?;
    let re_ez0 = Regex::new(&format!(r"\b{} = (\w+);", regex::escape(ez)))?;
    let re_cz0 = Regex::new(&format!(r"\b{} = (\w+);", regex::escape(cz)))?;
    let re_exy0 = Regex::new(&format!(
        r"\b{} = [^\n]*SingleToInt32Bits\((\w+) \* 0\.5f\)[^\n]*SingleToInt32Bits\((\w+) \* 0\.5f\)[^\n]*;",
        regex::escape(exy)
    ))?;
    let re_cxy0 = Regex::new(&format!(
        r"\b{} = [^\n]*SingleToInt32Bits\((\w+)\)[^\n]*SingleToInt32Bits\((\w+)\)[^\n]*;",
        regex::escape(cxy)
    ))?;

    let arr_cap = re_arr.captures(loop_txt);
    let ez0_cap = re_ez0.captures(other);
    let cz0_cap = re_cz0.captures(other);
    let exy0_cap = re_exy0.captures(other);
    let cxy0_cap = re_cxy0.captures(other);

    if arr_cap.is_none()
        || ez0_cap.is_none()
        || cz0_cap.is_none()
        || exy0_cap.is_none()
        || cxy0_cap.is_none()
    {
        bail!(
            "560: the bounds pass initial values not found ({} {} {} {} {})",
            arr_cap.is_some(),
            ez0_cap.is_some(),
            cz0_cap.is_some(),
            exy0_cap.is_some(),
            cxy0_cap.is_some()
        );
    }

    let arr = arr_cap.unwrap().get(1).unwrap().as_str();
    let ez0 = ez0_cap.unwrap().get(1).unwrap().as_str();
    let cz0 = cz0_cap.unwrap().get(1).unwrap().as_str();
    let exy0_c = exy0_cap.unwrap();
    let exy0_x = exy0_c.get(1).unwrap().as_str();
    let exy0_y = exy0_c.get(2).unwrap().as_str();
    let cxy0_c = cxy0_cap.unwrap();
    let cxy0_x = cxy0_c.get(1).unwrap().as_str();
    let cxy0_y = cxy0_c.get(2).unwrap().as_str();

    for v in [
        "CG_cageCx",
        "CG_cageCy",
        "CG_cageEx",
        "CG_cageEy",
        "CG_cageI",
        "CG_cageP",
    ] {
        let re_v = Regex::new(&format!(r"\b{v}\b"))?;
        if re_v.is_match(body) {
            bail!("560: {v} already used");
        }
    }

    let new_block = format!(
        "{ind}{TAG}: Bounds(probes[0].position, Vector3.zero), Encapsulate(every probe) - x / y were one register pair
{ind}float CG_cageCx = {cxy0_x};
{ind}float CG_cageCy = {cxy0_y};
{ind}float {cz} = {cz0};
{ind}float CG_cageEx = {exy0_x} * 0.5f;
{ind}float CG_cageEy = {exy0_y} * 0.5f;
{ind}float {ez} = {ez0};
{ind}for (int CG_cageI = 0; CG_cageI < {count}; CG_cageI++)
{ind}{{
{ind}\tVector3 CG_cageP = {arr}[CG_cageI].position;
{ind}\tfloat minX = CG_cageCx - CG_cageEx;
{ind}\tfloat minY = CG_cageCy - CG_cageEy;
{ind}\tfloat minZ = {cz} - {ez};
{ind}\tfloat maxX = CG_cageEx + CG_cageCx;
{ind}\tfloat maxY = CG_cageEy + CG_cageCy;
{ind}\tfloat maxZ = {ez} + {cz};
{ind}\tminX = (CG_cageP.x > minX) ? minX : CG_cageP.x;
{ind}\tminY = (CG_cageP.y > minY) ? minY : CG_cageP.y;
{ind}\tminZ = (minZ < CG_cageP.z) ? minZ : CG_cageP.z;
{ind}\tmaxX = (maxX > CG_cageP.x) ? maxX : CG_cageP.x;
{ind}\tmaxY = (maxY > CG_cageP.y) ? maxY : CG_cageP.y;
{ind}\tmaxZ = (maxZ > CG_cageP.z) ? maxZ : CG_cageP.z;
{ind}\tCG_cageEx = (maxX - minX) * 0.5f;
{ind}\tCG_cageEy = (maxY - minY) * 0.5f;
{ind}\t{ez} = (maxZ - minZ) * 0.5f;
{ind}\tCG_cageCx = minX + CG_cageEx;
{ind}\tCG_cageCy = minY + CG_cageEy;
{ind}\t{cz} = minZ + {ez};
{ind}}}"
    );

    let line0 = body[..m0.start()].rfind('\n').map_or(0, |k| k + 1);
    let mut rest = body[e2..].to_string();

    for (pair, lo, hi) in [
        (cxy, "CG_cageCx", "CG_cageCy"),
        (exy, "CG_cageEx", "CG_cageEy"),
    ] {
        let ep = regex::escape(pair);
        let re_hi = Regex::new(&format!(
            r"BitConverter\.Int32BitsToSingle\(\(int\)\(\(ulong\){ep} >> 32\)\)"
        ))?;
        let re_lo = Regex::new(&format!(
            r"BitConverter\.Int32BitsToSingle\(\(int\){ep}\)"
        ))?;
        let n_hi = re_hi.find_iter(&rest).count();
        rest = re_hi.replace_all(&rest, NoExpand(hi)).into_owned();
        let n_lo = re_lo.find_iter(&rest).count();
        rest = re_lo.replace_all(&rest, NoExpand(lo)).into_owned();
        if n_hi != 1 || n_lo != 1 {
            bail!("560: cage position: halves of {pair} read {n_lo} / {n_hi} times");
        }
        let re_pair = Regex::new(&format!(r"\b{ep}\b"))?;
        if re_pair.is_match(&rest) {
            bail!("560: {pair} still used after the cage position");
        }
    }

    let new_body = format!("{}{}{}", &body[..line0], new_block, rest);
    let re_ilspy = Regex::new(r"(?m)^[ \t]*//IL_\w+: Expected F4, but got I8[ \t]*\n")?;
    let n_notes = re_ilspy.find_iter(&new_body).count();
    let new_body = re_ilspy.replace_all(&new_body, NoExpand("")).into_owned();

    let s = format!("{}{}{}", &orig[..a], new_body, &orig[b..]);
    tree.set(P.to_string(), s);
    Ok((
        0,
        format!(
            "560: GridLevelGenerator.CreateLightProbes probe cage bounds re-lifted ({n_notes} ILSpy notes dropped)"
        ),
    ))
}
