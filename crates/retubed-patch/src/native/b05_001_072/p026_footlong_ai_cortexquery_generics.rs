use crate::lib_helpers::{replace_method, replace_method_anchored};
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Context, Result};
use regex::{Captures, Regex};

const TAG: &str = "REPAIRED (port/REPAIRS.md #026)";
const DIR: &str = "FootlongAI/Footlong/AI/";

const QR_OBS_RES_FROM: &str =
    "A1:119:1:2:41:c928ca76efc82eb5:c928ca76efc82eb5b5efb563:20988096d5b4b0d84eb191a1";
const QR_SORT: &str =
    "A1:59:1:2:46:0582e1a47db9fc50:0582e1a47db9fc50de21af59:b71091a66cd9af114c179657";
const SORTER_CTOR: &str =
    "A1:12:1:2:61:8c065063dfdf64fd:8c065063dfdf64fd81928fba:bfd3c10313f6419a1f164d31";
const SORTER_COMPARE: &str =
    "A1:31:1:2:34:18f92f61bc1b932d:18f92f61bc1b932d2d2fdb86:6bce5e404e4eba108e9002c8";
const CQ_JOB_CTOR: &str =
    "A1:42:1:3:104:acf87ef155d321c9:acf87ef155d321c995e81d26:7e7f17b553cf06cef918c901";
const SENSOR_QUERY: &str =
    "A1:360:1:2:98:3c6f1c545475c6f9:3c6f1c545475c6f9e5ea3849:42453bdc2d2c1967283d70b1";

fn edit<F>(tree: &mut SourceTree, rel: &str, done: &mut i32, f: F) -> Result<()>
where
    F: FnOnce(&str) -> Result<String>,
{
    let path = format!("{DIR}{rel}");
    let s = tree
        .get(&path)
        .with_context(|| format!("026: missing {path}"))?
        .to_string();
    if s.contains(TAG) {
        return Ok(());
    }
    let t = f(&s)?.replace("using Unity.IL2CPP.Metadata;\n", "");
    if t == s || !t.contains(TAG) || t.contains("Il2CppFullyShared") {
        bail!("026: {rel} validation failed");
    }
    tree.set(path, t);
    *done += 1;
    Ok(())
}

fn combinators(s: &str, ts: &str) -> Result<String> {
    let s = replace_method(
        s,
        &format!(r"public unsafe static QueryAnd<TA, TB, {ts}> And<TA, TB>"),
        &format!(
            "\t\t// {TAG}: fully-shared generic body rebuilt\n\t\t[MethodImpl((MethodImplOptions)256)]\n\t\tpublic static QueryAnd<TA, TB, {ts}> And<TA, TB>(this TA a, in TB b) where TA : struct, IQueryFilter<{ts}> where TB : struct, IQueryFilter<{ts}>\n\t\t{{\n\t\t\treturn new QueryAnd<TA, TB, {ts}>(in a, in b);\n\t\t}}"
        ),
    )?;
    let s = replace_method(
        &s,
        &format!(r"public unsafe static QueryOr<TA, TB, {ts}> Or<TA, TB>"),
        &format!(
            "\t\t[MethodImpl((MethodImplOptions)256)]\n\t\tpublic static QueryOr<TA, TB, {ts}> Or<TA, TB>(this TA a, in TB b) where TA : struct, IQueryFilter<{ts}> where TB : struct, IQueryFilter<{ts}>\n\t\t{{\n\t\t\treturn new QueryOr<TA, TB, {ts}>(in a, in b);\n\t\t}}"
        ),
    )?;
    replace_method(
        &s,
        &format!(r"public unsafe static QueryNot<TA, {ts}> Not<TA>"),
        &format!(
            "\t\t[MethodImpl((MethodImplOptions)256)]\n\t\tpublic static QueryNot<TA, {ts}> Not<TA>(this TA a) where TA : struct, IQueryFilter<{ts}>\n\t\t{{\n\t\t\treturn new QueryNot<TA, {ts}>(a);\n\t\t}}"
        ),
    )
}

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let mut done = 0i32;

    edit(
        tree,
        "CortexQuery/EntityFilterOperationExtensions.cs",
        &mut done,
        |s| combinators(s, "Entity"),
    )?;
    edit(
        tree,
        "CortexQuery/ObservationFilterOperationExtensions.cs",
        &mut done,
        |s| combinators(s, "Observation"),
    )?;
    edit(
        tree,
        "CortexQuery/ResultFilterOperationExtensions.cs",
        &mut done,
        |s| combinators(s, "ObsResults"),
    )?;

    edit(tree, "QueryResults.cs", &mut done, |s| {
        let len_re = Regex::new(r"(?s)(\t\tpublic int Length\n\t\t\{\n\t\t\tget\n\t\t\t\{\n)[^}]*?(\t\t\t\})")?;
        let s = len_re
            .replace(s, |caps: &Captures<'_>| {
                format!("{}\t\t\t\treturn _indices.Length; // {TAG}\n{}", &caps[1], &caps[2])
            })
            .into_owned();
        let tot_re = Regex::new(r"(?s)(\t\tpublic int TotalEvents\n\t\t\{\n\t\t\tget\n\t\t\t\{\n)[^}]*?(\t\t\t\})")?;
        let s = tot_re
            .replace(&s, |caps: &Captures<'_>| {
                format!("{}\t\t\t\treturn _obs.Length;\n{}", &caps[1], &caps[2])
            })
            .into_owned();
        let idx_re = Regex::new(
            r"(?s)(\t\tpublic ObsResults this\[int index\]\n\t\t\{\n\t\t\tget\n\t\t\t\{\n)[^}]*?(\t\t\t\})",
        )?;
        let s = idx_re
            .replace(&s, |caps: &Captures<'_>| {
                format!("{}\t\t\t\treturn ObsResFrom(_indices[index]);\n{}", &caps[1], &caps[2])
            })
            .into_owned();
        let s = replace_method_anchored(
            &s,
            QR_OBS_RES_FROM,
            "\t\tinternal ObsResults ObsResFrom(Inds inds)\n\t\t{\n\t\t\treturn new ObsResults(new NativeSlice<Observation>(_obs.AsArray(), inds.Start, inds.Count));\n\t\t}",
            "026 QueryResults.ObsResFrom",
        )?;
        replace_method_anchored(
            &s,
            QR_SORT,
            "\t\tpublic void Sort<TComp>(TComp comparer) where TComp : IComparer<ObsResults>, new()\n\t\t{\n\t\t\t_indices.Sort(new QueryResultSorter<TComp>(comparer, this));\n\t\t}",
            "026 QueryResults.Sort",
        )
    })?;

    edit(tree, "QueryResultSorter_1.cs", &mut done, |s| {
        let ctor_body = format!(
            "\t\t// {TAG}: fully-shared generic bodies rebuilt\n\t\tpublic QueryResultSorter(TComp comparer, QueryResults result)\n\t\t{{\n\t\t\t_comparer = comparer;\n\t\t\t_res = result;\n\t\t}}"
        );
        let s = replace_method_anchored(s, SORTER_CTOR, &ctor_body, "026 QueryResultSorter ctor")?;
        replace_method_anchored(
            &s,
            SORTER_COMPARE,
            "\t\tpublic int Compare(Inds x, Inds y)\n\t\t{\n\t\t\treturn _comparer.Compare(_res.ObsResFrom(x), _res.ObsResFrom(y));\n\t\t}",
            "026 QueryResultSorter.Compare",
        )
    })?;

    edit(tree, "CortexQuery_4.cs", &mut done, |s| {
        let body = format!(
            "\t\t\t// {TAG}: fully-shared generic constructor rebuilt from its stores\n\t\t\tpublic Job(in TEntity entityFilter, in TObs obsFilter, in TQuery resultFilter, in TFinish finish, UnsafeHashMap<Entity, UnsafeList<Observation>>.ReadOnly database, double elapsedTime, Entity sensor)\n\t\t\t{{\n\t\t\t\tEntityFilter = entityFilter;\n\t\t\t\tObsFilter = obsFilter;\n\t\t\t\tResultFilter = resultFilter;\n\t\t\t\tFinisher = finish;\n\t\t\t\tDatabase = database;\n\t\t\t\tManager = AISystem.EM;\n\t\t\t\tElapsedTime = elapsedTime;\n\t\t\t\tResults = default;\n\t\t\t\tSensor = sensor;\n\t\t\t}}"
        );
        replace_method_anchored(s, CQ_JOB_CTOR, &body, "026 CortexQuery.Job ctor")
    })?;

    edit(tree, "SensorCortex.cs", &mut done, |s| {
        let body = format!(
            "\t\t// {TAG}: fully-shared generic body rebuilt (the native code throws NullReferenceException when there is no\n\t\t// AISystem / World, as this does)\n\t\tpublic CortexQuery<TEntity, TObs, TResult, TFinish> Query<TEntity, TObs, TResult, TFinish>(TEntity entityFilter, TObs obsFilter, TResult resultFilter, TFinish finisher) where TEntity : IQueryFilter<Entity> where TObs : IQueryFilter<Observation> where TResult : IQueryFilter<ObsResults> where TFinish : IFinishResults\n\t\t{{\n\t\t\tCortexQuery<TEntity, TObs, TResult, TFinish> result = default;\n\t\t\tUnsafeHashMap<Entity, UnsafeList<Observation>>.ReadOnly database = _database.AsReadOnly();\n\t\t\tdouble elapsedTime = AISystem.Instance.World.Time.ElapsedTime;\n\t\t\tresult.JobInst = new CortexQuery<TEntity, TObs, TResult, TFinish>.Job(in entityFilter, in obsFilter, in resultFilter, in finisher, database, elapsedTime, Sensor);\n\t\t\treturn result;\n\t\t}}"
        );
        replace_method_anchored(s, SENSOR_QUERY, &body, "026 SensorCortex.Query")
    })?;

    Ok((0, format!("026: {done} files")))
}
