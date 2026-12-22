use crate::lib_helpers::replace_method;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Context, Result};

const MARK: &str = "REBUILT (port/REPAIRS.md #057)";
const INC: &str = "public bool Include(EntityManager manager, Entity source, Entity sensor, TS subject)";

fn find_in_asm(tree: &SourceTree, name: &str) -> Result<String> {
    let suffix = format!("/{name}");
    let exact = format!("FootlongAI/{name}");
    for p in tree.assembly_paths("FootlongAI") {
        if p == exact || p.ends_with(&suffix) {
            return Ok(p);
        }
    }
    bail!("057: missing {name}")
}

fn rebuild(tree: &mut SourceTree, fname: &str, sig_regex: &str, body: &str) -> Result<usize> {
    let rel = find_in_asm(tree, fname)?;
    let s = tree
        .get(&rel)
        .with_context(|| format!("057: missing {rel}"))?
        .to_string();
    if s.contains(MARK) {
        return Ok(0);
    }
    let updated = replace_method(&s, sig_regex, body)?;
    tree.set(rel, updated);
    Ok(1)
}

pub fn run(tree: &mut SourceTree, _ctx: &NativeCtx<'_>) -> Result<(i32, String)> {
    let mut n = 0usize;

    n += rebuild(
        tree,
        "QueryAnd_3.cs",
        r"public bool Include\(EntityManager manager",
        &format!(
            "\t\t[MethodImpl((MethodImplOptions)256)]\n\
             \t\t{INC}\n\
             \t\t{{\n\
             \t\t\t// {MARK}\n\
             \t\t\treturn _a.Include(manager, source, sensor, subject) && _b.Include(manager, source, sensor, subject);\n\
             \t\t}}"
        ),
    )?;
    n += rebuild(
        tree,
        "QueryOr_3.cs",
        r"public bool Include\(EntityManager manager",
        &format!(
            "\t\t[MethodImpl((MethodImplOptions)256)]\n\
             \t\t{INC}\n\
             \t\t{{\n\
             \t\t\t// {MARK}\n\
             \t\t\treturn _a.Include(manager, source, sensor, subject) || _b.Include(manager, source, sensor, subject);\n\
             \t\t}}"
        ),
    )?;
    n += rebuild(
        tree,
        "QueryNot_2.cs",
        r"public bool Include\(EntityManager manager",
        &format!(
            "\t\t[MethodImpl((MethodImplOptions)256)]\n\
             \t\t{INC}\n\
             \t\t{{\n\
             \t\t\t// {MARK}\n\
             \t\t\treturn !_query.Include(manager, source, sensor, subject);\n\
             \t\t}}"
        ),
    )?;

    for (fname, a, b) in [
        ("MapCompareAscend_1.cs", "x", "y"),
        ("MapCompareDescend_1.cs", "y", "x"),
    ] {
        n += rebuild(
            tree,
            fname,
            r"public int Compare\(ObsResults x, ObsResults y\)",
            &format!(
                "\t\tpublic int Compare(ObsResults x, ObsResults y)\n\
                 \t\t{{\n\
                 \t\t\t// {MARK}\n\
                 \t\t\tTMap map = default;\n\
                 \t\t\tfloat a = map.Value(Manager, {a});\n\
                 \t\t\tfloat b = map.Value(Manager, {b});\n\
                 \t\t\treturn a.CompareTo(b);\n\
                 \t\t}}"
            ),
        )?;
    }

    for (fname, a, b) in [
        ("ComponentSortAsc_1.cs", "x", "y"),
        ("ComponentSortDesc_1.cs", "y", "x"),
    ] {
        n += rebuild(
            tree,
            fname,
            r"public int Compare\(ObsResults x, ObsResults y\)",
            &format!(
                "\t\tpublic int Compare(ObsResults x, ObsResults y)\n\
                 \t\t{{\n\
                 \t\t\t// {MARK}\n\
                 \t\t\tT a = Manager.GetComponentData<T>({a}.Entity);\n\
                 \t\t\tT b = Manager.GetComponentData<T>({b}.Entity);\n\
                 \t\t\treturn a.CompareTo(b);\n\
                 \t\t}}"
            ),
        )?;
    }

    for fname in ["ComponentSortAsc_1.cs", "ComponentSortDesc_1.cs"] {
        let rel = find_in_asm(tree, fname)?;
        let s = tree.get(&rel).unwrap().to_string();
        let t = s.replace(
            "where T : struct, IComparable<T>, IComponentData",
            "where T : unmanaged, IComparable<T>, IComponentData",
        );
        if t != s {
            tree.set(rel, t);
        }
    }

    n += rebuild(
        tree,
        "SortedWith_1.cs",
        r"public void Finish\(EntityManager manager, QueryResults results\)",
        &format!(
            "\t\tpublic void Finish(EntityManager manager, QueryResults results)\n\
             \t\t{{\n\
             \t\t\t// {MARK}\n\
             \t\t\tresults.Sort(Comparer);\n\
             \t\t}}"
        ),
    )?;

    n += rebuild(
        tree,
        "SortedMap_1.cs",
        r"public void Finish\(EntityManager manager, QueryResults results\)",
        &format!(
            "\t\t[MethodImpl((MethodImplOptions)256)]\n\
             \t\tpublic void Finish(EntityManager manager, QueryResults results)\n\
             \t\t{{\n\
             \t\t\t// {MARK}\n\
             \t\t\tif (_order != SortOrder.Ascending)\n\
             \t\t\t{{\n\
             \t\t\t\tresults.Sort(new MapCompareDescend<TSortMap>(manager));\n\
             \t\t\t}}\n\
             \t\t\telse\n\
             \t\t\t{{\n\
             \t\t\t\tresults.Sort(new MapCompareAscend<TSortMap>(manager));\n\
             \t\t\t}}\n\
             \t\t}}"
        ),
    )?;

    let sc_rel = find_in_asm(tree, "SensorCortex.cs")?;
    let mut sc = tree.get(&sc_rel).unwrap().to_string();
    if !sc.contains(MARK) {
        let overloads = [
            (
                r"public CortexQuery<TEntity, AnyObservation, AnyResult, Unsorted> Query<TEntity>\(TEntity entityFilter\)",
                "CortexQuery<TEntity, AnyObservation, AnyResult, Unsorted> Query<TEntity>(TEntity entityFilter) where TEntity : IQueryFilter<Entity>",
                "Query<TEntity, AnyObservation, AnyResult, Unsorted>(entityFilter, default, default, default)",
            ),
            (
                r"public CortexQuery<TEntity, TObs, AnyResult, Unsorted> Query<TEntity, TObs>\(TEntity entityFilter, TObs obsFilter\)",
                "CortexQuery<TEntity, TObs, AnyResult, Unsorted> Query<TEntity, TObs>(TEntity entityFilter, TObs obsFilter) where TEntity : IQueryFilter<Entity> where TObs : IQueryFilter<Observation>",
                "Query<TEntity, TObs, AnyResult, Unsorted>(entityFilter, obsFilter, default, default)",
            ),
            (
                r"public CortexQuery<TEntity, TObs, TResult, Unsorted> Query<TEntity, TObs, TResult>\(TEntity entityFilter, TObs obsFilter, TResult resultFilter\)",
                "CortexQuery<TEntity, TObs, TResult, Unsorted> Query<TEntity, TObs, TResult>(TEntity entityFilter, TObs obsFilter, TResult resultFilter) where TEntity : IQueryFilter<Entity> where TObs : IQueryFilter<Observation> where TResult : IQueryFilter<ObsResults>",
                "Query<TEntity, TObs, TResult, Unsorted>(entityFilter, obsFilter, resultFilter, default)",
            ),
        ];
        for (rx, sig_rest, call) in overloads {
            let body = format!(
                "\t\tpublic {sig_rest}\n\
                 \t\t{{\n\
                 \t\t\t// {MARK}: the missing filters are the defaults, as in Query()\n\
                 \t\t\treturn {call};\n\
                 \t\t}}"
            );
            sc = replace_method(&sc, rx, &body)?;
            n += 1;
        }
        tree.set(sc_rel, sc);
    }

    Ok((0, format!("057: CortexQuery bodies rebuilt {n}")))
}
