use crate::lib_helpers::block_end;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Result};
use regex::{NoExpand, Regex};

const P: &str = "Footlong/Footlong/MeleeWeapon.cs";
const TAG: &str = "// REPAIRED (port/REPAIRS.md #280)";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    if !tree.exists(P) {
        return Ok((0, "280: Footlong not in this tree".into()));
    }
    let s = tree.get(P).unwrap().to_string();
    if s.contains(TAG) {
        return Ok((0, "280: already applied".into()));
    }

    let sig_re = Regex::new(r"\n\t\tprivate void OnCollisionEnter\(Collision collision\)\n\t\t\{\n")?;
    let ms: Vec<_> = sig_re.find_iter(&s).collect();
    if ms.len() != 1 {
        bail!("280: OnCollisionEnter x{}", ms.len());
    }
    let m0 = ms[0].end() - 1;
    let brace = ms[0].start()
        + s[ms[0].start()..]
            .find('{')
            .ok_or_else(|| anyhow::anyhow!("280: missing opening brace"))?;
    let m1 = block_end(&s, brace)?;
    let mut body = s[m0..m1].to_string();

    let scf_re = Regex::new(
        r#"\t\t\t(IL_\w+):\n\t\t\t__Rewind\.Effect\("__StackCheckFail\(\)"\);\n\t\t\t__Rewind\.Effect\("__noreturn\(\)"\);\n\t\t\treturn;\n"#,
    )?;
    let scfs: Vec<_> = scf_re.captures_iter(&body).collect();
    if scfs.len() != 1 {
        bail!("280: stack-check block x{}", scfs.len());
    }
    let scf = scfs[0].get(1).unwrap().as_str().to_string();

    // 1. the method-level null paths: canary compare + jump to the stack-check block -> the NRE the game raises
    let nulls_re = Regex::new(&format!(
        r"\t\t\tif \(\d+L == (\w+)\)\n\t\t\t\{{\n\t\t\t\tthrow new NullReferenceException\(\);\n\t\t\t\}}\n\t\t\tgoto {scf_esc};\n",
        scf_esc = regex::escape(&scf)
    ))?;
    let n_cnt = nulls_re.find_iter(&body).count();
    if n_cnt != 1 {
        bail!("280: null paths x{n_cnt}");
    }
    let null_repl = format!(
        "\t\t\tthrow new NullReferenceException(); {TAG}: stack-protector check (canary intact) then bl 0x48A13D8\n"
    );
    body = nulls_re.replace_all(&body, NoExpand(&null_repl)).into_owned();

    // 2. the pooled block, at any indentation: Get(out value) + try/catch -> using; then the finally and stack-check blocks
    let get_re = crate::lib_helpers::compile_fancy(
        r"(\t+)CollectionPool<List<IGetBluntHit>, IGetBluntHit>\.Get\(out value\);\n\1try\n\1\{\n",
    )?;
    let mut gs = Vec::new();
    let mut pos = 0usize;
    while let Ok(Some(c)) = get_re.captures_from_pos(&body, pos) {
        let m = c.get(0).unwrap();
        gs.push((m.start(), m.end(), c.get(1).unwrap().as_str().to_string()));
        pos = m.end().max(pos + 1);
    }
    if gs.len() != 1 {
        bail!("280: pooled block x{}", gs.len());
    }
    let (i, g_end, ind) = gs.pop().unwrap();
    let try_end = block_end(&body, g_end - 2)?;

    let ind_esc = regex::escape(&ind);
    let c_re = Regex::new(&format!(
        r"^\n{ind_esc}catch \(Exception\)\n{ind_esc}\{{\n{ind_esc}\tgoto (IL_\w+);\n{ind_esc}\}}\n{ind_esc}goto (IL_\w+);\n"
    ))?;
    let c = c_re
        .captures(&body[try_end..])
        .ok_or_else(|| anyhow::anyhow!("280: catch (Exception) and the fall-through after the pooled try not found"))?;
    let c_end = try_end + c.get(0).unwrap().end();
    let fin = c.get(1).unwrap().as_str().to_string();
    if c.get(2).unwrap().as_str() != scf {
        bail!("280: the try does not fall through to the stack-check block");
    }

    let trybody = &body[i..try_end];
    let get_comp_re = Regex::new(r"\w+\.GetComponents\(value\);")?;
    let blunt_hit_re = Regex::new(r"\.BluntHit\((?:\(BluntHitSummary\)\w+|bluntHitSummary)\);")?;
    if get_comp_re.find_iter(trybody).count() != 2 || blunt_hit_re.find_iter(trybody).count() != 1 {
        bail!("280: the pooled try is not the GetComponents / BluntHit loop");
    }
    let summary_re = Regex::new(r"\bBluntHitSummary bluntHitSummary = new BluntHitSummary\b")?;
    if !summary_re.is_match(&body[..i]) {
        bail!("280: the BluntHitSummary built by #069 (bluntHitSummary) is not before the pooled block");
    }

    let fin_re = Regex::new(&format!(
        r#"\t\t\t{fin_esc}:\n\t\t\t__Rewind\.Effect\("__native_0x40F4194\(__frame\(\)[^\n]*"\);\n\t\t\tgoto (IL_\w+);\n"#,
        fin_esc = regex::escape(&fin)
    ))?;
    let fs: Vec<_> = fin_re.captures_iter(&body).collect();
    if fs.len() != 1 {
        bail!(
            "280: the finally block {fin} is not the PooledObject.Dispose helper (0x40F4194) x{}",
            fs.len()
        );
    }
    let impulse = fs[0].get(1).unwrap().as_str().to_string();
    let impulse_re = Regex::new(&format!(
        r"\t\t\t{imp_esc}:\n\t\t\tExtraCollisionImpulse\(collision, Rigidbody, extraImpulse\);\n",
        imp_esc = regex::escape(&impulse)
    ))?;
    if !impulse_re.is_match(&body) {
        bail!("280: ExtraCollisionImpulse after the finally ({impulse}) not found");
    }

    let u = format!("{ind}\t");
    let using_block = format!(
        "{ind}using (CollectionPool<List<IGetBluntHit>, IGetBluntHit>.Get(out value)) {TAG}: the finally 0x4103064 (v200584) is PooledObject.Dispose + rethrow\n\
{ind}{{\n\
{u}collision.collider.GetComponents(value);\n\
{u}if (value.Count == 0 && collision.rigidbody != null)\n\
{u}{{\n\
{u}\tcollision.rigidbody.GetComponents(value);\n\
{u}}}\n\
{u}for (int i = 0; i < value.Count; i++)\n\
{u}{{\n\
{u}\tvalue[i].BluntHit(bluntHitSummary); // REPAIRED (port/REPAIRS.md #069)\n\
{u}}}\n\
{ind}}}\n\
{ind}goto {impulse};\n"
    );
    body = format!("{}{using_block}{}", &body[..i], &body[c_end..]);
    body = fin_re.replace_all(&body, NoExpand("")).into_owned();
    body = scf_re.replace_all(&body, NoExpand("")).into_owned();
    for lbl in [&scf, &fin] {
        let lbl_re = Regex::new(&format!(r"\b{}\b", regex::escape(lbl)))?;
        if lbl_re.is_match(&body) {
            bail!("280: {lbl} is still in the method");
        }
    }

    // 3. the note: every part it lists is repaired (#069 the frame copies, this patch the rest)
    let note_re = Regex::new(
        r#"\t\t\t__Rewind\.Note\("\d+ part\(s\) of this method were not recovered: runtime helper Memset not translated;[^"\n]*"\);\n"#,
    )?;
    let note_cnt = note_re.find_iter(&body).count();
    if note_cnt != 1 {
        bail!("280: note x{note_cnt}");
    }
    body = note_re.replace_all(&body, NoExpand("")).into_owned();
    if body.contains("__Rewind.") {
        bail!("280: Rewind placeholders left in OnCollisionEnter (#069 frame copies missing?)");
    }

    let out = format!("{}{body}{}", &s[..m0], &s[m1..]);
    tree.set(P, out);
    Ok((0,
        "280: MeleeWeapon.OnCollisionEnter pooled blunt-hit list".into(),
    ))
}
