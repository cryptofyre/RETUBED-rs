use anyhow::{bail, Context, Result};
use clap::{Args, Parser, Subcommand};
use rayon::prelude::*;
use retubed_assemble::{assemble, AssembleOptions};
use retubed_core::manifest::file_sha256;
use retubed_core::progress::stdout_sink;
use retubed_derive::derive as run_derive;
use retubed_patch::{run_patch_stage, PatchMode, PatchOptions};
use retubed_pipeline::{
    abs_path, print_summary, run_content_stage, run_convert, run_textures_stage, ContentBackend,
    ContentOptions, ConvertConfig, LockGuard,
};
use retubed_sanitize::{format_log as sanitize_format_log, sanitize_tree};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

#[derive(Parser)]
#[command(name = "retubed-recomp", version, about = "RETUBED native Rust recompiler")]
struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Run the full conversion pipeline (drop-in replacement for recomp/convert.py)
    Convert(ConvertArgs),
    /// Sanitize recovered C# files in parallel
    Sanitize(SanitizeArgs),
    /// Regenerate derived game-data tables from APK and Rewind output
    Derive(DeriveArgs),
    /// Run the patch stage (native in-memory VFS + persistent Python worker)
    Patch(PatchArgs),
    /// Convert APK + base container content assets
    Content(ContentCliArgs),
    /// Tag converted content textures with mip-streaming groups
    Textures(TexturesCliArgs),
    /// Assemble the playable folder from empty player, DLLs, and converted content
    Assemble(AssembleCliArgs),
    /// Regenerate RELEASE_FILES.tsv and update build_id / launcher hash in release.json
    RefreshRelease(RefreshReleaseArgs),
}

#[derive(Args, Clone)]
struct ConvertArgs {
    apk: PathBuf,
    #[arg(long)]
    work: PathBuf,
    #[arg(long)]
    out: PathBuf,
    #[arg(long)]
    stages: Option<String>,
    #[arg(long, default_value = "")]
    force: String,
    #[arg(long)]
    rewind: Option<PathBuf>,
    #[arg(long)]
    threads: Option<usize>,
    #[arg(long)]
    recover_jobs: Option<usize>,
    #[arg(long)]
    min_free_gb: Option<f64>,
    #[arg(long)]
    keep_runs: bool,
    #[arg(long)]
    player: Option<PathBuf>,
    #[arg(long)]
    roslyn: Option<PathBuf>,
    #[arg(long)]
    gen_entities: Option<PathBuf>,
    #[arg(long)]
    gen_unity: Option<PathBuf>,
    #[arg(long)]
    netstandard: Vec<PathBuf>,
    #[arg(long)]
    ilpp_codegen: Option<PathBuf>,
    #[arg(long)]
    ilpp_probe: Vec<PathBuf>,
    #[arg(long, default_value = "off")]
    ilpp_burst: String,
    #[arg(long, default_value = "auto")]
    burst_aot: String,
    #[arg(long)]
    cecil: Option<PathBuf>,
    #[arg(long)]
    unity_packages: Option<PathBuf>,
    #[arg(long)]
    tools: Option<PathBuf>,
    #[arg(long, default_value = "shim")]
    ugate: String,
    #[arg(long)]
    keep_going: bool,
    #[arg(long)]
    patch_effects: bool,
    #[arg(long, default_value = "native-only")]
    patch_mode: String,
    #[arg(long)]
    port_root: Option<PathBuf>,
    #[arg(long)]
    data: Option<PathBuf>,
    #[arg(long)]
    empty_player: Option<PathBuf>,
    #[arg(long)]
    vendor: Option<PathBuf>,
    #[arg(long)]
    settings_from_apk: bool,
    #[arg(long)]
    content_jobs: Option<usize>,
    #[arg(long, default_value = "auto")]
    content_beside: String,
    #[arg(long, default_value = "link")]
    content_mode: String,
    #[arg(long, default_value = "native")]
    content_backend: String,
    #[arg(long, default_value = "native")]
    textures_backend: String,
    #[arg(long)]
    allow_unknown: bool,
    #[arg(long)]
    addon: Vec<PathBuf>,
    #[arg(long)]
    no_xr_layer: bool,
    #[arg(long, default_value = "python")]
    python: String,
}

impl From<ConvertArgs> for ConvertConfig {
    fn from(a: ConvertArgs) -> Self {
        Self {
            apk: a.apk,
            work: a.work,
            out: a.out,
            stages: a.stages,
            force: a.force,
            rewind: a.rewind,
            threads: a.threads,
            recover_jobs: a.recover_jobs,
            min_free_gb: a.min_free_gb,
            keep_runs: a.keep_runs,
            player: a.player,
            roslyn: a.roslyn,
            gen_entities: a.gen_entities,
            gen_unity: a.gen_unity,
            netstandard: a.netstandard,
            ilpp_codegen: a.ilpp_codegen,
            ilpp_probe: a.ilpp_probe,
            ilpp_burst: a.ilpp_burst,
            burst_aot: a.burst_aot,
            cecil: a.cecil,
            unity_packages: a.unity_packages,
            tools: a.tools,
            ugate: a.ugate,
            keep_going: a.keep_going,
            patch_effects: a.patch_effects,
            patch_mode: a.patch_mode,
            port_root: a.port_root,
            data: a.data,
            empty_player: a.empty_player,
            vendor: a.vendor,
            settings_from_apk: a.settings_from_apk,
            content_jobs: a.content_jobs,
            content_beside: a.content_beside,
            content_mode: a.content_mode,
            content_backend: a.content_backend,
            textures_backend: a.textures_backend,
            allow_unknown: a.allow_unknown,
            addons: a.addon,
            no_xr_layer: a.no_xr_layer,
            python: a.python,
        }
    }
}

#[derive(Args)]
struct SanitizeArgs {
    #[arg(long)]
    src: PathBuf,
    #[arg(long)]
    dst: PathBuf,
}

#[derive(Args)]
struct DeriveArgs {
    #[arg(long)]
    apk: PathBuf,
    #[arg(long)]
    rewind: PathBuf,
    #[arg(long)]
    out: PathBuf,
    #[arg(long)]
    build_map: Option<PathBuf>,
    #[arg(long, default_value = "v200609")]
    build: String,
    #[arg(long)]
    slots: Option<PathBuf>,
    #[arg(long)]
    port_root: Option<PathBuf>,
    #[arg(long)]
    check: Option<PathBuf>,
}

#[derive(Args)]
struct PatchArgs {
    #[arg(long)]
    src: PathBuf,
    #[arg(long)]
    port_root: Option<PathBuf>,
    #[arg(long)]
    reports: Option<PathBuf>,
    #[arg(long)]
    log: Option<PathBuf>,
    #[arg(long)]
    effects: Option<PathBuf>,
    #[arg(long, default_value = "v200609")]
    game_version: String,
    #[arg(long, default_value = "native-only")]
    mode: String,
    #[arg(long)]
    keep_going: bool,
    #[arg(long, default_value = "python")]
    python: String,
}

#[derive(Args)]
struct ContentCliArgs {
    #[arg(long)]
    apk: PathBuf,
    #[arg(long)]
    container: PathBuf,
    #[arg(long)]
    out: PathBuf,
    #[arg(long)]
    port_root: Option<PathBuf>,
    #[arg(long)]
    jobs: Option<usize>,
    #[arg(long)]
    allow_unknown: bool,
    #[arg(long)]
    force: bool,
    #[arg(long)]
    verify: bool,
    #[arg(long, default_value = "native")]
    backend: String,
    #[arg(long, default_value = "python")]
    python: String,
    #[arg(long)]
    addon: Vec<PathBuf>,
}

#[derive(Args)]
struct TexturesCliArgs {
    #[arg(long)]
    content: PathBuf,
    #[arg(long)]
    game: Option<PathBuf>,
    #[arg(long)]
    jobs: Option<usize>,
}

#[derive(Args)]
struct AssembleCliArgs {
    #[arg(long)]
    player: PathBuf,
    #[arg(long, required = true)]
    dlls: Vec<PathBuf>,
    #[arg(long)]
    content: PathBuf,
    #[arg(long)]
    out: PathBuf,
    #[arg(long)]
    vendor: Option<PathBuf>,
    #[arg(long)]
    apk: Option<PathBuf>,
    #[arg(long)]
    container: Option<PathBuf>,
    #[arg(long, default_value = "link")]
    content_mode: String,
    #[arg(long, default_value = "")]
    replace: String,
    #[arg(long)]
    force: bool,
    #[arg(long)]
    verify: bool,
    #[arg(long)]
    allow_no_fmod: bool,
    #[arg(long)]
    game_settings_from_apk: Option<PathBuf>,
    #[arg(long)]
    xr_layer: Option<PathBuf>,
    #[arg(long)]
    burst_lib: Option<PathBuf>,
    #[arg(long)]
    port_root: Option<PathBuf>,
    #[arg(long, default_value = "python")]
    python: String,
}

#[derive(Args)]
struct RefreshReleaseArgs {
    /// Path to the release app/ directory containing release.json
    #[arg(long)]
    install: PathBuf,
}

fn sha256_bytes_lower(bytes: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(bytes);
    hex::encode(h.finalize())
}

fn is_skipped_release_entry(rel: &str) -> bool {
    if matches!(
        rel,
        "RELEASE_FILES.tsv" | "release.json" | "release.json.tmp"
    ) {
        return true;
    }
    if rel.ends_with(".pyc") {
        return true;
    }
    rel.split('/').any(|seg| seg == "__pycache__")
}

fn refresh_release(install_dir: &Path) -> Result<()> {
    let rel_json_path = install_dir.join("release.json");
    if !rel_json_path.is_file() {
        println!(
            "refresh-release: no release.json in {}; skipping",
            install_dir.display()
        );
        return Ok(());
    }
    let raw = fs::read_to_string(&rel_json_path)
        .with_context(|| format!("read {}", rel_json_path.display()))?;
    let mut doc: serde_json::Value = match serde_json::from_str(&raw) {
        Ok(v) => v,
        Err(e) => {
            println!("refresh-release: invalid release.json ({e}); skipping");
            return Ok(());
        }
    };
    let Some(obj) = doc.as_object_mut() else {
        println!("refresh-release: release.json is not an object; skipping");
        return Ok(());
    };

    let is_overlay = obj
        .get("standalone_overlay")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    let has_tools_obj = obj.get("tools").map_or(false, |v| v.is_object());
    let has_layout_runtime = obj
        .get("layout")
        .and_then(|v| v.as_object())
        .map_or(false, |l| l.contains_key("player") && l.contains_key("dotnet"));
    let has_disk_runtime = install_dir.join("player").is_dir() && install_dir.join("tools").is_dir();

    if is_overlay || !(has_tools_obj && has_layout_runtime || has_disk_runtime) {
        let is_native_rust = obj
            .get("native_rust")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        if !is_overlay && is_native_rust {
            obj.insert("standalone_overlay".into(), serde_json::json!(true));
            let mut json_out = serde_json::to_string_pretty(&doc)?;
            json_out.push('\n');
            let _ = fs::write(&rel_json_path, json_out);
        }
        println!(
            "refresh-release: {} is a standalone overlay (missing player/tools/dotnet runtime); leaving RELEASE_FILES.tsv unchanged",
            install_dir.display()
        );
        return Ok(());
    }

    let mut entries: Vec<(String, PathBuf)> = Vec::new();
    for e in WalkDir::new(install_dir).into_iter().filter_map(|e| e.ok()) {
        if !e.file_type().is_file() {
            continue;
        }
        let rel = e
            .path()
            .strip_prefix(install_dir)
            .with_context(|| format!("strip prefix on {}", e.path().display()))?
            .to_string_lossy()
            .replace('\\', "/");
        if is_skipped_release_entry(&rel) {
            continue;
        }
        entries.push((rel, e.into_path()));
    }

    let mut rows: Vec<(String, u64, String)> = entries
        .into_par_iter()
        .map(|(rel, p)| -> Result<(String, u64, String)> {
            let size = fs::metadata(&p)
                .with_context(|| format!("stat {}", p.display()))?
                .len();
            let sha = file_sha256(&p)?.to_ascii_lowercase();
            Ok((rel, size, sha))
        })
        .collect::<Result<Vec<_>>>()?;
    rows.sort_by(|a, b| a.0.cmp(&b.0));

    let mut table = String::from("path\tsize\tsha256\n");
    for (rel, size, sha) in &rows {
        table.push_str(&format!("{rel}\t{size}\t{sha}\n"));
    }
    let build_id = sha256_bytes_lower(table.as_bytes());

    let tsv_path = install_dir.join("RELEASE_FILES.tsv");
    fs::write(&tsv_path, &table)
        .with_context(|| format!("write {}", tsv_path.display()))?;

    obj.remove("standalone_overlay");
    obj.insert("files".into(), serde_json::json!("RELEASE_FILES.tsv"));
    obj.insert("build_id".into(), serde_json::json!(build_id));
    if install_dir.join("retubed-recomp.exe").is_file() {
        obj.insert(
            "native_recomp".into(),
            serde_json::json!("retubed-recomp.exe"),
        );
    }
    if let Some(parent) = install_dir.parent() {
        let launcher = parent.join("RETUBED.exe");
        if launcher.is_file() {
            let launcher_sha = file_sha256(&launcher)?.to_ascii_lowercase();
            obj.insert(
                "launcher".into(),
                serde_json::json!({
                    "program": "../RETUBED.exe",
                    "sha256": launcher_sha,
                }),
            );
        }
    }

    let mut json_out = serde_json::to_string_pretty(&doc)?;
    json_out.push('\n');
    fs::write(&rel_json_path, json_out)
        .with_context(|| format!("write {}", rel_json_path.display()))?;

    println!(
        "refresh-release: wrote {} ({} files, build_id {})",
        tsv_path.display(),
        rows.len(),
        &build_id[..16]
    );
    Ok(())
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    let sink = stdout_sink();
    match cli.cmd {
        Cmd::Convert(a) => {
            let work_dir = abs_path(&a.work)?;
            let _lock = LockGuard::acquire(&work_dir)?;
            let summary = run_convert(a.into(), Some(&sink), None)?;
            print_summary(&summary);
            Ok(())
        }
        Cmd::Sanitize(a) => {
            let rep = sanitize_tree(&a.src, &a.dst)?;
            print!("{}", sanitize_format_log(&a.dst, &rep));
            Ok(())
        }
        Cmd::Derive(a) => {
            let root = a.port_root.unwrap_or_else(|| PathBuf::from("."));
            let patches = root.join("port").join("patches");
            let slots = a.slots.unwrap_or_else(|| {
                retubed_core::util::runtime_dir(&root)
                    .join("derive")
                    .join(format!("slots.{}.json", a.build))
            });
            let written = run_derive(
                &a.apk,
                &a.rewind,
                &a.out,
                a.build_map.as_deref(),
                &a.build,
                &slots,
                &patches,
            )?;
            let mut bad = 0usize;
            for (name, sha) in written {
                if let Some(ref chk) = a.check {
                    let ref_sha = file_sha256(&chk.join(&name))?.to_lowercase();
                    let same = ref_sha == sha;
                    if !same {
                        bad += 1;
                    }
                    println!(
                        "{}  {name}: sha256 {}",
                        if same { "IDENTICAL" } else { "DIFFERENT" },
                        &sha[..16]
                    );
                } else {
                    println!("{name}: sha256 {}", &sha[..16]);
                }
            }
            if bad > 0 {
                bail!("{bad} table(s) differed from reference");
            }
            Ok(())
        }
        Cmd::Patch(a) => {
            let root = a.port_root.unwrap_or_else(|| PathBuf::from("."));
            let patches_dir = root.join("port").join("patches");
            let reports_dir = a.reports.unwrap_or_else(|| a.src.join("..").join("reports"));
            let log_path = a.log.unwrap_or_else(|| a.src.join("..").join("patch.log"));
            let mode = PatchMode::parse(&a.mode)?;
            let mut env: BTreeMap<String, String> = std::env::vars().collect();
            env.insert(
                "PORT_SRC".into(),
                abs_path(&a.src)?.to_string_lossy().into_owned(),
            );
            env.insert(
                "PORT_REPORTS".into(),
                abs_path(&reports_dir)?.to_string_lossy().into_owned(),
            );
            env.insert("PORT_GAME_VERSION".into(), a.game_version.clone());
            env.insert("PYTHONDONTWRITEBYTECODE".into(), "1".into());
            let opts = PatchOptions {
                src_tree: abs_path(&a.src)?,
                port_root: abs_path(&root)?,
                patches_dir: abs_path(&patches_dir)?,
                reports_dir: abs_path(&reports_dir)?,
                log_path: abs_path(&log_path)?,
                effects_path: a.effects,
                game_version: a.game_version,
                keep_going: a.keep_going,
                mode,
                ugate_mode: "shim".into(),
                python_exe: a.python,
                env,
                progress: Some(sink),
                cancel: None,
            };
            run_patch_stage(&opts)?;
            Ok(())
        }
        Cmd::Content(a) => {
            let backend = match a.backend.as_str() {
                "native" => ContentBackend::Native,
                "python" => ContentBackend::Python,
                other => bail!("unknown --backend {other:?}; expected native|python"),
            };
            let root = a.port_root.unwrap_or_else(|| PathBuf::from("."));
            let opts = ContentOptions {
                apk: abs_path(&a.apk)?,
                container: abs_path(&a.container)?,
                out_dir: abs_path(&a.out)?,
                repo_root: abs_path(&root)?,
                jobs: a.jobs,
                allow_unknown: a.allow_unknown,
                force: a.force,
                verify: a.verify,
                backend,
                python_exe: a.python,
                addons: a.addon,
            };
            let rep = run_content_stage(&opts, Some(&sink), None)?;
            println!(
                "content: {} bundles converted, {} shaders clamped in {:.1} s (manifest {})",
                rep.bundles_converted,
                rep.shaders_clamped,
                rep.wall_s,
                &rep.manifest_sha256[..rep.manifest_sha256.len().min(16)]
            );
            Ok(())
        }
        Cmd::Textures(a) => {
            let work = abs_path(&a.content)?;
            let game = a.game.as_deref().map(abs_path).transpose()?;
            let rep = run_textures_stage(&work, game.as_deref(), a.jobs, Some(&sink), None)?;
            if rep.up_to_date {
                println!("textures: up to date");
            } else {
                println!(
                    "textures: {} tagged, {} world textures across {} files",
                    rep.tagged, rep.world_count, rep.files
                );
            }
            Ok(())
        }
        Cmd::Assemble(a) => {
            let root = a.port_root.unwrap_or_else(|| PathBuf::from("."));
            let replace: Vec<String> = a
                .replace
                .split(',')
                .filter(|s| !s.is_empty())
                .map(str::to_string)
                .collect();
            let rep = assemble(&AssembleOptions {
                player: a.player,
                dlls: a.dlls,
                content: a.content,
                out: a.out,
                vendor: a.vendor,
                apk: a.apk,
                container: a.container,
                content_mode: a.content_mode,
                replace,
                force: a.force,
                verify: a.verify,
                allow_no_fmod: a.allow_no_fmod,
                game_settings_from_apk: a.game_settings_from_apk,
                xr_layer: a.xr_layer,
                burst_lib: a.burst_lib,
                repo_root: abs_path(&root)?,
                python_exe: a.python,
                progress: Some(sink),
            })?;
            for w in rep.warnings {
                eprintln!("{w}");
            }
            println!(
                "assembled: {} assemblies ({} RIOL), {} native vendor DLLs",
                rep.added_assemblies, rep.runtime_initialize_added, rep.native_vendor_dlls
            );
            Ok(())
        }
        Cmd::RefreshRelease(a) => refresh_release(&abs_path(&a.install)?),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refresh_release_updates_real_layout_and_skips_overlay() {
        let tmp = tempfile::tempdir().unwrap();
        let top = tmp.path();
        let app = top.join("app");
        fs::create_dir_all(app.join("player")).unwrap();
        fs::create_dir_all(app.join("tools").join("__pycache__")).unwrap();
        fs::create_dir_all(app.join("dotnet")).unwrap();

        fs::write(top.join("RETUBED.exe"), b"launcher-bytes").unwrap();
        fs::write(app.join("retubed-recomp.exe"), b"recomp-bytes").unwrap();
        fs::write(app.join("player").join("a.bin"), b"abc").unwrap();
        fs::write(app.join("tools").join("__pycache__").join("x.pyc"), b"pyc").unwrap();
        fs::write(app.join("tools").join("keep.pyc"), b"pyc").unwrap();
        fs::write(
            app.join("release.json"),
            r#"{"name":"RETUBED","version":"0.2.19","layout":{"player":"player","dotnet":"dotnet"},"tools":{}}"#,
        )
        .unwrap();

        refresh_release(&app).unwrap();

        let tsv = fs::read_to_string(app.join("RELEASE_FILES.tsv")).unwrap();
        assert!(tsv.starts_with("path\tsize\tsha256\n"));
        assert!(tsv.contains("player/a.bin\t3\t"));
        assert!(tsv.contains("retubed-recomp.exe\t12\t"));
        assert!(!tsv.contains("RELEASE_FILES.tsv"));
        assert!(!tsv.contains("release.json"));
        assert!(!tsv.contains("__pycache__"));
        assert!(!tsv.contains(".pyc"));

        let doc: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(app.join("release.json")).unwrap()).unwrap();
        assert_eq!(doc["build_id"].as_str().unwrap(), sha256_bytes_lower(tsv.as_bytes()));
        assert_eq!(doc["native_recomp"].as_str().unwrap(), "retubed-recomp.exe");
        assert_eq!(
            doc["launcher"]["sha256"].as_str().unwrap(),
            sha256_bytes_lower(b"launcher-bytes")
        );

        // Standalone overlay must be left untouched (no RELEASE_FILES.tsv created).
        let ov_tmp = tempfile::tempdir().unwrap();
        let ov_app = ov_tmp.path().join("app");
        fs::create_dir_all(&ov_app).unwrap();
        fs::write(
            ov_app.join("release.json"),
            r#"{"name":"RETUBED","standalone_overlay":true}"#,
        )
        .unwrap();
        refresh_release(&ov_app).unwrap();
        assert!(!ov_app.join("RELEASE_FILES.tsv").exists());
    }
}
