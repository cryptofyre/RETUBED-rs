use crate::lib_helpers::{resolve_or_literal, resolve_required};
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Context, Result};

const DIR: &str = "Footlong.Ballistics/Footlong/Ballistics/";

fn sub(
    tree: &mut SourceTree,
    rel: &str,
    old_spec: &str,
    new_text: &str,
    count: usize,
    done: &mut i32,
) -> Result<()> {
    let path = format!("{DIR}{rel}");
    let s = tree
        .get(&path)
        .with_context(|| format!("045: missing {path}"))?
        .to_string();
    let old = resolve_or_literal(&s, old_spec)?;
    if s.contains(new_text) && !s.contains(&old) {
        return Ok(());
    }
    let n = s.matches(&old).count();
    if n != count {
        let preview: String = old_spec.chars().take(80).collect();
        bail!("045: {rel}: anchor found {n}x (want {count}): {preview:?}");
    }
    tree.set(path, s.replace(&old, new_text));
    *done += 1;
    Ok(())
}

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let mut done = 0i32;

    sub(
        tree,
        "GatherAllNewEvents.cs",
        "A1:238:5:0:249:9c7c8a7b80829f5a:4b877ed0bcbb3ac4f70767f2:4b877ed0bcbb3ac4f70767f2",
        "\t\t\tNativeList<NativeArray<ProjectileEvent>> nativeList = __query_703050514_1.GetSingleton<Singleton>().Events; // REPAIRED (port/REPAIRS.md #045): one-field singleton held in a register\n\t\t\tnativeList.Dispose();",
        1,
        &mut done,
    )?;

    sub(
        tree,
        "InfoTrailExtractionSystem.cs",
        "A1:510:1:5:117:d4dea16d0cf91e5d:d4dea16d0cf91e5d448ef59f:b78f03f6fd156545c4448020",
        "DynamicBuffer<TrailEventMarker> dynamicBuffer = tuple.Item3; // REPAIRED (port/REPAIRS.md #045): inlined copy",
        1,
        &mut done,
    )?;

    sub(
        tree,
        "ProjectileResolveSystem.cs",
        "A1:250:2:0:236:1986174c4e64388c:c11916b5a89efc2a789c217a:c11916b5a89efc2a789c217a",
        "\t\t\t__Rewind.Note(\"3 part(s) of this method were not recovered: runtime helper Memcpy not translated; Frame value used as data (%3646 Add); Frame value used as data (%3657 Add)\");\n\t\t\tbatch = default; // REPAIRED (port/REPAIRS.md #045): the out parameter was only assigned field by field\n\t\t\tProjectileEnvironment projectileEnvironment = default;",
        1,
        &mut done,
    )?;
    sub(
        tree,
        "ProjectileResolveSystem.cs",
        "A1:289:2:0:92:bec2607e8d5998f0:1dc031b0563b4ca5e04ce071:1dc031b0563b4ca5e04ce071",
        "\t\t\t// REPAIRED (port/REPAIRS.md #045): the job's leading 88 bytes, copied field by field (was a throwing Memcpy placeholder, left in until v200584)\n\t\t\tjobData.ChunkBaseEntityIndices = chunkBaseEntityIndices;\n\t\t\tjobData.ForwardCasts = forwardCasts;\n\t\t\tjobData.IntegratedPhase = integratedPhases;\n\t\t\tjobData.Environment = singleton;\n\t\t\tjobData.LayerMask = layerMask;",
        1,
        &mut done,
    )?;
    sub(
        tree,
        "ProjectileResolveSystem.cs",
        "A1:320:2:0:92:964391260cbfb4c9:8f8ce9167925e2d6ef44b3f2:8f8ce9167925e2d6ef44b3f2",
        "\t\t\t// REPAIRED (port/REPAIRS.md #045): the job's leading 68 bytes, copied field by field (was a throwing Memcpy placeholder, left in until v200584)\n\t\t\tjobData.ForwardHits = batch.ForwardHits;\n\t\t\tjobData.Integrated = batch.IntegratedPhases;\n\t\t\tjobData.ChunkBaseEntityIndices = batch.ChunkBaseEntityIndices;\n\t\t\tjobData.BackwardCasts = batch.BackwardCasts;\n\t\t\tjobData.LayerMask = layerMask;",
        1,
        &mut done,
    )?;
    sub(
        tree,
        "ProjectileResolveSystem.cs",
        "A1:388:2:0:118:9e105d97b2e8890a:06c9634fd072e5c6ecb79441:06c9634fd072e5c6ecb79441",
        "\t\t\t// REPAIRED (port/REPAIRS.md #045): the job's leading 72 bytes, copied field by field (was a throwing Memcpy placeholder, left in until v200584)\n\t\t\tjobData.ForwardHits = batch.ForwardHits;\n\t\t\tjobData.BackwardHits = batch.BackwardHits;\n\t\t\tjobData.IntegratedPhase = batch.IntegratedPhases;\n\t\t\tjobData.ChunkBaseEntityIndices = batch.ChunkBaseEntityIndices;\n\t\t\tjobData.EntityLinkLookup = singleton3.ObjectToReference;",
        1,
        &mut done,
    )?;

    sub(
        tree,
        "ProjectilePhysicsMoveSystem.cs",
        "A1:320:2:0:75:f1f2cd2aa65831c5:bb7d68f4e1d84b89b25dc4b3:bb7d68f4e1d84b89b25dc4b3",
        "\t\t\t\t\tulong num5 = (uint)span.Length;\n\t\t\t\t\tnint num6 = (nint)dynamicBuffer.GetUnsafePtr(); // REPAIRED (port/REPAIRS.md #045): Span's pointer",
        1,
        &mut done,
    )?;
    sub(
        tree,
        "ProjectilePhysicsMoveSystem.cs",
        "A1:325:1:6:66:09caf05a7e62411b:09caf05a7e62411b56378518:1f013bb9abb54fd60bb64ed7",
        "Collider collider = ((ProjectileMaterialStack*)num6)->Collider;",
        1,
        &mut done,
    )?;
    sub(
        tree,
        "ProjectilePhysicsMoveSystem.cs",
        "A1:351:4:0:159:936dc9f99fb77e17:ef1a3dc945d779621d62e1c7:ef1a3dc945d779621d62e1c7",
        "\t\t\t\t\t\t\t\t\t// REPAIRED (port/REPAIRS.md #045): TransformState read through raw offsets\n\t\t\t\t\t\t\t\t\tbool b = ((ProjectileMaterialStack*)num6)->TransformState.HasValue;\n\t\t\t\t\t\t\t\t\tif (b)\n\t\t\t\t\t\t\t\t\t{\n\t\t\t\t\t\t\t\t\t\tfloat4x5 = ((ProjectileMaterialStack*)num6)->TransformState.Value;",
        1,
        &mut done,
    )?;
    sub(
        tree,
        "ProjectilePhysicsMoveSystem.cs",
        "A1:396:2:0:93:e9a5f3932bbcc18b:77c872c8e8837908ca1a5282:77c872c8e8837908ca1a5282",
        "\t\t\t\t\t\t\t\t((ProjectileMaterialStack*)num6)->TransformState = value; // REPAIRED (port/REPAIRS.md #045)",
        1,
        &mut done,
    )?;

    let prs_path = format!("{DIR}ProjectileResolveSystem.cs");
    let s = tree
        .get(&prs_path)
        .with_context(|| format!("045: missing {prs_path}"))?
        .to_string();
    if !s.contains("ResizeUninitialized(length)") {
        let a_txt = resolve_required(
            &s,
            "A1:163:1:0:98:e51df623367b9843:e51df623367b9843f5612784:b5d2fb63a2934c9c55478fad",
            "045 ResizeScratch start",
        )?;
        let a = s
            .find(&a_txt)
            .ok_or_else(|| anyhow::anyhow!("045: ResizeScratch start not found"))?;
        let b_txt = resolve_required(
            &s,
            "A1:177:1:0:50:379e75f141861af4:379e75f141861af4d11766b6:379e75f141861af4d11766b6",
            "045 ResizeScratch end",
        )?;
        let b = s[a..]
            .find(&b_txt)
            .map(|d| a + d)
            .ok_or_else(|| anyhow::anyhow!("045: ResizeScratch end not found"))?;
        let s = format!(
            "{}\t\t\tstorage.ResizeUninitialized(length); // REPAIRED (port/REPAIRS.md #045): indirect generic call\n{}",
            &s[..a],
            &s[b..]
        );
        tree.set(prs_path, s);
        done += 1;
    }

    Ok((0, format!("045: {done} Ballistics repairs")))
}
