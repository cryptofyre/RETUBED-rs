use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Context, Result};

const REL: &str = "Footlong/Audio.cs";
const MARK: &str = "PackedBankOpenCallbackDelegate";
const DECL: &str = "\tprivate static readonly EVENT_CALLBACK CachedCallbackDelegate;\n";

const ADDED_DECLS: &str = r#"
	// Port (port/REPAIRS.md #068): FMOD calls these from its threads for as long as a bank is loaded; under Mono the
	// delegates must stay reachable (IL2CPP needed no instance).
	private static readonly FILE_OPEN_CALLBACK PackedBankOpenCallbackDelegate = PackedBankOpenCallback;

	private static readonly FILE_CLOSE_CALLBACK PackedBankCloseCallbackDelegate = PackedBankCloseCallback;

	private static readonly FILE_READ_CALLBACK PackedBankReadCallbackDelegate = PackedBankReadCallback;

	private static readonly FILE_SEEK_CALLBACK PackedBankSeekCallbackDelegate = PackedBankSeekCallback;
"#;

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let s = tree
        .get(REL)
        .with_context(|| format!("068: missing {REL}"))?
        .to_string();
    if s.contains(MARK) {
        return Ok((0, "068: already applied".into()));
    }
    if s.contains("CachedPackedBankOpenCallbackDelegate") {
        return Ok((
            0,
            "068: FMOD bank file callbacks already cached (upstream v200609+)".into(),
        ));
    }
    if s.matches(DECL).count() != 1 {
        bail!("068: anchor (CachedCallbackDelegate) not found");
    }
    let mut s = s.replace(DECL, &format!("{DECL}{ADDED_DECLS}"));
    let mut n = 0usize;
    for k in ["Open", "Close", "Read", "Seek"] {
        let lower = k.to_lowercase();
        let a = format!("info.{lower}callback = PackedBank{k}Callback;");
        if s.matches(&a).count() != 1 {
            bail!("068: {a}");
        }
        let b = format!(
            "info.{lower}callback = PackedBank{k}CallbackDelegate; // REPAIRED (port/REPAIRS.md #068): cached, kept alive"
        );
        s = s.replace(&a, &b);
        n += 1;
    }
    tree.set(REL, s);
    Ok((0,
        format!("068: FMOD bank file callbacks cached in static fields: {n}"),
    ))
}
