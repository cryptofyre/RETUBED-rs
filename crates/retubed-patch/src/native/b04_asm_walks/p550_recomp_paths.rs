use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Context, Result};
use fancy_regex::Regex as FancyRegex;
use std::fs;
use std::sync::LazyLock;

const HELPER: &str = "I2.Runtime/Footlong/PortCompat/RecompPaths.cs";
const PDP_NEW: &str = "global::Footlong.PortCompat.RecompPaths.PersistentDataPath";
const PREFS_NEW: &str = "global::Footlong.PortCompat.RecompPrefs.";

static PDP_RE: LazyLock<FancyRegex> =
    LazyLock::new(|| crate::lib_helpers::compile_fancy(r"(?<![\w.])Application\.persistentDataPath\b").unwrap());
static PREFS_RE: LazyLock<FancyRegex> = LazyLock::new(|| {
    crate::lib_helpers::compile_fancy(
        r"(?<![\w.])PlayerPrefs\.(?=(?:GetInt|SetInt|GetString|SetString|GetFloat|SetFloat|HasKey|DeleteKey|DeleteAll|Save)\s*\()",
    )
    .unwrap()
});

const SITES: &[(&str, usize, usize)] = &[
    ("Footlong/Footlong/SaveManager.cs", 5, 1),
    ("Footlong/Footlong/VaultSystem.cs", 12, 0),
    ("Footlong/Footlong/LogWatcher.cs", 1, 0),
    ("Footlong/Footlong/PortCompat/ControllerProfiles.cs", 1, 0),
    ("I2.Runtime/I2/Loc/I2BasePersistentStorage.cs", 1, 10),
    ("Footlong/SaveSlotSelector.cs", 0, 1),
];

pub fn run(tree: &mut SourceTree, ctx: &NativeCtx<'_>) -> Result<(i32, String)> {
    if !tree.has_assembly("I2.Runtime") || !tree.exists("Footlong/Footlong/SaveManager.cs") {
        return Ok((
            0,
            "550: I2.Runtime or Footlong not recovered from source in this tree - nothing to do"
                .to_string(),
        ));
    }

    let helper_src = ctx.patches_dir.join("550_RecompPaths.cs");
    if !helper_src.exists() {
        bail!("550: 550_RecompPaths.cs missing next to the patch");
    }
    let helper = fs::read_to_string(&helper_src)
        .with_context(|| format!("550: read {}", helper_src.display()))?
        .replace("\r\n", "\n");
    if tree.get(HELPER) != Some(helper.as_str()) {
        tree.set(HELPER.to_string(), helper);
    }

    let mut routed_pdp = 0usize;
    let mut routed_prefs = 0usize;

    for &(rel, want_pdp, want_prefs) in SITES {
        let s = tree
            .get(rel)
            .with_context(|| format!("550: {rel} is missing"))?
            .to_string();
        let n_pdp = PDP_RE.find_iter(&s).count();
        let n_prefs = PREFS_RE.find_iter(&s).count();
        if (n_pdp, n_prefs) == (0, 0) {
            continue;
        }
        if (n_pdp, n_prefs) != (want_pdp, want_prefs) {
            bail!(
                "550: {rel}: {n_pdp} persistentDataPath reads and {n_prefs} PlayerPrefs calls, expected {want_pdp} and {want_prefs} (another game build, or an earlier patch changed)"
            );
        }
        let s = PDP_RE.replace_all(&s, PDP_NEW).into_owned();
        let s = PREFS_RE.replace_all(&s, PREFS_NEW).into_owned();
        tree.set(rel.to_string(), s);
        routed_pdp += n_pdp;
        routed_prefs += n_prefs;
    }

    // Global stray audit
    let mut stray: Vec<String> = Vec::new();
    for (rel, text) in tree.iter() {
        let is_helper = if cfg!(windows) {
            rel.eq_ignore_ascii_case(HELPER)
        } else {
            rel == HELPER
        };
        if is_helper {
            continue;
        }
        if (text.contains("persistentDataPath")
            && PDP_RE.is_match(text).unwrap_or(false))
            || (text.contains("PlayerPrefs.") && PREFS_RE.is_match(text).unwrap_or(false))
        {
            stray.push(rel.to_string());
        }
    }
    if !stray.is_empty() {
        stray.sort();
        bail!(
            "550: not routed through RecompPaths / RecompPrefs: {}",
            stray.join(", ")
        );
    }

    if (routed_pdp, routed_prefs) == (0, 0) {
        Ok((0, "550: already applied (RecompPaths.cs refreshed)".to_string()))
    } else {
        Ok((
            0,
            format!(
                "550: {routed_pdp} persistentDataPath reads and {routed_prefs} PlayerPrefs calls routed through Footlong.PortCompat.RecompPaths / RecompPrefs (I2.Runtime)"
            ),
        ))
    }
}
