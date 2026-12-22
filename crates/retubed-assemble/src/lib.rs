pub mod game_settings;

use anyhow::{bail, Context, Result};
use rayon::prelude::*;
use retubed_core::progress::{ProgressEvent, ProgressSink};
use retubed_formats::ecma335::{Assembly, MetaError};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

const TYPE_USER: u64 = 16;
const VENDOR_MANAGED: &[&str] = &["FMODUnity", "FMODUnityResonance", "FMODUnityHaptics"];
const XR_LAYER_DIR: &str = "xr_layer";
const XR_LAYER_FILES: &[&str] = &[
    "retubed_xr_layer.dll",
    "XR_APILAYER_RETUBED_vulkan_start.json",
];

const CMD_CONTENT: &str = concat!(
    "@echo off\r\n",
    "rem RETUBED: start the game. RETUBED.cmd --help lists the options (and starts nothing).\r\n",
    "setlocal\r\n",
    "where python >nul 2>nul\r\n",
    "if not errorlevel 1 (\r\n",
    "  python \"%~dp0launch.py\" %*\r\n",
    "  exit /b %errorlevel%\r\n",
    ")\r\n",
    "where py >nul 2>nul\r\n",
    "if not errorlevel 1 (\r\n",
    "  py -3 \"%~dp0launch.py\" %*\r\n",
    "  exit /b %errorlevel%\r\n",
    ")\r\n",
    "echo RETUBED needs Python 3.12 (the same one the converter used). Install it from python.org and try again.\r\n",
    "pause\r\n",
    "exit /b 1\r\n",
);

#[derive(Clone)]
pub struct AssembleOptions {
    pub player: PathBuf,
    pub dlls: Vec<PathBuf>,
    pub content: PathBuf,
    pub out: PathBuf,
    pub vendor: Option<PathBuf>,
    pub apk: Option<PathBuf>,
    pub container: Option<PathBuf>,
    pub content_mode: String, // "link" | "copy" | "reference"
    pub replace: Vec<String>,
    pub force: bool,
    pub verify: bool,
    pub allow_no_fmod: bool,
    pub game_settings_from_apk: Option<PathBuf>,
    pub xr_layer: Option<PathBuf>,
    pub burst_lib: Option<PathBuf>,
    pub repo_root: PathBuf,
    pub python_exe: String,
    pub progress: Option<ProgressSink>,
}

#[derive(Debug, Clone, Serialize)]
pub struct AssembleReport {
    pub added_assemblies: usize,
    pub runtime_initialize_added: usize,
    pub native_vendor_dlls: usize,
    pub warnings: Vec<String>,
}

fn sha256_lower(path: &Path) -> Result<String> {
    let mut f = File::open(path).with_context(|| format!("open {}", path.display()))?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 8 << 20];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(hex::encode(h.finalize()))
}

#[derive(Debug, Serialize)]
struct PlacedMeta {
    size: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    sha256: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    patched: Option<bool>,
}

fn place_file(
    src: &Path,
    dst: &Path,
    mode: &str,
    placed: &mut BTreeMap<String, (PathBuf, u64)>,
    root: &Path,
) -> Result<()> {
    if let Some(p) = dst.parent() {
        fs::create_dir_all(p)?;
    }
    if dst.exists() {
        fs::remove_file(dst)?;
    }
    if mode == "link" {
        if fs::hard_link(src, dst).is_err() {
            fs::copy(src, dst)?;
        }
    } else {
        fs::copy(src, dst)?;
    }
    let rel = dst
        .strip_prefix(root)?
        .to_string_lossy()
        .replace('\\', "/");
    let size = fs::metadata(dst)?.len();
    placed.insert(rel, (src.to_path_buf(), size));
    Ok(())
}

fn is_under(path: &Path, base: &Path) -> bool {
    let p = path.to_string_lossy().to_lowercase();
    let b = base.to_string_lossy().to_lowercase();
    p == b || p.starts_with(&format!("{b}\\")) || p.starts_with(&format!("{b}/"))
}

#[derive(Deserialize)]
struct ContentManifest {
    #[serde(default)]
    stages: BTreeMap<String, ContentStage>,
}

#[derive(Deserialize)]
struct ContentStage {
    #[serde(default)]
    outputs: BTreeMap<String, ContentOutput>,
}

#[derive(Deserialize)]
struct ContentOutput {
    size: u64,
    sha256: String,
}

#[derive(Serialize, Deserialize)]
struct ScriptingAssemblies {
    names: Vec<String>,
    types: Vec<u64>,
    #[serde(flatten)]
    rest: BTreeMap<String, serde_json::Value>,
}

#[derive(Clone, Serialize, Deserialize)]
#[allow(non_snake_case)]
struct RiolEntry {
    assemblyName: String,
    nameSpace: String,
    className: String,
    methodName: String,
    loadTypes: i32,
    isUnityClass: bool,
}

#[derive(Serialize, Deserialize)]
struct RiolFile {
    root: Vec<RiolEntry>,
}

pub fn assemble(opts: &AssembleOptions) -> Result<AssembleReport> {
    let player = fs::canonicalize(&opts.player)
        .with_context(|| format!("canonicalize player {}", opts.player.display()))?;
    let out = if opts.out.is_absolute() {
        opts.out.clone()
    } else {
        std::env::current_dir()?.join(&opts.out)
    };
    let content = fs::canonicalize(&opts.content)
        .with_context(|| format!("canonicalize content {}", opts.content.display()))?;

    // Guard against deleting AppData or writing inside --player.
    let mut appdata_dirs = Vec::new();
    for var in ["APPDATA", "LOCALAPPDATA"] {
        if let Ok(v) = std::env::var(var) {
            if !v.is_empty() {
                appdata_dirs.push(PathBuf::from(v));
            }
        }
    }
    if let Ok(up) = std::env::var("USERPROFILE") {
        if !up.is_empty() {
            appdata_dirs.push(PathBuf::from(up).join("AppData"));
        }
    }
    if appdata_dirs.iter().any(|d| is_under(&out, d)) {
        bail!("--out must not be under AppData");
    }
    if is_under(&out, &player) {
        bail!("--out must not be inside --player");
    }

    let datas: Vec<String> = fs::read_dir(&player)?
        .filter_map(|e| e.ok())
        .filter(|e| {
            e.file_type().map_or(false, |t| t.is_dir())
                && e.file_name().to_string_lossy().ends_with("_Data")
        })
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    if datas.len() != 1 {
        bail!(
            "{}: expected one *_Data folder, found {:?}",
            player.display(),
            datas
        );
    }
    let data_dir_name = &datas[0];
    let product = &data_dir_name[..data_dir_name.len() - 5];
    if !player.join(format!("{product}.exe")).exists() {
        bail!("{}: no {product}.exe", player.display());
    }
    for req in ["ScriptingAssemblies.json", "RuntimeInitializeOnLoads.json"] {
        if !player.join(data_dir_name).join(req).exists() {
            bail!("{}: no {data_dir_name}/{req}", player.display());
        }
    }

    if out.exists() {
        if !opts.force {
            bail!("{} exists (--force replaces it)", out.display());
        }
        fs::remove_dir_all(&out)?;
    }

    let mut placed: BTreeMap<String, (PathBuf, u64)> = BTreeMap::new();
    let mut warnings = Vec::new();

    // 1. Copy the empty player (excluding *DoNotShip* directories).
    for entry in WalkDir::new(&player).into_iter().filter_entry(|e| {
        if e.file_type().is_dir() {
            !e.file_name().to_string_lossy().contains("DoNotShip")
        } else {
            true
        }
    }) {
        let entry = entry?;
        if !entry.file_type().is_file() {
            continue;
        }
        let rel = entry.path().strip_prefix(&player)?;
        place_file(entry.path(), &out.join(rel), "copy", &mut placed, &out)?;
    }

    let managed = out.join(data_dir_name).join("Managed");
    let base_names: BTreeSet<String> = fs::read_dir(&managed)?
        .filter_map(|e| e.ok())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.to_lowercase().ends_with(".dll"))
        .collect();

    // 2. Collect and validate added assemblies.
    let replace: BTreeSet<String> = opts
        .replace
        .iter()
        .filter(|x| !x.is_empty())
        .map(|x| {
            if x.to_lowercase().ends_with(".dll") {
                x.clone()
            } else {
                format!("{x}.dll")
            }
        })
        .collect();

    let mut sources: Vec<PathBuf> = Vec::new();
    for d in &opts.dlls {
        let mut names: Vec<PathBuf> = fs::read_dir(d)?
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| {
                p.file_name()
                    .map_or(false, |n| n.to_string_lossy().to_lowercase().ends_with(".dll"))
            })
            .collect();
        names.sort();
        sources.extend(names);
    }

    let mut seen_src = BTreeSet::new();
    let mut dup = BTreeSet::new();
    for s in &sources {
        let bn = s.file_name().unwrap().to_string_lossy().into_owned();
        if !seen_src.insert(bn.clone()) {
            dup.insert(bn);
        }
    }
    if !dup.is_empty() {
        bail!("the same DLL in more than one --dlls folder: {:?}", dup);
    }

    let mut natives: Vec<PathBuf> = Vec::new();
    if let Some(ref vdir) = opts.vendor {
        let mut vfiles: Vec<PathBuf> = fs::read_dir(vdir)?
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| {
                p.file_name()
                    .map_or(false, |n| n.to_string_lossy().to_lowercase().ends_with(".dll"))
            })
            .collect();
        vfiles.sort();
        for f in vfiles {
            let stem = f.file_stem().unwrap_or_default().to_string_lossy();
            if VENDOR_MANAGED.contains(&stem.as_ref()) {
                sources.push(f);
            } else {
                natives.push(f);
            }
        }
    }

    let mut added: Vec<String> = Vec::new();
    let mut problems: Vec<String> = Vec::new();
    for src in &sources {
        let fname = src.file_name().unwrap().to_string_lossy().into_owned();
        let asm = match Assembly::load(src) {
            Ok(a) => a,
            Err(MetaError::NotManaged(msg)) => {
                problems.push(format!("{fname}: not a managed assembly ({msg})"));
                continue;
            }
            Err(e) => {
                problems.push(format!("{fname}: {e}"));
                continue;
            }
        };
        let aname = asm.name().unwrap_or_default();
        if format!("{aname}.dll") != fname {
            problems.push(format!(
                "{fname}: assembly name is {aname} (Unity resolves by file name)"
            ));
        }
        if base_names.contains(&fname) && !replace.contains(&fname) {
            problems.push(format!(
                "{fname}: the empty player already has it (use --replace {} if intended)",
                &fname[..fname.len() - 4]
            ));
        }
        added.push(fname);
    }
    if !problems.is_empty() {
        bail!("refusing to assemble:\n  {}", problems.join("\n  "));
    }

    for src in &sources {
        let fname = src.file_name().unwrap();
        place_file(src, &managed.join(fname), "copy", &mut placed, &out)?;
    }
    let plug_dir = out.join(data_dir_name).join("Plugins").join("x86_64");
    for src in &natives {
        let fname = src.file_name().unwrap();
        place_file(src, &plug_dir.join(fname), "copy", &mut placed, &out)?;
    }

    // 2b. Vendor checks.
    let info_path = player.join("recomp_empty_player.json");
    let info: serde_json::Value = if info_path.exists() {
        serde_json::from_str(&fs::read_to_string(&info_path)?)?
    } else {
        serde_json::json!({})
    };
    let have_m: BTreeSet<String> = fs::read_dir(&managed)?
        .filter_map(|e| e.ok())
        .map(|e| e.file_name().to_string_lossy().to_lowercase())
        .collect();
    let have_n: BTreeSet<String> = if plug_dir.is_dir() {
        fs::read_dir(&plug_dir)?
            .filter_map(|e| e.ok())
            .map(|e| e.file_name().to_string_lossy().to_lowercase())
            .collect()
    } else {
        BTreeSet::new()
    };
    let mut need = Vec::new();
    for f in ["FMODUnity.dll", "FMODUnityResonance.dll", "FMODUnityHaptics.dll"] {
        if !have_m.contains(&f.to_lowercase()) {
            need.push(f);
        }
    }
    for f in ["fmodstudio.dll", "resonanceaudio.dll"] {
        if !have_n.contains(f) {
            need.push(f);
        }
    }
    let mut vendor_notes = Vec::new();
    if !need.is_empty() {
        let msg = format!(
            "FMOD for Unity 2.03.12 is missing ({}). The game cannot run without it.",
            need.join(", ")
        );
        if !opts.allow_no_fmod {
            bail!("{msg}");
        }
        vendor_notes.push("NO FMOD (developer override): the game will fail at its first sound".to_string());
    }
    if !have_n.contains("atmokytruespatial.dll") {
        vendor_notes.push(
            "no atmokyTrueSpatial.dll: the 14 banks that use the atmoky spatializer will not load".to_string(),
        );
    }
    if !have_n.contains("haptics_sdk.dll") {
        vendor_notes.push("no haptics_sdk.dll: Meta haptics clips do not play".to_string());
    }

    // 3. ScriptingAssemblies.json (compact JSON).
    let sa_path = out.join(data_dir_name).join("ScriptingAssemblies.json");
    let mut sa: ScriptingAssemblies = serde_json::from_str(&fs::read_to_string(&sa_path)?)?;
    for f in &added {
        if !sa.names.contains(f) {
            sa.names.push(f.clone());
            sa.types.push(TYPE_USER);
        }
    }
    fs::write(&sa_path, serde_json::to_string(&sa)?)?;

    // 4. RuntimeInitializeOnLoads.json (4-space indented JSON).
    let ri_path = out.join(data_dir_name).join("RuntimeInitializeOnLoads.json");
    let ri: RiolFile = serde_json::from_str(&fs::read_to_string(&ri_path)?)?;
    let added_names: BTreeSet<String> = added
        .iter()
        .map(|f| f[..f.len() - 4].to_string())
        .collect();
    let mut entries: Vec<RiolEntry> = ri
        .root
        .into_iter()
        .filter(|e| !added_names.contains(&e.assemblyName))
        .collect();
    for f in &added {
        let asm = Assembly::load(&managed.join(f))?;
        let aname = asm.name().unwrap_or_default();
        for m in asm.runtime_initialize_methods()? {
            entries.push(RiolEntry {
                assemblyName: aname.clone(),
                nameSpace: m.nameSpace,
                className: m.className,
                methodName: m.methodName,
                loadTypes: m.loadTypes,
                isUnityClass: false,
            });
        }
    }
    let mut keyed: Vec<(String, usize, RiolEntry)> = entries
        .into_iter()
        .enumerate()
        .map(|(i, e)| (format!("{}.dll", e.assemblyName).to_lowercase(), i, e))
        .collect();
    keyed.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)));
    let entries: Vec<RiolEntry> = keyed.into_iter().map(|(_, _, e)| e).collect();
    let sa_order: BTreeSet<String> = sa
        .names
        .iter()
        .map(|n| {
            if n.to_lowercase().ends_with(".dll") {
                n[..n.len() - 4].to_string()
            } else {
                n.clone()
            }
        })
        .collect();
    let missing_asm: BTreeSet<String> = entries
        .iter()
        .filter(|e| !sa_order.contains(&e.assemblyName))
        .map(|e| e.assemblyName.clone())
        .collect();
    if !missing_asm.is_empty() {
        bail!(
            "RuntimeInitializeOnLoads entries for assemblies not in ScriptingAssemblies: {:?}",
            missing_asm
        );
    }
    let mut ri_buf = Vec::new();
    let formatter = serde_json::ser::PrettyFormatter::with_indent(b"    ");
    let mut ser = serde_json::Serializer::with_formatter(&mut ri_buf, formatter);
    RiolFile { root: entries.clone() }.serialize(&mut ser)?;
    fs::write(&ri_path, ri_buf)?;
    let n_new = entries
        .iter()
        .filter(|e| added_names.contains(&e.assemblyName))
        .count();

    // 4b. Burst direct-call stubs.
    let mut stubs: BTreeMap<String, usize> = BTreeMap::new();
    for f in &added {
        let asm = Assembly::load(&managed.join(f))?;
        let cnt = asm
            .types()?
            .iter()
            .filter(|(_, n)| n.ends_with("$BurstDirectCall"))
            .count();
        if cnt > 0 {
            stubs.insert(f[..f.len() - 4].to_string(), cnt);
        }
    }
    let mut run_env: BTreeMap<String, String> = BTreeMap::new();
    if let Some(ref bl) = opts.burst_lib {
        place_file(
            bl,
            &plug_dir.join("lib_burst_generated.dll"),
            "copy",
            &mut placed,
            &out,
        )?;
    } else if !stubs.is_empty() {
        run_env.insert("UNITY_BURST_DISABLE_COMPILATION".into(), "1".into());
        let list: Vec<String> = stubs.iter().map(|(k, v)| format!("{k} ({v})")).collect();
        warnings.push(format!(
            "WARNING Burst direct-call stubs in {}: launcher sets UNITY_BURST_DISABLE_COMPILATION=1",
            list.join(", ")
        ));
    }

    // 4c. Game settings from APK (uses native TypeTree/relayout when available, else game_settings.py).
    if let Some(ref sink) = opts.progress {
        sink(ProgressEvent::StageProgress {
            stage: "assemble".into(),
            fraction: Some(0.5),
            detail: "applying game settings".into(),
        });
    }
    let mut settings_changed: Vec<String> = Vec::new();
    if info.get("settings").and_then(|v| v.as_str()) == Some("apk")
        && opts.game_settings_from_apk.is_none()
    {
        bail!("this empty player requires --game-settings-from-apk <the APK>");
    }
    if let Some(ref apk_path) = opts.game_settings_from_apk {
        settings_changed = game_settings::apply_game_settings_from_apk(
            &out.join(data_dir_name),
            apk_path,
            &opts.repo_root,
            &opts.python_exe,
        )?;
    }

    // 5. Unresolved references.
    let have_stems: BTreeSet<String> = fs::read_dir(&managed)?
        .filter_map(|e| e.ok())
        .filter_map(|e| {
            let p = e.path();
            if p.extension().and_then(|x| x.to_str()).map(|s| s.eq_ignore_ascii_case("dll")) == Some(true) {
                Some(p.file_stem()?.to_string_lossy().into_owned())
            } else {
                None
            }
        })
        .collect();
    let mut unresolved: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for f in &added {
        let asm = Assembly::load(&managed.join(f))?;
        let stem = &f[..f.len() - 4];
        for (r, _) in asm.references()? {
            if !have_stems.contains(&r) {
                unresolved.entry(r).or_default().push(stem.to_string());
            }
        }
    }

    // 6. Content validation & placement.
    let cman = content.join("recomp_content.json");
    if cman.exists() {
        let man: ContentManifest = serde_json::from_str(&fs::read_to_string(&cman)?)?;
        for st in man.stages.values() {
            for (name, meta) in &st.outputs {
                let p = content.join(name);
                if !p.exists() || fs::metadata(&p)?.len() != meta.size {
                    bail!("content: {name} missing or changed since convert_content.py wrote it");
                }
                if opts.verify && sha256_lower(&p)? != meta.sha256 {
                    bail!("content: {name} hash differs from recomp_content.json");
                }
            }
        }
    }

    let content_rel = if opts.content_mode == "reference" {
        content.to_string_lossy().into_owned()
    } else {
        let mut names: Vec<PathBuf> = fs::read_dir(&content)?
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.is_file())
            .collect();
        names.sort();
        for p in names {
            let fnm = p.file_name().unwrap().to_string_lossy().into_owned();
            if fnm.ends_with(".log")
                || fnm.ends_with(".png")
                || fnm.ends_with(".summary.txt")
                || fnm.ends_with(".out")
            {
                continue;
            }
            place_file(
                &p,
                &out.join("Content").join(&fnm),
                &opts.content_mode,
                &mut placed,
                &out,
            )?;
        }
        "Content".to_string()
    };

    // 7. Launcher.
    let player_scripts = retubed_core::util::runtime_dir(&opts.repo_root).join("player");
    let kit_tools = opts.repo_root.join("port").join("unity_test_kit").join("tools");
    let launcher_src = player_scripts.join("launcher.py");
    if launcher_src.is_file() {
        fs::copy(&launcher_src, out.join("launch.py"))?;
    }
    fs::write(out.join("RETUBED.cmd"), CMD_CONTENT)?;
    let player_json = serde_json::json!({
        "exe": format!("{product}.exe"),
        "content": content_rel,
        "apk": opts.apk.as_ref().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default(),
        "container": opts.container.as_ref().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default(),
        "kit_tools": kit_tools.to_string_lossy(),
        "env": run_env,
    });
    fs::write(
        out.join("recomp_player.json"),
        serde_json::to_string_pretty(&player_json)?,
    )?;

    if let Some(ref xr) = opts.xr_layer {
        let dst = out.join(XR_LAYER_DIR);
        if dst.is_dir() {
            fs::remove_dir_all(&dst)?;
        }
        if XR_LAYER_FILES.iter().all(|f| xr.join(f).is_file()) {
            fs::create_dir_all(&dst)?;
            for f in XR_LAYER_FILES {
                place_file(&xr.join(f), &dst.join(f), "copy", &mut placed, &out)?;
            }
        }
    }

    // 8. Verify placed files in parallel.
    let placed_vec: Vec<(String, PathBuf, u64)> = placed
        .into_iter()
        .map(|(k, (s, sz))| (k, s, sz))
        .collect();
    let verified: Vec<(String, PlacedMeta, bool)> = placed_vec
        .par_iter()
        .map(|(rel, src, size)| -> Result<(String, PlacedMeta, bool)> {
            let p = out.join(rel);
            let sha = sha256_lower(&p)?;
            let patched = rel.ends_with("/ScriptingAssemblies.json")
                || rel.ends_with("/RuntimeInitializeOnLoads.json")
                || (!settings_changed.is_empty() && rel.ends_with("/globalgamemanagers"));
            let mut bad = false;
            if !patched
                && (opts.verify || rel.ends_with(".dll") || rel.ends_with(".json"))
                && sha256_lower(src)? != sha
            {
                bad = true;
            }
            Ok((
                rel.clone(),
                PlacedMeta {
                    size: *size,
                    sha256: Some(sha),
                    patched: if patched { Some(true) } else { None },
                },
                bad,
            ))
        })
        .collect::<Result<Vec<_>>>()?;

    let mut bad_files = Vec::new();
    let mut files_meta = BTreeMap::new();
    for (rel, meta, bad) in verified {
        if bad {
            bad_files.push(rel.clone());
        }
        files_meta.insert(rel, meta);
    }
    if !bad_files.is_empty() {
        bail!("copy verification failed: {}", bad_files.join(", "));
    }

    let asm_json = serde_json::json!({
        "player": player.to_string_lossy(),
        "dlls": opts.dlls.iter().map(|d| d.to_string_lossy().into_owned()).collect::<Vec<_>>(),
        "content": content.to_string_lossy(),
        "added_assemblies": added,
        "empty_player": info,
        "vendor_notes": vendor_notes,
        "game_settings_from_apk": settings_changed,
        "runtime_initialize_added": n_new,
        "unresolved_references": unresolved,
        "burst_direct_call_stubs": stubs,
        "player_env": run_env,
        "files": files_meta,
    });
    fs::write(
        out.join("recomp_assembly.json"),
        serde_json::to_string_pretty(&asm_json)?,
    )?;

    if !unresolved.is_empty() {
        warnings.push(format!(
            "WARNING unresolved references: {}",
            unresolved.keys().cloned().collect::<Vec<_>>().join(", ")
        ));
    }

    Ok(AssembleReport {
        added_assemblies: added.len(),
        runtime_initialize_added: n_new,
        native_vendor_dlls: natives.len(),
        warnings,
    })
}
