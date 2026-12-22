use crate::lib_helpers::{replace_method, replace_method_anchored, resolve_required};
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Context, Result};
use regex::Regex;

const TAG: &str = "REPAIRED (port/REPAIRS.md #031)";
const DIR: &str = "FootlongAI/Footlong/AI/";

const PROCESS_INST_ANCHOR: &str =
    "A1:160:1:3:96:be7cbb66d31eb3b3:be7cbb66d31eb3b3d100d41d:0343e9c325a7517b024ec972";
const RUN_ANCHOR: &str =
    "A1:320:1:2:32:4be2ab16484a8e31:4be2ab16484a8e31e24b83dd:a34a53f134ff9c2486ab2734";
const MARK_RESOLVE_ANCHOR: &str =
    "A1:73:1:5:125:530c3e6a8a3481c9:530c3e6a8a3481c9f6d85d03:a645a76cda865488ec2ae36a";
const MARK_LOOP_ANCHOR: &str =
    "A1:217:3:0:107:5ce034a1b8d0305e:badaeff8925870f1563dd5ca:badaeff8925870f1563dd5ca";
const GIZMOS_START_ANCHOR: &str =
    "A1:42:2:0:59:9d7bde1c7bceccdf:769cf690f764296c33b0766e:769cf690f764296c33b0766e";
const GIZMOS_END_ANCHOR: &str =
    "A1:66:1:0:31:4ac50dcd067d740b:4ac50dcd067d740b3b67180f:4ac50dcd067d740b3b67180f";

fn edit<F>(tree: &mut SourceTree, rel: &str, done: &mut i32, f: F) -> Result<()>
where
    F: FnOnce(&str) -> Result<String>,
{
    let path = format!("{DIR}{rel}");
    let s = tree
        .get(&path)
        .with_context(|| format!("031: missing {path}"))?
        .to_string();
    if s.contains(TAG) {
        return Ok(());
    }
    let t = f(&s)?;
    if t == s || !t.contains(TAG) {
        bail!("031: {rel} validation failed");
    }
    tree.set(path, t);
    *done += 1;
    Ok(())
}

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let mut done = 0i32;

    edit(tree, "CortexQuery_4.cs", &mut done, |s| {
        let exec = format!(
            "\t\t\t// {TAG}: fully-shared generic body rebuilt (see the patch docstring)\n\t\t\tpublic void Execute()\n\t\t\t{{\n\t\t\t\tEntity source = Manager.HasComponent<Parent>(Sensor) ? Manager.GetComponentData<Parent>(Sensor).Value : Sensor;\n\t\t\t\tforeach (KVPair<Entity, UnsafeList<Observation>> item in Database)\n\t\t\t\t{{\n\t\t\t\t\tProcessInst(item.Key, item.Value, source);\n\t\t\t\t}}\n\t\t\t\tFinisher.Finish(Manager, Results);\n\t\t\t}}"
        );
        let s = replace_method(s, r"public unsafe void Execute\(\)", &exec)?;
        let s = replace_method_anchored(
            &s,
            PROCESS_INST_ANCHOR,
            r#"			[MethodImpl((MethodImplOptions)256)]
			private void ProcessInst(Entity ent, UnsafeList<Observation> observations, Entity source)
			{
				if (!Manager.Exists(ent) || (!Manager.IsComponentEnabled<AIEntity>(ent) && !Manager.HasComponent<AIEvent>(ent)))
				{
					return;
				}
				if (!EntityFilter.Include(Manager, source, Sensor, ent))
				{
					return;
				}
				int start = Results.TotalEvents;
				foreach (Observation evt in observations)
				{
					if (!(ElapsedTime < evt.Time) && ObsFilter.Include(Manager, source, Sensor, evt))
					{
						Results.Add(evt);
					}
				}
				int count = Results.TotalEvents - start;
				if (count != 0)
				{
					ObsResults obsResults = Results.ObsResFrom(new Inds(start, count));
					if (ResultFilter.Include(Manager, source, Sensor, obsResults))
					{
						Results.CommitResult(start, count);
					}
					else
					{
						Results.ResetLen(start);
					}
				}
			}"#,
            "031 ProcessInst",
        )?;
        replace_method_anchored(
            &s,
            RUN_ANCHOR,
            r#"		public QueryResults Run()
		{
			World world = AISystem.Instance.World;
			JobInst.Results = new QueryResults(world.UpdateAllocator.ToAllocator);
			Job job = JobInst;
			job.Run();
			return job.Results;
		}"#,
            "031 Run",
        )
    })?;

    edit(tree, "MarkEventsDead.cs", &mut done, |s| {
        let old_res = Regex::new(
            r"\t+ulong\* ptr = enabledMask\.EnableBit\.m_Ptr;\n\t+int\* ptrChunkDisabledCount = enabledMask\.m_PtrChunkDisabledCount;\n",
        )?;
        let m = old_res
            .find(s)
            .ok_or_else(|| anyhow::anyhow!("031: Resolve anchor"))?;
        let s = format!("{}{}", &s[..m.start()], &s[m.end()..]);

        let resolve_old = resolve_required(&s, MARK_RESOLVE_ANCHOR, "031 MarkEventsDead Resolve")?;
        let s = s.replace(
            &resolve_old,
            &format!("result.item1_EnabledMask = enabledMask; // {TAG}"),
        );

        let loop_old = resolve_required(&s, MARK_LOOP_ANCHOR, "031 MarkEventsDead loop")?;
        let a = s
            .find(&loop_old)
            .ok_or_else(|| anyhow::anyhow!("031: MarkEventsDead loop start not found"))?;
        let b = s[a..]
            .find("\t\t\t}\n\t\t}\n")
            .map(|d| a + d)
            .ok_or_else(|| anyhow::anyhow!("031: MarkEventsDead loop end not found"))?;
        Ok(format!(
            "{}\t\t\twhile (enumerator2.MoveNext())\n\t\t\t{{\n\t\t\t\t// REPAIRED (port/REPAIRS.md #031): the type-handle local was reused as scratch for this copy\n\t\t\t\t(EnabledRefRW<AIEntity>, AIEvent) current = enumerator2.Current;\n\t\t\t\tEnabledRefRW<AIEntity> enabledRefRW = current.Item1;\n\t\t\t\tenabledRefRW.ValueRW = false;\n{}",
            &s[..a],
            &s[b..]
        ))
    })?;

    edit(tree, "AIGizmos.cs", &mut done, |s| {
        let start = resolve_required(s, GIZMOS_START_ANCHOR, "031 AIGizmos start")?;
        let a = s
            .find(&start)
            .ok_or_else(|| anyhow::anyhow!("031: AIGizmos start not found"))?;
        let end = resolve_required(s, GIZMOS_END_ANCHOR, "031 AIGizmos end")?;
        let b = s[a..]
            .find(&end)
            .map(|d| a + d)
            .ok_or_else(|| anyhow::anyhow!("031: AIGizmos end not found"))?;
        Ok(format!(
            "{}\t\t\tpoints = new ReadOnlySpan<Vector3>(_lines, 0, _lineCount); // {TAG}: inlined span constructor\n{}",
            &s[..a],
            &s[b..]
        ))
    })?;

    Ok((0, format!("031: {done} files")))
}
