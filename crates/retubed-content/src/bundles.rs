use crate::transcode::{patch_bundle, TranscodeStats, TARGET_PLATFORM_STANDALONE_WIN64};
use anyhow::{bail, Context, Result};
use flate2::{Compression, GzBuilder};
use rayon::ThreadPoolBuilder;
use retubed_core::procmon::machine_memory;
use retubed_core::progress::{emit_log, CancelToken, ProgressEvent, ProgressSink};
use retubed_formats::hdog::{read_catalog, read_entry, read_manifest, HdogEntry, HdogWriter};
use retubed_formats::typetree::TypeTreeSFile;
use retubed_formats::unityfs::read_bundle_full;
use serde::Serialize;
use std::collections::{BTreeMap, HashSet};
use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::Instant;

pub const DEFAULT_SPLIT_GIB: f64 = 3.75;
const WORKER_GB: f64 = 0.75;
const RESERVE_GB: f64 = 2.0;
const LOW_FREE_GB: f64 = 3.0;
const ENTRY_BASE: u64 = 150 << 20;
const ENTRY_FACTOR: u64 = 64;
const GIB_U64: u64 = 1 << 30;
const GIB_F64: f64 = 1073741824.0;
const MAX_HDOG_SIZE: u64 = 1u64 << 32;

pub fn entry_cost(entry: &HdogEntry) -> u64 {
    if &entry.fourcc == b"FMBK" {
        (entry.size as u64).saturating_mul(2)
    } else {
        ENTRY_BASE.saturating_add((entry.size as u64).saturating_mul(ENTRY_FACTOR))
    }
}

pub fn work_budget(free: Option<u64>) -> Option<u64> {
    let f = free.filter(|&x| x > 0)?;
    let reserve = (RESERVE_GB * GIB_F64) as u64;
    Some(f.saturating_sub(reserve).max(GIB_U64))
}

pub fn default_jobs(free: Option<u64>, cores: Option<usize>) -> usize {
    let cores = cores
        .filter(|&c| c > 0)
        .unwrap_or_else(|| std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4));
    let Some(f) = free.filter(|&x| x > 0) else {
        return cores;
    };
    let carried = ((f as f64 / GIB_F64 - RESERVE_GB) / WORKER_GB) as isize;
    carried.max(1).min(cores as isize) as usize
}

/// Deterministic gzip compression (`mtime = 0`) so two conversions of the same input match byte-for-byte.
pub fn gzip_deterministic(data: &[u8]) -> Result<Vec<u8>> {
    let mut enc = GzBuilder::new()
        .mtime(0)
        .write(Vec::new(), Compression::default());
    enc.write_all(data)?;
    Ok(enc.finish()?)
}

fn is_bundle_fourcc(fourcc: &[u8; 4]) -> bool {
    fourcc == b"UABP" || fourcc == b"UABR"
}

fn read_entry_at(path: &Path, off: u32, size: u32) -> Result<Vec<u8>> {
    let mut f = File::open(path).with_context(|| format!("open {}", path.display()))?;
    f.seek(SeekFrom::Start(off as u64))?;
    let mut buf = vec![0u8; size as usize];
    f.read_exact(&mut buf)?;
    Ok(buf)
}

#[derive(Debug, Clone)]
pub struct BundlesResult {
    pub files: Vec<PathBuf>,
    pub entries_written: usize,
    pub bundles_verified: usize,
    pub stats: TranscodeStats,
}

#[derive(Serialize)]
struct IndexEntry {
    name: String,
    offset: u32,
    size: u32,
}

#[derive(Serialize)]
struct SceneEntry {
    bundle: String,
    dependencies: Vec<String>,
}

#[derive(Serialize)]
struct PorttestIndex {
    container: String,
    module: String,
    primary: String,
    files: Vec<String>,
    bundles: Vec<IndexEntry>,
    banks: Vec<IndexEntry>,
    scenes: Vec<SceneEntry>,
}

fn verify_hdog_file(path: &Path, expected: &[HdogEntry]) -> Result<usize> {
    let back = read_manifest(path)?;
    if back.len() != expected.len() {
        bail!(
            "{}: manifest count mismatch (got {}, expected {})",
            path.display(),
            back.len(),
            expected.len()
        );
    }
    for (b, e) in back.iter().zip(expected.iter()) {
        if (b.name.as_str(), b.off, b.size) != (e.name.as_str(), e.off, e.size) {
            bail!(
                "{}: manifest entry mismatch for {} (got {:?}, expected {:?})",
                path.display(),
                e.name,
                b,
                e
            );
        }
    }
    let mut nb = 0usize;
    let mut f = File::open(path)?;
    for e in &back {
        if !is_bundle_fourcc(&e.fourcc) {
            continue;
        }
        f.seek(SeekFrom::Start(e.off as u64))?;
        let mut buf = vec![0u8; e.size as usize];
        f.read_exact(&mut buf)?;
        let bundle = read_bundle_full(&buf)
            .with_context(|| format!("verify bundle {} in {}", e.name, path.display()))?;
        for node in &bundle.nodes {
            if node.path.ends_with(".resS") || node.path.ends_with(".resource") {
                continue;
            }
            if node.flags & 4 != 0 || (node.data.len() >= 48 && u32::from_be_bytes([node.data[8], node.data[9], node.data[10], node.data[11]]) == 22) {
                let sf = TypeTreeSFile::parse(node.data.clone())
                    .with_context(|| format!("verify SerializedFile {} in {}", node.path, e.name))?;
                if sf.target_platform != TARGET_PLATFORM_STANDALONE_WIN64 {
                    bail!(
                        "bundle {} ({}) has target_platform {} instead of {}",
                        e.name,
                        node.path,
                        sf.target_platform,
                        TARGET_PLATFORM_STANDALONE_WIN64
                    );
                }
            }
        }
        nb += 1;
    }
    Ok(nb)
}

fn free_phys_opt() -> Option<u64> {
    let (_, avail) = machine_memory();
    (avail > 0).then_some(avail)
}

struct TranscodeMsg {
    idx: usize,
    entry: HdogEntry,
    result: Result<(Vec<u8>, TranscodeStats)>,
}

/// Native port of `build_test_content.py --all` using a bounded-memory, in-order parallel worker pool.
pub fn convert_bundles(
    container: &Path,
    out_dir: &Path,
    requested_jobs: Option<usize>,
    split_gib: f64,
    progress: Option<&ProgressSink>,
    cancel: Option<&CancelToken>,
) -> Result<BundlesResult> {
    let t0 = Instant::now();
    fs::create_dir_all(out_dir)?;

    let entries = read_manifest(container)?;
    let catalog = read_catalog(container)?;
    let deps_map = catalog
        .get("BundleDependencyMap")
        .and_then(|v| v.as_object());

    let info_entry = entries
        .iter()
        .find(|e| &e.fourcc == b"INFO")
        .context("container missing INFO entry")?
        .clone();

    let work: Vec<HdogEntry> = entries
        .iter()
        .filter(|e| &e.fourcc == b"FMBK" || (&e.fourcc != b"INFO" && is_bundle_fourcc(&e.fourcc)))
        .cloned()
        .collect();

    let by_name: HashSet<&str> = work.iter().map(|e| e.name.as_str()).collect();
    let default_scenes = ["footlong.base_StartScreen", "footlong.base_Sandbox_IndoorRange"];
    let scenes: Vec<String> = default_scenes
        .iter()
        .filter(|s| by_name.contains(**s))
        .map(|s| s.to_string())
        .collect();

    // Remove stale parts of an earlier build.
    if let Ok(rd) = fs::read_dir(out_dir) {
        for ent in rd.flatten() {
            let name = ent.file_name().to_string_lossy().into_owned();
            if (name.starts_with("footlong.base") && name.ends_with(".hdog"))
                || (name.starts_with("footlong.base") && name.ends_with(".hdog.part"))
            {
                let _ = fs::remove_file(ent.path());
            }
        }
    }

    let limit = (split_gib * GIB_F64) as u64;
    let f0 = free_phys_opt();
    let cores = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4);
    let jobs = match requested_jobs {
        Some(j) if j > 0 => j.min(default_jobs(f0, Some(cores))),
        _ => default_jobs(f0, Some(cores)),
    };
    let low_free_gb = std::env::var("RECOMP_CONTENT_LOW_FREE_GB")
        .ok()
        .and_then(|s| s.parse::<f64>().ok())
        .unwrap_or(LOW_FREE_GB);
    let low_free_bytes = (low_free_gb.max(0.0) * GIB_F64) as u64;
    let budget = work_budget(f0);
    let hold: u64 = (budget.unwrap_or(1u64 << 40) / 32).clamp(64 << 20, 512 << 20);

    emit_log(
        progress,
        match f0 {
            Some(free) => format!(
                "  {jobs} transcoding threads ({cores} cores, {:.1} GB of memory free)",
                free as f64 / GIB_F64
            ),
            None => format!("  {jobs} transcoding threads ({cores} cores)"),
        },
    );

    let info0_bytes = read_entry(container, info_entry.off, info_entry.size)?;

    let mut written_files: Vec<(PathBuf, Vec<HdogEntry>)> = Vec::new();
    let open_part = |part_idx: usize| -> Result<(PathBuf, HdogWriter)> {
        let fname = if part_idx == 0 {
            "footlong.base.hdog".to_string()
        } else {
            format!("footlong.base.{part_idx}.hdog")
        };
        let path = out_dir.join(&fname);
        let mut w = HdogWriter::create(&path)?;
        if part_idx == 0 {
            w.add_entry(&info_entry.name, *b"INFO", &info0_bytes)?;
        } else {
            let meta = serde_json::json!({
                "ModuleNamespace": "footlong.base",
                "FileIndex": part_idx,
                "AssetToBundleMap": {},
                "BundleDependencyMap": {},
                "RefIdRemaps": {}
            });
            let gz = gzip_deterministic(&serde_json::to_vec(&meta)?)?;
            w.add_entry(&info_entry.name, *b"INFO", &gz)?;
        }
        Ok((path, w))
    };

    let (mut cur_path, mut cur_writer) = open_part(0)?;
    let pool = ThreadPoolBuilder::new()
        .num_threads(jobs)
        .thread_name(|i| format!("retubed-transcode-{i}"))
        .build()
        .context("create transcode thread pool")?;

    let (tx, rx) = mpsc::channel::<TranscodeMsg>();
    let mut in_flight: BTreeMap<usize, u64> = BTreeMap::new();
    let mut ready: BTreeMap<usize, (HdogEntry, Vec<u8>, TranscodeStats)> = BTreeMap::new();
    let mut ready_input_bytes: u64 = 0;
    let mut next_dispatch = 0usize;
    let mut next_write = 0usize;
    let mut told_low_free = false;
    let mut total_stats = TranscodeStats::default();
    let mut entries_done = 0usize;
    let total_work = work.len();

    let container_path = container.to_path_buf();

    while next_write < total_work {
        if cancel.map_or(false, CancelToken::is_cancelled) {
            bail!("content conversion cancelled");
        }

        // Dispatch as many entries as fit within concurrency, hold, and memory bounds.
        while next_dispatch < total_work {
            if in_flight.len() >= 4 * jobs {
                break;
            }
            if !in_flight.is_empty() && ready_input_bytes > hold {
                break;
            }
            let e = &work[next_dispatch];
            let mine = if budget.is_some() { entry_cost(e) } else { 0 };
            if !in_flight.is_empty() {
                let busy_cost: u64 = in_flight.values().sum();
                if let Some(b) = budget {
                    if busy_cost.saturating_add(mine) > b {
                        break;
                    }
                }
                if low_free_bytes > 0 {
                    if let Some(free) = free_phys_opt() {
                        if free < low_free_bytes {
                            if !told_low_free {
                                told_low_free = true;
                                emit_log(
                                    progress,
                                    format!(
                                        "  free memory is low ({:.1} GB): fewer entries at a time until it recovers",
                                        free as f64 / GIB_F64
                                    ),
                                );
                            }
                            break;
                        } else {
                            told_low_free = false;
                        }
                    }
                }
            }

            let idx = next_dispatch;
            let job_entry = e.clone();
            let job_tx = tx.clone();
            let job_container = container_path.clone();
            in_flight.insert(idx, mine);
            pool.spawn(move || {
                let res = (|| -> Result<(Vec<u8>, TranscodeStats)> {
                    let raw = read_entry_at(&job_container, job_entry.off, job_entry.size)?;
                    let mut st = TranscodeStats::default();
                    let data = if is_bundle_fourcc(&job_entry.fourcc) {
                        let out = patch_bundle(&raw, &mut st)
                            .with_context(|| format!("transcode bundle {}", job_entry.name))?;
                        st.bundles += 1;
                        out
                    } else {
                        raw
                    };
                    Ok((data, st))
                })();
                let _ = job_tx.send(TranscodeMsg {
                    idx,
                    entry: job_entry,
                    result: res,
                });
            });
            next_dispatch += 1;
        }

        // Collect completed jobs without blocking while we can write the front item.
        loop {
            match rx.try_recv() {
                Ok(msg) => {
                    in_flight.remove(&msg.idx);
                    let (data, st) = msg.result?;
                    ready_input_bytes = ready_input_bytes.saturating_add(msg.entry.size as u64);
                    ready.insert(msg.idx, (msg.entry, data, st));
                }
                Err(mpsc::TryRecvError::Empty) => break,
                Err(mpsc::TryRecvError::Disconnected) => {
                    bail!("transcode worker channel disconnected unexpectedly");
                }
            }
        }

        if !ready.contains_key(&next_write) {
            if in_flight.is_empty() {
                bail!("internal error: no in-flight jobs while waiting for index {next_write}");
            }
            let msg = rx
                .recv_timeout(std::time::Duration::from_millis(50))
                .ok();
            if let Some(msg) = msg {
                in_flight.remove(&msg.idx);
                let (data, st) = msg.result?;
                ready_input_bytes = ready_input_bytes.saturating_add(msg.entry.size as u64);
                ready.insert(msg.idx, (msg.entry, data, st));
            }
            continue;
        }

        // Write consecutive ready entries in original container order.
        while let Some((entry, data, st)) = ready.remove(&next_write) {
            ready_input_bytes = ready_input_bytes.saturating_sub(entry.size as u64);
            total_stats.merge(&st);

            if cur_writer.pos() + data.len() as u64 + 65536 >= limit
                && cur_writer.entry_count() > 1
            {
                let finished = cur_writer.finish()?;
                written_files.push((cur_path, finished));
                let next_idx = written_files.len();
                let (np, nw) = open_part(next_idx)?;
                cur_path = np;
                cur_writer = nw;
            }
            if cur_writer.pos() + data.len() as u64 >= MAX_HDOG_SIZE {
                bail!("{}: a single entry does not fit a 4 GiB file", entry.name);
            }
            cur_writer.add_entry(&entry.name, entry.fourcc, &data)?;
            next_write += 1;
            entries_done += 1;

            if entries_done % 50 == 0 || entries_done == total_work {
                let frac = entries_done as f32 / total_work.max(1) as f32;
                let detail = format!(
                    "{entries_done}/{total_work} entries, {} file(s), {:.0}s",
                    written_files.len() + 1,
                    t0.elapsed().as_secs_f64()
                );
                if let Some(sink) = progress {
                    sink(ProgressEvent::StageProgress {
                        stage: "bundles".to_string(),
                        fraction: Some(frac),
                        detail,
                    });
                }
            }
        }
    }

    drop(tx);
    let finished = cur_writer.finish()?;
    written_files.push((cur_path, finished));

    emit_log(
        progress,
        format!("  checking the {} file(s) written ...", written_files.len()),
    );

    let first_entries = &written_files[0].1;
    let index = PorttestIndex {
        container: "footlong.base.hdog".to_string(),
        module: "footlong.base".to_string(),
        primary: "footlong.base".to_string(),
        files: written_files
            .iter()
            .map(|(p, _)| {
                p.file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned()
            })
            .collect(),
        bundles: first_entries
            .iter()
            .filter(|e| is_bundle_fourcc(&e.fourcc))
            .map(|e| IndexEntry {
                name: e.name.clone(),
                offset: e.off,
                size: e.size,
            })
            .collect(),
        banks: first_entries
            .iter()
            .filter(|e| &e.fourcc == b"FMBK")
            .map(|e| IndexEntry {
                name: e.name.clone(),
                offset: e.off,
                size: e.size,
            })
            .collect(),
        scenes: scenes
            .iter()
            .map(|s| {
                let dependencies = deps_map
                    .and_then(|m| m.get(s))
                    .and_then(|v| v.as_array())
                    .map(|arr| {
                        arr.iter()
                            .filter_map(|x| x.as_str().map(str::to_string))
                            .collect()
                    })
                    .unwrap_or_default();
                SceneEntry {
                    bundle: s.clone(),
                    dependencies,
                }
            })
            .collect(),
    };
    let idx_path = out_dir.join("porttest_index.json");
    let idx_tmp = out_dir.join("porttest_index.json.tmp");
    fs::write(&idx_tmp, serde_json::to_vec_pretty(&index)?)?;
    fs::rename(&idx_tmp, &idx_path)?;

    let mut bundles_verified = 0usize;
    let mut entries_written = 0usize;
    for (p, es) in &written_files {
        if cancel.map_or(false, CancelToken::is_cancelled) {
            bail!("content conversion cancelled");
        }
        bundles_verified += verify_hdog_file(p, es)?;
        entries_written += es.len();
    }

    emit_log(
        progress,
        format!(
            "repair #577: {} vertex programs searched, {} clamped ({} light tile reads); not searched: {} programs in {} shaders",
            total_stats.tile_clamp_searched,
            total_stats.tile_clamp_programs,
            total_stats.tile_clamp_reads,
            total_stats.tile_clamp_not_searched,
            total_stats.tile_clamp_not_searched_shaders
        ),
    );
    emit_log(
        progress,
        format!(
            "done: {} file(s); {entries_written} entries, {:.0}s, {bundles_verified} bundles verified (bc7={}, hdr_2d={}, hdr_cube={})",
            written_files.len(),
            t0.elapsed().as_secs_f64(),
            total_stats.bc7,
            total_stats.hdr_texture2d,
            total_stats.hdr_cubemap
        ),
    );

    Ok(BundlesResult {
        files: written_files.into_iter().map(|(p, _)| p).collect(),
        entries_written,
        bundles_verified,
        stats: total_stats,
    })
}

/// Convert a single add-on module container (`.hdog`) using the same native transcoder.
pub fn convert_addon(
    src: &Path,
    out_dir: &Path,
    progress: Option<&ProgressSink>,
    cancel: Option<&CancelToken>,
) -> Result<(PathBuf, String, u64, TranscodeStats)> {
    let entries = read_manifest(src)?;
    let catalog = read_catalog(src)?;
    let module = catalog
        .get("ModuleNamespace")
        .and_then(|v| v.as_str())
        .context("add-on catalog missing ModuleNamespace")?
        .to_string();
    let out_path = out_dir.join(format!("{module}.hdog"));
    let mut writer = HdogWriter::create(&out_path)?;
    let mut stats = TranscodeStats::default();
    let mut written = Vec::with_capacity(entries.len());

    for e in &entries {
        if cancel.map_or(false, CancelToken::is_cancelled) {
            bail!("add-on conversion cancelled");
        }
        let raw = read_entry_at(src, e.off, e.size)?;
        let data = if is_bundle_fourcc(&e.fourcc) {
            let out = patch_bundle(&raw, &mut stats)
                .with_context(|| format!("transcode add-on bundle {}", e.name))?;
            stats.bundles += 1;
            out
        } else {
            raw
        };
        let off = writer.pos() as u32;
        writer.add_entry(&e.name, e.fourcc, &data)?;
        written.push(HdogEntry {
            name: e.name.clone(),
            off,
            size: data.len() as u32,
            fourcc: e.fourcc,
        });
    }
    writer.finish()?;
    verify_hdog_file(&out_path, &written)?;
    let size = fs::metadata(&out_path)?.len();
    emit_log(
        progress,
        format!(
            "  {module}: {} entries, {:.1} MB (bc7={}, hdr_2d={}, hdr_cube={})",
            written.len(),
            size as f64 / 1e6,
            stats.bc7,
            stats.hdr_texture2d,
            stats.hdr_cubemap
        ),
    );
    Ok((out_path, module, size, stats))
}
