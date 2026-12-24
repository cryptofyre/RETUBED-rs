//! Native content conversion, texture transcoding, and mipmap group tagging.

pub mod audio_key;
pub mod bundles;
pub mod mipgroups;
pub mod transcode;

use anyhow::{bail, Context, Result};
use regex::Regex;
use retubed_core::procmon::{run_monitored_cancellable, watch_rule};
use retubed_core::progress::{emit_log, CancelToken, ProgressSink};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::Instant;
use zip::ZipArchive;

const MANIFEST: &str = "recomp_content.json";
const MANIFEST_VERSION: u32 = 1;
const DATA_UNITY3D: &str = "assets/bin/Data/data.unity3d";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContentBackend {
    Native,
    Python,
}

#[derive(Debug, Clone)]
pub struct ContentOptions {
    pub apk: PathBuf,
    pub container: PathBuf,
    pub out_dir: PathBuf,
    pub repo_root: PathBuf,
    pub jobs: Option<usize>,
    pub allow_unknown: bool,
    pub force: bool,
    pub verify: bool,
    pub backend: ContentBackend,
    pub python_exe: String,
    pub addons: Vec<PathBuf>,
}

#[derive(Debug, Clone)]
pub struct ContentReport {
    pub wall_s: f64,
    pub manifest_sha256: String,
    pub bundles_converted: usize,
    pub shaders_clamped: usize,
}

#[derive(Debug, Clone)]
pub struct TexturesReport {
    pub tagged: usize,
    pub world_count: usize,
    pub files: usize,
    pub stamp_sha256: String,
    pub up_to_date: bool,
}

fn sha256_file(path: &Path) -> Result<String> {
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

fn sha256_bytes(bytes: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(bytes);
    hex::encode(h.finalize())
}

fn native_tool_hash(stage: &str) -> String {
    sha256_bytes(format!("retubed-content::native::{stage}::v{MANIFEST_VERSION}").as_bytes())
}

struct ExpectedHashes {
    supported: BTreeMap<String, String>,
    addons: BTreeMap<String, Vec<String>>,
}

/// Load expected build hashes from `<repo_root>/recomp/supported.json` (and any additional
/// content/addon entries declared in `recomp/player/convert_content.py`) without hardcoding
/// hex digests in source.
fn load_expected_hashes(repo_root: &Path) -> ExpectedHashes {
    let mut supported = BTreeMap::new();
    let mut addons: BTreeMap<String, Vec<String>> = BTreeMap::new();

    let rt = retubed_core::util::runtime_dir(repo_root);
    if let Ok(text) = fs::read_to_string(rt.join("supported.json")) {
        if let Ok(val) = serde_json::from_str::<serde_json::Value>(&text) {
            if let Some(game) = val.get("game") {
                if let Some(h) = game.get("apk_sha256").and_then(|v| v.as_str()) {
                    supported.insert("apk".to_string(), h.to_ascii_lowercase());
                }
                if let Some(h) = game.get("data_unity3d_sha256").and_then(|v| v.as_str()) {
                    supported.insert("data.unity3d".to_string(), h.to_ascii_lowercase());
                }
                if let Some(h) = game.get("container_sha256").and_then(|v| v.as_str()) {
                    supported.insert("footlong.base.hdog".to_string(), h.to_ascii_lowercase());
                }
                if let Some(map) = game.get("addons").and_then(|v| v.as_object()) {
                    for (k, v) in map {
                        let key = k.to_ascii_lowercase();
                        if let Some(h) = v.as_str() {
                            addons.insert(key, vec![h.to_ascii_lowercase()]);
                        } else if let Some(arr) = v.as_array() {
                            let list: Vec<String> = arr
                                .iter()
                                .filter_map(|x| x.as_str().map(|s| s.to_ascii_lowercase()))
                                .collect();
                            if !list.is_empty() {
                                addons.insert(key, list);
                            }
                        }
                    }
                }
            }
        }
    }

    // Supplement with SUPPORTED / ADDONS from convert_content.py when not yet in supported.json.
    if let Ok(py) = fs::read_to_string(rt.join("player").join("convert_content.py")) {
        let single_re = Regex::new(r#"'([^']+)':\s*'([0-9a-fA-F]{64})'"#).ok();
        let addon_re =
            Regex::new(r#"(?s)'([^']+)':\s*(?:'([0-9a-fA-F]{64})'|\(([^)]*)\))"#).ok();
        let hex_re = Regex::new(r#"'([0-9a-fA-F]{64})'"#).ok();
        let section_re = Regex::new(r"(?s)(SUPPORTED|ADDONS)\s*=\s*\{([^}]*)\}").ok();
        if let (Some(sre), Some(ere), Some(are), Some(hre)) =
            (section_re, single_re, addon_re, hex_re)
        {
            for cap in sre.captures_iter(&py) {
                let kind = &cap[1];
                let body = &cap[2];
                if kind == "SUPPORTED" {
                    for ec in ere.captures_iter(body) {
                        supported
                            .entry(ec[1].to_ascii_lowercase())
                            .or_insert_with(|| ec[2].to_ascii_lowercase());
                    }
                } else {
                    for ac in are.captures_iter(body) {
                        let key = ac[1].to_ascii_lowercase();
                        let mut hashes = Vec::new();
                        if let Some(m) = ac.get(2) {
                            hashes.push(m.as_str().to_ascii_lowercase());
                        } else if let Some(tup) = ac.get(3) {
                            for hc in hre.captures_iter(tup.as_str()) {
                                hashes.push(hc[1].to_ascii_lowercase());
                            }
                        }
                        if !hashes.is_empty() {
                            addons.entry(key).or_insert(hashes);
                        }
                    }
                }
            }
        }
    }

    ExpectedHashes { supported, addons }
}

fn identify_inputs(
    apk_or_dir: &Path,
    container: &Path,
    expected: &ExpectedHashes,
    allow_unknown: bool,
    progress: Option<&ProgressSink>,
) -> Result<BTreeMap<String, String>> {
    let mut info = BTreeMap::new();
    if apk_or_dir.is_dir() {
        let d = apk_or_dir.join(DATA_UNITY3D);
        if !d.is_file() {
            bail!("{}: no {DATA_UNITY3D} (not an unpacked APK?)", apk_or_dir.display());
        }
        info.insert("data.unity3d".to_string(), sha256_file(&d)?);
    } else {
        info.insert("apk".to_string(), sha256_file(apk_or_dir)?);
        let file = File::open(apk_or_dir)
            .with_context(|| format!("open {}", apk_or_dir.display()))?;
        let mut zip = ZipArchive::new(file)?;
        let mut entry = zip
            .by_name(DATA_UNITY3D)
            .with_context(|| format!("{DATA_UNITY3D} not found in {}", apk_or_dir.display()))?;
        let mut buf = Vec::with_capacity(entry.size() as usize);
        entry.read_to_end(&mut buf)?;
        info.insert("data.unity3d".to_string(), sha256_bytes(&buf));
    }
    info.insert("footlong.base.hdog".to_string(), sha256_file(container)?);

    let mut bad = Vec::new();
    for (k, v) in &info {
        if let Some(exp) = expected.supported.get(k) {
            if exp != v {
                emit_log(
                    progress,
                    format!("  {k}: {v} is not the supported build (expects {exp})"),
                );
                bad.push(k.clone());
            }
        }
    }
    if !bad.is_empty() && !allow_unknown {
        bail!("input is not the supported game build; stop (--allow-unknown to try anyway)");
    }
    Ok(info)
}

fn outputs_ok(out_dir: &Path, rec: &serde_json::Value, verify: bool) -> bool {
    let Some(outs) = rec.get("outputs").and_then(|v| v.as_object()) else {
        return false;
    };
    for (name, meta) in outs {
        let p = out_dir.join(name);
        let Ok(md) = fs::metadata(&p) else {
            return false;
        };
        if Some(md.len()) != meta.get("size").and_then(|v| v.as_u64()) {
            return false;
        }
        if verify {
            let Ok(got) = sha256_file(&p) else {
                return false;
            };
            if Some(got.as_str()) != meta.get("sha256").and_then(|v| v.as_str()) {
                return false;
            }
        }
    }
    let stage = rec.get("stage").and_then(|v| v.as_str()).unwrap_or("");
    !outs.is_empty() || stage == "fmodkey" || stage == "addons"
}

fn stage_is_current(
    man: &serde_json::Value,
    stage: &str,
    tool: &str,
    inputs: &BTreeMap<String, String>,
    out_dir: &Path,
    force: bool,
    verify: bool,
) -> bool {
    if force {
        return false;
    }
    let Some(rec) = man
        .get("stages")
        .and_then(|s| s.get(stage))
    else {
        return false;
    };
    if rec.get("tool").and_then(|v| v.as_str()) != Some(tool) {
        return false;
    }
    let inputs_val = serde_json::json!(inputs);
    if rec.get("inputs") != Some(&inputs_val) {
        return false;
    }
    outputs_ok(out_dir, rec, verify)
}

fn load_manifest(mpath: &Path) -> serde_json::Value {
    if let Ok(text) = fs::read_to_string(mpath) {
        if let Ok(val) = serde_json::from_str::<serde_json::Value>(&text) {
            if val.get("version").and_then(|v| v.as_u64()) == Some(MANIFEST_VERSION as u64) {
                return val;
            }
        }
    }
    serde_json::json!({
        "version": MANIFEST_VERSION,
        "stages": {}
    })
}

fn write_manifest(mpath: &Path, man: &serde_json::Value) -> Result<()> {
    let tmp = mpath.with_file_name(format!(
        "{}.tmp",
        mpath.file_name().unwrap_or_default().to_string_lossy()
    ));
    fs::write(&tmp, serde_json::to_vec_pretty(man)?)?;
    fs::rename(&tmp, mpath)?;
    Ok(())
}

fn plain_path_str(p: &Path) -> String {
    let s = p.to_string_lossy();
    if let Some(rest) = s.strip_prefix(r"\\?\UNC\") {
        format!(r"\\{rest}")
    } else if let Some(rest) = s.strip_prefix(r"\\?\") {
        rest.to_string()
    } else {
        s.into_owned()
    }
}

fn run_python_convert(
    opts: &ContentOptions,
    only: Option<&str>,
    progress: Option<&ProgressSink>,
    cancel: Option<&CancelToken>,
) -> Result<()> {
    let script = retubed_core::util::runtime_dir(&opts.repo_root)
        .join("player")
        .join("convert_content.py");
    let mut cmd = vec![
        opts.python_exe.clone(),
        plain_path_str(&script),
        plain_path_str(&opts.apk),
        "--out".to_string(),
        plain_path_str(&opts.out_dir),
        "--container".to_string(),
        plain_path_str(&opts.container),
    ];
    if let Some(j) = opts.jobs {
        cmd.push("--jobs".to_string());
        cmd.push(j.to_string());
    }
    if let Some(stages) = only {
        cmd.push("--only".to_string());
        cmd.push(stages.to_string());
    }
    if opts.force {
        cmd.push("--force".to_string());
    }
    if opts.verify {
        cmd.push("--verify".to_string());
    }
    if opts.allow_unknown {
        cmd.push("--allow-unknown".to_string());
    }
    for addon in &opts.addons {
        cmd.push("--addon".to_string());
        cmd.push(plain_path_str(addon));
    }

    let mut env: BTreeMap<String, String> = std::env::vars().collect();
    env.insert("PYTHONIOENCODING".to_string(), "utf-8".to_string());
    let log_path = opts.out_dir.join("convert_content_py.log");
    let rule = watch_rule(None);
    emit_log(
        progress,
        match only {
            Some(s) => format!("[content] delegating [{s}] to Python helper ..."),
            None => "[content] running full Python content conversion ...".to_string(),
        },
    );
    let res = run_monitored_cancellable(
        &cmd,
        Some(&opts.out_dir),
        Some(&log_path),
        Some(&env),
        &rule,
        false,
        cancel,
    )?;
    if res.killed {
        bail!("Python content helper was stopped (cancelled or low memory)");
    }
    if res.rc != 0 {
        bail!(
            "Python content helper exited with code {} (see {})",
            res.rc,
            log_path.display()
        );
    }
    Ok(())
}

fn bundle_stage_output_names(out_dir: &Path) -> Vec<String> {
    let mut names = Vec::new();
    if let Ok(rd) = fs::read_dir(out_dir) {
        for ent in rd.flatten() {
            let n = ent.file_name().to_string_lossy().into_owned();
            if n.starts_with("footlong.base") && n.ends_with(".hdog") {
                names.push(n);
            }
        }
    }
    names.sort();
    names.push("porttest_index.json".to_string());
    names
}

fn python_stage_needs_run(
    man: &serde_json::Value,
    stage: &str,
    expected_outputs: &[&str],
    inputs: &BTreeMap<String, String>,
    out_dir: &Path,
    force: bool,
    verify: bool,
) -> bool {
    if force {
        return true;
    }
    let Some(rec) = man.get("stages").and_then(|s| s.get(stage)) else {
        return true;
    };
    let inputs_val = serde_json::json!(inputs);
    if rec.get("inputs") != Some(&inputs_val) {
        return true;
    }
    for &name in expected_outputs {
        if !out_dir.join(name).is_file() {
            return true;
        }
    }
    !outputs_ok(out_dir, rec, verify)
}

fn discover_addons(opts: &ContentOptions, expected: &ExpectedHashes) -> Vec<PathBuf> {
    if !opts.addons.is_empty() {
        return opts.addons.clone();
    }
    if std::env::var("RECOMP_ADDONS_OFF").ok().as_deref() == Some("1") {
        return Vec::new();
    }
    let mut found = Vec::new();
    let mut seen: BTreeSet<String> = BTreeSet::new();
    let mut dirs: Vec<PathBuf> = Vec::new();
    if let Ok(d) = std::env::var("RECOMP_ADDONS_DIR") {
        if !d.is_empty() {
            dirs.push(PathBuf::from(d));
        }
    }
    if let Some(parent) = opts.container.parent() {
        dirs.push(parent.to_path_buf());
    }
    for d in dirs {
        for name in expected.addons.keys() {
            if !seen.contains(name) {
                let candidate = d.join(name);
                if candidate.is_file() {
                    seen.insert(name.clone());
                    found.push(candidate);
                }
            }
        }
    }
    found
}

/// Run the resumable content conversion stage (`inputs`, `bundles`, `resources`,
/// `loadingscene`, `addons`, `fmodkey`).
pub fn run_content_stage(
    opts: &ContentOptions,
    progress: Option<&ProgressSink>,
    cancel: Option<&CancelToken>,
) -> Result<ContentReport> {
    let t_all = Instant::now();
    if !opts.container.exists() {
        bail!("content container not found: {}", opts.container.display());
    }
    fs::create_dir_all(&opts.out_dir)?;
    let mpath = opts.out_dir.join(MANIFEST);

    if opts.backend == ContentBackend::Python {
        run_python_convert(opts, None, progress, cancel)?;
        let manifest_sha256 = if mpath.is_file() {
            sha256_file(&mpath)?
        } else {
            String::new()
        };
        return Ok(ContentReport {
            wall_s: (t_all.elapsed().as_secs_f64() * 10.0).round() / 10.0,
            manifest_sha256,
            bundles_converted: 0,
            shaders_clamped: 0,
        });
    }

    let expected = load_expected_hashes(&opts.repo_root);
    let mut man = load_manifest(&mpath);
    let mut bundles_converted = 0usize;
    let mut shaders_clamped = 0usize;

    // 1. inputs
    emit_log(progress, "[inputs] hashing the APK and the content container ...");
    let t0 = Instant::now();
    let inputs = identify_inputs(&opts.apk, &opts.container, &expected, opts.allow_unknown, progress)?;
    man["inputs"] = serde_json::json!(inputs);
    man["stages"]["inputs"] = serde_json::json!({
        "stage": "inputs",
        "seconds": (t0.elapsed().as_secs_f64() * 10.0).round() / 10.0
    });
    emit_log(progress, format!("[inputs] done ({:.0} s)", t0.elapsed().as_secs_f64()));

    if cancel.map_or(false, CancelToken::is_cancelled) {
        bail!("content conversion cancelled");
    }

    // 2. bundles (native)
    let th_bundles = native_tool_hash("bundles");
    if stage_is_current(&man, "bundles", &th_bundles, &inputs, &opts.out_dir, opts.force, opts.verify) {
        emit_log(progress, "[bundles] up to date");
    } else {
        emit_log(progress, "[bundles] running (native) ...");
        let t0 = Instant::now();
        let res = bundles::convert_bundles(
            &opts.container,
            &opts.out_dir,
            opts.jobs,
            bundles::DEFAULT_SPLIT_GIB,
            progress,
            cancel,
        )?;
        bundles_converted += res.stats.bundles;
        shaders_clamped += res.stats.tile_clamp_programs;
        let mut outs = serde_json::Map::new();
        for name in bundle_stage_output_names(&opts.out_dir) {
            let p = opts.out_dir.join(&name);
            outs.insert(
                name,
                serde_json::json!({
                    "size": fs::metadata(&p)?.len(),
                    "sha256": sha256_file(&p)?,
                }),
            );
        }
        man["stages"]["bundles"] = serde_json::json!({
            "stage": "bundles",
            "tool": th_bundles,
            "inputs": inputs,
            "outputs": outs,
            "seconds": (t0.elapsed().as_secs_f64() * 10.0).round() / 10.0,
        });
        write_manifest(&mpath, &man)?;
        emit_log(progress, format!("[bundles] done in {:.0} s", t0.elapsed().as_secs_f64()));
    }

    if cancel.map_or(false, CancelToken::is_cancelled) {
        bail!("content conversion cancelled");
    }

    // 3 & 4. resources & loadingscene (delegated to convert_content.py --only ...)
    let res_outputs = [
        "builtin_resources.unity3d",
        "builtin_resources.json",
        "i2languages.json",
    ];
    let ls_outputs = [
        "builtin_loadingscene_assets.unity3d",
        "builtin_loadingscene.unity3d",
        "builtin_loadingscene.json",
        "builtin_loadingscene_reference.json",
    ];
    let mut py_stages = Vec::new();
    if python_stage_needs_run(&man, "resources", &res_outputs, &inputs, &opts.out_dir, opts.force, opts.verify) {
        py_stages.push("resources");
    } else {
        emit_log(progress, "[resources] up to date");
    }
    if python_stage_needs_run(&man, "loadingscene", &ls_outputs, &inputs, &opts.out_dir, opts.force, opts.verify) {
        py_stages.push("loadingscene");
    } else {
        emit_log(progress, "[loadingscene] up to date");
    }
    if !py_stages.is_empty() {
        // Persist native stage records before invoking Python helper so it merges cleanly.
        write_manifest(&mpath, &man)?;
        let only = py_stages.join(",");
        run_python_convert(opts, Some(&only), progress, cancel)?;
        man = load_manifest(&mpath);
    }

    if cancel.map_or(false, CancelToken::is_cancelled) {
        bail!("content conversion cancelled");
    }

    // 5. addons (native)
    let th_addons = native_tool_hash("addons");
    let addon_candidates = discover_addons(opts, &expected);
    let mut wanted: BTreeMap<String, (PathBuf, String)> = BTreeMap::new();
    for p in addon_candidates {
        let name = p
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_ascii_lowercase();
        if !p.is_file() {
            emit_log(progress, format!("[addons] {}: not found, left out", p.display()));
            continue;
        }
        let h = sha256_file(&p)?;
        match expected.addons.get(&name) {
            Some(exp) if exp.iter().any(|x| x == &h) || opts.allow_unknown => {
                wanted.insert(name, (p, h));
            }
            Some(_) => {
                emit_log(
                    progress,
                    format!("[addons] {name}: {h} is not an add-on of the supported build, left out"),
                );
            }
            None if opts.allow_unknown => {
                wanted.insert(name, (p, h));
            }
            None => {
                emit_log(
                    progress,
                    format!("[addons] {name}: not a known add-on, left out"),
                );
            }
        }
    }
    for known in expected.addons.keys() {
        if !wanted.contains_key(known) {
            let stale = opts.out_dir.join(known);
            if stale.exists() {
                let _ = fs::remove_file(&stale);
                emit_log(progress, format!("[addons] {known}: removed (not among the inputs)"));
            }
        }
    }
    let addon_inputs: BTreeMap<String, String> = wanted
        .iter()
        .map(|(k, (_, h))| (k.clone(), h.clone()))
        .collect();
    if wanted.is_empty() {
        man["stages"]["addons"] = serde_json::json!({
            "stage": "addons",
            "tool": th_addons,
            "inputs": {},
            "outputs": {},
            "seconds": 0,
        });
        emit_log(progress, "[addons] none");
    } else if stage_is_current(&man, "addons", &th_addons, &addon_inputs, &opts.out_dir, opts.force, opts.verify) {
        let list: Vec<&str> = wanted.keys().map(String::as_str).collect();
        emit_log(progress, format!("[addons] up to date ({})", list.join(", ")));
    } else {
        let t0 = Instant::now();
        let mut outs = serde_json::Map::new();
        for (name, (src, _)) in &wanted {
            emit_log(progress, format!("[addons] {name}: running (native) ..."));
            let (out_path, _mod_name, size, stats) =
                bundles::convert_addon(src, &opts.out_dir, progress, cancel)?;
            bundles_converted += stats.bundles;
            shaders_clamped += stats.tile_clamp_programs;
            outs.insert(
                name.clone(),
                serde_json::json!({
                    "size": size,
                    "sha256": sha256_file(&out_path)?,
                }),
            );
        }
        man["stages"]["addons"] = serde_json::json!({
            "stage": "addons",
            "tool": th_addons,
            "inputs": addon_inputs,
            "outputs": outs,
            "seconds": (t0.elapsed().as_secs_f64() * 10.0).round() / 10.0,
        });
        write_manifest(&mpath, &man)?;
        emit_log(progress, format!("[addons] done in {:.0} s", t0.elapsed().as_secs_f64()));
    }

    if cancel.map_or(false, CancelToken::is_cancelled) {
        bail!("content conversion cancelled");
    }

    // 6. fmodkey (native in-memory verification; key is never printed or written)
    let th_key = native_tool_hash("fmodkey");
    if stage_is_current(&man, "fmodkey", &th_key, &inputs, &opts.out_dir, opts.force, opts.verify) {
        emit_log(progress, "[fmodkey] up to date");
    } else {
        emit_log(progress, "[fmodkey] verifying audio bank key (native) ...");
        let t0 = Instant::now();
        let key_len = audio_key::verify_audio_key(&opts.apk, &opts.container)?;
        emit_log(
            progress,
            format!(
                "Audio bank key derived and verified against a bank header ({key_len} characters; not printed, not written)"
            ),
        );
        man["stages"]["fmodkey"] = serde_json::json!({
            "stage": "fmodkey",
            "tool": th_key,
            "inputs": inputs,
            "outputs": {},
            "seconds": (t0.elapsed().as_secs_f64() * 10.0).round() / 10.0,
        });
        write_manifest(&mpath, &man)?;
    }

    write_manifest(&mpath, &man)?;
    let manifest_sha256 = sha256_file(&mpath)?;
    let wall_s = (t_all.elapsed().as_secs_f64() * 10.0).round() / 10.0;
    emit_log(
        progress,
        format!("content ready in {}: {wall_s} s this run; manifest {MANIFEST}", opts.out_dir.display()),
    );

    Ok(ContentReport {
        wall_s,
        manifest_sha256,
        bundles_converted,
        shaders_clamped,
    })
}

/// Run the 100% native `textures` stage (`mipgroups::build_for_install`).
pub fn run_textures_stage(
    work_content: &Path,
    game_content: Option<&Path>,
    jobs: Option<usize>,
    progress: Option<&ProgressSink>,
    cancel: Option<&CancelToken>,
) -> Result<TexturesReport> {
    let (stamp, up_to_date) =
        mipgroups::build_for_install(work_content, game_content, jobs, progress, cancel)?;
    let stamp_path = work_content.join(mipgroups::STAMP);
    let stamp_sha256 = if stamp_path.is_file() {
        sha256_file(&stamp_path)?
    } else {
        String::new()
    };
    Ok(TexturesReport {
        tagged: stamp.tagged,
        world_count: stamp.world,
        files: stamp.entries.len(),
        stamp_sha256,
        up_to_date,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn load_expected_hashes_parses_addon_tuple() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..");
        let expected = load_expected_hashes(&root);
        let hashes = expected
            .addons
            .get("footlong.preorder_meta.hdog")
            .expect("footlong.preorder_meta.hdog entry");
        assert!(
            hashes.contains(
                &"6deafa3eba338aa1f01ff962930f48474c4aa3072bba7b1c61bc79dfda948918".to_string()
            ),
            "missing v200599+ preorder hash: {hashes:?}"
        );
        assert!(
            hashes.contains(
                &"3a15ae902d5c9018d5875cfc71161c4d8bb64daf6a66c190d03c1168004f0874".to_string()
            ),
            "missing earlier preorder hash: {hashes:?}"
        );
    }

    #[test]
    fn plain_path_str_strips_windows_verbatim_prefix() {
        assert_eq!(
            plain_path_str(Path::new(r"\\?\Games\RETUBED\tool.py")),
            r"Games\RETUBED\tool.py"
        );
        let unc_in = format!(r"\\?\UNC\{}", ["host", "share", "file.py"].join(r"\"));
        let unc_exp = format!(r"\\{}", ["host", "share", "file.py"].join(r"\"));
        assert_eq!(plain_path_str(Path::new(&unc_in)), unc_exp);
        assert_eq!(
            plain_path_str(Path::new(r"Games\RETUBED\tool.py")),
            r"Games\RETUBED\tool.py"
        );
    }
}
