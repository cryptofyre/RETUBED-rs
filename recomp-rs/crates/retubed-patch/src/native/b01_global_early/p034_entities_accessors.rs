use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::Result;
use regex::Regex;
use std::sync::LazyLock;

static BA_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"new BufferAccessor<[^>\n]+>\((?P<a>\w+), (?P<b>\w+), (?P<c>\w+), (?P<x>[\w.@]+)\.m_InternalCapacity\)",
    )
    .unwrap()
});
static DB_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"new DynamicBuffer<[^>\n]+>\((?P<a>\w+), (?P<x>[\w.@]+)\.m_InternalCapacity\)")
        .unwrap()
});
static EM_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"new EnabledMask\(new SafeBitRef\((?P<p>\w+), (?P<x>[\w.@]+)\.EnableBit\.m_OffsetInBits\), (?P<c>\w+)\)",
    )
    .unwrap()
});
static REF_RO: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\bref (readonly )?([\w.<>]+) (\w+) = ref ([\w.@\[\]]+)\.ValueRO;").unwrap()
});
static CONTAINS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"\.Internal_Contains\(in ILSpyHelper_AsRefReadOnly\(([^()]*(?:\([^()]*\))?[^()]*)\)\)",
    )
    .unwrap()
});

fn local_src(s: &str, pos: usize, name: &str, field: &str) -> Option<String> {
    let mut floor = pos.saturating_sub(1500);
    while floor > 0 && !s.is_char_boundary(floor) {
        floor -= 1;
    }
    let win_start = s[..floor].rfind('\n').map_or(0, |i| i + 1);
    let window = &s[win_start..pos];
    let pat = format!(
        r"\b{} = ([\w.@]+)\.{};",
        regex::escape(name),
        regex::escape(field)
    );
    let re = Regex::new(&pat).ok()?;
    re.captures_iter(window).last().map(|c| c[1].to_string())
}

pub fn run(tree: &mut SourceTree, _ctx: &NativeCtx<'_>) -> Result<(i32, String)> {
    let results = tree.par_transform_cs(|_, orig| {
        if !orig.contains("BufferAccessor<")
            && !orig.contains("DynamicBuffer<")
            && !orig.contains("EnabledMask")
            && !orig.contains("ValueRO")
            && !orig.contains("Internal_Contains(")
        {
            return (None, (0, 0, 0, 0, 0));
        }
        let mut ba = 0usize;
        let mut db = 0usize;
        let mut em = 0usize;
        let mut rro = 0usize;
        let mut cont = 0usize;

        let s1 = BA_RE
            .replace_all(orig, |m: &regex::Captures| {
                let pos = m.get(0).unwrap().start();
                let (a, b, c, x) = (&m["a"], &m["b"], &m["c"], &m["x"]);
                if local_src(orig, pos, a, "m_BasePointer").as_deref() == Some(x)
                    && (local_src(orig, pos, b, "m_Length").as_deref() == Some(x)
                        || local_src(orig, pos, b, "Length").as_deref() == Some(x))
                    && local_src(orig, pos, c, "m_Stride").as_deref() == Some(x)
                {
                    ba += 1;
                    x.to_string()
                } else {
                    m[0].to_string()
                }
            })
            .into_owned();

        let s2 = DB_RE
            .replace_all(&s1, |m: &regex::Captures| {
                let pos = m.get(0).unwrap().start();
                let (a, x) = (&m["a"], &m["x"]);
                if local_src(&s1, pos, a, "m_Buffer").as_deref() == Some(x) {
                    db += 1;
                    x.to_string()
                } else {
                    m[0].to_string()
                }
            })
            .into_owned();

        let s3 = EM_RE
            .replace_all(&s2, |m: &regex::Captures| {
                let pos = m.get(0).unwrap().start();
                let (p, c, x) = (&m["p"], &m["c"], &m["x"]);
                if local_src(&s2, pos, p, "EnableBit.m_Ptr").as_deref() == Some(x)
                    && local_src(&s2, pos, c, "m_PtrChunkDisabledCount").as_deref() == Some(x)
                {
                    em += 1;
                    x.to_string()
                } else {
                    m[0].to_string()
                }
            })
            .into_owned();

        let s4 = if s3.contains("ValueRO") {
            REF_RO
                .replace_all(&s3, |m: &regex::Captures| {
                    if m.get(1).is_some() {
                        return m[0].to_string();
                    }
                    rro += 1;
                    format!(
                        "ref readonly {} {} = ref {}.ValueRO;",
                        m.get(2).unwrap().as_str(),
                        m.get(3).unwrap().as_str(),
                        m.get(4).unwrap().as_str()
                    )
                })
                .into_owned()
        } else {
            s3
        };

        let s5 = CONTAINS
            .replace_all(&s4, |m: &regex::Captures| {
                cont += 1;
                format!(".Contains({})", &m[1])
            })
            .into_owned();

        let changed = (s5 != orig).then_some(s5);
        (changed, (ba, db, em, rro, cont))
    });

    let (mut ba, mut db, mut em, mut rro, mut cont) = (0, 0, 0, 0, 0);
    for (_, (a, b, c, d, e)) in results {
        ba += a;
        db += b;
        em += c;
        rro += d;
        cont += e;
    }
    Ok((
        0,
        format!(
            "034: {{'buffer_accessor': {ba}, 'dynamic_buffer': {db}, 'enabled_mask': {em}, 'ref_readonly': {rro}, 'contains': {cont}}}\n"
        ),
    ))
}
