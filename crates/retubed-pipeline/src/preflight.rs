use anyhow::{bail, Context, Result};
use retubed_core::procmon;
use serde::{Deserialize, Serialize};
use std::fs::{self, File, OpenOptions};
use std::path::{Path, PathBuf};

pub const LOW_MEMORY_GB: u64 = 16;
pub const CONTENT_BESIDE_GB: u64 = 24;
pub const DISK_THRESHOLD_GB: f64 = 14.0;
pub const MAX_SHORT_PATH_CHARS: usize = 51;
pub const LOCK_FILE_NAME: &str = "setup.lock";
pub const BASE_CONTAINER_NAME: &str = "footlong.base.hdog";
pub const PREORDER_CONTAINER_NAME: &str = "footlong.preorder_meta.hdog";
pub const GAME_PACKAGE_DIR: &str = "com.rustltd.h3vr2";
pub const EMPTY_PLAYER_MARKER: &str = "recomp_empty_player.json";
pub const LOW_MEMORY_WARNING: &str =
    "Warning: system memory is less than 16 GB. Build times may be extended.";

/// Result of pre-build system and file discovery checks.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PreflightReport {
    pub ram_total_gb: f64,
    pub ram_free_gb: f64,
    pub low_memory: bool,
    pub content_beside_ok: bool,
    pub disk_free_gb: Option<f64>,
    pub disk_ok: bool,
    pub path_len: usize,
    pub long_paths_enabled: bool,
    pub path_ok: bool,
    pub port_root: Option<PathBuf>,
    pub tools_json: Option<PathBuf>,
    pub empty_player: Option<PathBuf>,
    pub base_hdog: Option<PathBuf>,
    pub preorder_hdog: Option<PathBuf>,
    pub warnings: Vec<String>,
}

/// Run system resource, path-length, and local asset auto-discovery checks.
pub fn run_preflight(
    check_dir: &Path,
    apk: Option<&Path>,
    start_dir: Option<&Path>,
) -> PreflightReport {
    let (total_bytes, free_bytes) = procmon::machine_memory();
    let ram_total_gb = procmon::gb(total_bytes);
    let ram_free_gb = procmon::gb(free_bytes);
    let low_memory = procmon::low_memory();
    let content_beside_ok = !low_memory && total_bytes >= CONTENT_BESIDE_GB * (1 << 30);

    let disk_free_gb = disk_free_bytes(check_dir).map(procmon::gb);
    let disk_ok = disk_free_gb
        .map(|g| g >= DISK_THRESHOLD_GB)
        .unwrap_or(true);

    let path_str = check_dir.to_string_lossy();
    let path_len = path_str.chars().count();
    let long_paths = long_paths_enabled();
    let path_ok = path_len <= MAX_SHORT_PATH_CHARS || long_paths;

    let origin = start_dir.unwrap_or(check_dir);
    let port_root = discover_port_root(origin).or_else(|| {
        std::env::current_exe()
            .ok()
            .and_then(|e| e.parent().map(discover_port_root))
            .flatten()
    });
    let tools_json = port_root.as_deref().and_then(discover_tools_json);
    let empty_player = port_root.as_deref().and_then(discover_empty_player);
    let base_hdog = apk.and_then(discover_base_hdog);
    let preorder_hdog = discover_preorder_hdog(base_hdog.as_deref(), apk);

    let mut warnings = Vec::new();
    if low_memory {
        warnings.push(LOW_MEMORY_WARNING.to_string());
    }
    if let Some(free) = disk_free_gb {
        if !disk_ok {
            warnings.push(format!(
                "Only {free:.1} GB free on {}. About {DISK_THRESHOLD_GB:.0} GB are needed.",
                check_dir.display()
            ));
        }
    }
    if !path_ok {
        warnings.push(format!(
            "Folder path is {path_len} characters long. The build needs {MAX_SHORT_PATH_CHARS} or fewer unless Windows long paths are enabled."
        ));
    }
    if preorder_hdog.is_some() {
        warnings.push("Pre-order DLC detected and will be included.".to_string());
    }

    PreflightReport {
        ram_total_gb,
        ram_free_gb,
        low_memory,
        content_beside_ok,
        disk_free_gb,
        disk_ok,
        path_len,
        long_paths_enabled: long_paths,
        path_ok,
        port_root,
        tools_json,
        empty_player,
        base_hdog,
        preorder_hdog,
        warnings,
    }
}

/// Search parent directories from `start` for `runtime/supported.json` (or legacy `recomp/supported.json`).
pub fn discover_port_root(start: &Path) -> Option<PathBuf> {
    let mut cur = if start.is_file() {
        start.parent()?.to_path_buf()
    } else {
        start.to_path_buf()
    };
    for _ in 0..8 {
        if cur.join("runtime").join("supported.json").is_file()
            || cur.join("recomp").join("supported.json").is_file()
        {
            return Some(cur);
        }
        if !cur.pop() {
            break;
        }
    }
    None
}

/// Look for `tools.json` in common locations relative to `port_root`.
pub fn discover_tools_json(port_root: &Path) -> Option<PathBuf> {
    let candidates = [
        port_root.join("tools.json"),
        retubed_core::util::runtime_dir(port_root).join("tools.json"),
        port_root.join("recompdata").join("tools.json"),
        port_root
            .parent()
            .map(|p| p.join("tools.json"))
            .unwrap_or_default(),
        port_root
            .parent()
            .map(|p| p.join("recompdata").join("tools.json"))
            .unwrap_or_default(),
    ];
    candidates
        .into_iter()
        .find(|p| !p.as_os_str().is_empty() && p.is_file())
}

/// Look for an empty player folder (containing `recomp_empty_player.json`).
pub fn discover_empty_player(port_root: &Path) -> Option<PathBuf> {
    let mut candidates = vec![
        port_root.join("empty_player"),
        port_root.join("player"),
        port_root.join("recompdata").join("empty_player"),
        port_root.join("app").join("empty_player"),
    ];
    if let Some(parent) = port_root.parent() {
        candidates.push(parent.join("empty_player"));
        candidates.push(parent.join("app").join("empty_player"));
        candidates.push(parent.join("recompdata").join("empty_player"));
    }
    for cand in candidates {
        if cand.join(EMPTY_PLAYER_MARKER).is_file() {
            return Some(cand);
        }
    }
    None
}

/// Auto-discover `footlong.base.hdog` beside `apk` or in `<parent>/com.rustltd.h3vr2/`.
pub fn discover_base_hdog(apk: &Path) -> Option<PathBuf> {
    let dir = if apk.is_dir() { apk } else { apk.parent()? };
    let direct = dir.join(BASE_CONTAINER_NAME);
    if direct.is_file() {
        return Some(direct);
    }
    let nested = dir.join(GAME_PACKAGE_DIR).join(BASE_CONTAINER_NAME);
    if nested.is_file() {
        return Some(nested);
    }
    if let Some(parent) = dir.parent() {
        let sib = parent.join(GAME_PACKAGE_DIR).join(BASE_CONTAINER_NAME);
        if sib.is_file() {
            return Some(sib);
        }
    }
    None
}

/// Auto-discover `footlong.preorder_meta.hdog` beside `base_hdog` or `apk`.
pub fn discover_preorder_hdog(base_hdog: Option<&Path>, apk: Option<&Path>) -> Option<PathBuf> {
    let mut dirs = Vec::new();
    if let Some(b) = base_hdog {
        if let Some(d) = b.parent() {
            dirs.push(d.to_path_buf());
        }
    }
    if let Some(a) = apk {
        let d = if a.is_dir() {
            Some(a.to_path_buf())
        } else {
            a.parent().map(Path::to_path_buf)
        };
        if let Some(dir) = d {
            dirs.push(dir.join(GAME_PACKAGE_DIR));
            dirs.push(dir);
        }
    }
    for dir in dirs {
        let p = dir.join(PREORDER_CONTAINER_NAME);
        if p.is_file() {
            return Some(p);
        }
    }
    None
}

/// Check whether Windows long paths are enabled (always `true` on non-Windows).
pub fn long_paths_enabled() -> bool {
    if let Ok(v) = std::env::var("RETUBED_LONG_PATHS") {
        if v == "0" {
            return false;
        }
        if v == "1" {
            return true;
        }
    }
    #[cfg(windows)]
    {
        let out = std::process::Command::new("reg")
            .args([
                "query",
                r"HKLM\SYSTEM\CurrentControlSet\Control\FileSystem",
                "/v",
                "LongPathsEnabled",
            ])
            .output();
        if let Ok(o) = out {
            if o.status.success() {
                let s = String::from_utf8_lossy(&o.stdout);
                return s.contains("0x1");
            }
        }
        false
    }
    #[cfg(not(windows))]
    {
        true
    }
}

/// Query free bytes available to the caller on the filesystem containing `path`.
pub fn disk_free_bytes(path: &Path) -> Option<u64> {
    let probe = nearest_existing_dir(path)?;
    #[cfg(windows)]
    {
        use std::ffi::OsStr;
        use std::os::windows::ffi::OsStrExt;
        extern "system" {
            fn GetDiskFreeSpaceExW(
                lp_directory_name: *const u16,
                lp_free_bytes_available_to_caller: *mut u64,
                lp_total_number_of_bytes: *mut u64,
                lp_total_number_of_free_bytes: *mut u64,
            ) -> i32;
        }
        let wide: Vec<u16> = OsStr::new(probe.as_os_str())
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        let mut free_avail = 0u64;
        let mut total = 0u64;
        let mut total_free = 0u64;
        let ok = unsafe {
            GetDiskFreeSpaceExW(
                wide.as_ptr(),
                &mut free_avail,
                &mut total,
                &mut total_free,
            )
        };
        if ok != 0 {
            Some(free_avail)
        } else {
            None
        }
    }
    #[cfg(not(windows))]
    {
        let _ = probe;
        None
    }
}

fn nearest_existing_dir(path: &Path) -> Option<PathBuf> {
    let mut cur = path.to_path_buf();
    loop {
        if cur.is_dir() {
            return Some(cur);
        }
        if cur.is_file() {
            return cur.parent().map(Path::to_path_buf);
        }
        if !cur.pop() {
            return None;
        }
    }
}

/// Advisory `setup.lock` guard ensuring only one conversion runs per data/work folder.
///
/// On Windows this locks byte 0 via `LockFile` / `UnlockFile`, which matches both
/// `recomp/release/rl_build.py` (`msvcrt.locking`) and `Retubed.cs` (`FileStream.Lock`).
/// On non-Windows platforms this uses exclusive file creation (`create_new(true)`) and
/// removes the lock file on drop.
pub struct LockGuard {
    file: Option<File>,
    pub path: PathBuf,
    remove_on_drop: bool,
}

impl LockGuard {
    pub fn acquire(dir: &Path) -> Result<Self> {
        fs::create_dir_all(dir).with_context(|| format!("create {}", dir.display()))?;
        let path = dir.join(LOCK_FILE_NAME);
        #[cfg(windows)]
        {
            use std::os::windows::io::AsRawHandle;
            extern "system" {
                fn LockFile(
                    h_file: *mut core::ffi::c_void,
                    dw_file_offset_low: u32,
                    dw_file_offset_high: u32,
                    n_number_of_bytes_to_lock_low: u32,
                    n_number_of_bytes_to_lock_high: u32,
                ) -> i32;
            }
            let file = OpenOptions::new()
                .read(true)
                .write(true)
                .create(true)
                .truncate(false)
                .open(&path)
                .with_context(|| format!("open {}", path.display()))?;
            let ok = unsafe { LockFile(file.as_raw_handle(), 0, 0, 1, 0) };
            if ok == 0 {
                bail!("RETUBED is already setting up the game in another window ({})", path.display());
            }
            Ok(Self {
                file: Some(file),
                path,
                remove_on_drop: false,
            })
        }
        #[cfg(not(windows))]
        {
            use std::io::Write;
            let mut file = OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&path)
                .map_err(|_| {
                    anyhow::anyhow!(
                        "RETUBED is already setting up the game in another window ({})",
                        path.display()
                    )
                })?;
            let _ = writeln!(file, "{}", std::process::id());
            Ok(Self {
                file: Some(file),
                path,
                remove_on_drop: true,
            })
        }
    }
}

impl Drop for LockGuard {
    fn drop(&mut self) {
        if let Some(file) = self.file.take() {
            #[cfg(windows)]
            {
                use std::os::windows::io::AsRawHandle;
                extern "system" {
                    fn UnlockFile(
                        h_file: *mut core::ffi::c_void,
                        dw_file_offset_low: u32,
                        dw_file_offset_high: u32,
                        n_number_of_bytes_to_unlock_low: u32,
                        n_number_of_bytes_to_unlock_high: u32,
                    ) -> i32;
                }
                unsafe {
                    let _ = UnlockFile(file.as_raw_handle(), 0, 0, 1, 0);
                }
                drop(file);
            }
            #[cfg(not(windows))]
            {
                drop(file);
                if self.remove_on_drop {
                    let _ = fs::remove_file(&self.path);
                }
            }
            let _ = self.remove_on_drop;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn discover_base_and_preorder_hdog() {
        let td = tempdir().unwrap();
        let pkg = td.path().join(GAME_PACKAGE_DIR);
        fs::create_dir_all(&pkg).unwrap();
        let apk = td.path().join("game.apk");
        let base = pkg.join(BASE_CONTAINER_NAME);
        let dlc = pkg.join(PREORDER_CONTAINER_NAME);
        fs::write(&apk, b"apk").unwrap();
        fs::write(&base, b"base").unwrap();
        fs::write(&dlc, b"dlc").unwrap();

        let found_base = discover_base_hdog(&apk);
        assert_eq!(found_base.as_deref(), Some(base.as_path()));
        let found_dlc = discover_preorder_hdog(found_base.as_deref(), Some(&apk));
        assert_eq!(found_dlc.as_deref(), Some(dlc.as_path()));
    }

    #[test]
    fn lock_guard_excludes_second_holder_and_releases() {
        let td = tempdir().unwrap();
        let g1 = LockGuard::acquire(td.path()).expect("first lock should succeed");
        assert!(LockGuard::acquire(td.path()).is_err(), "second lock should fail");
        drop(g1);
        let _g2 = LockGuard::acquire(td.path()).expect("lock should succeed after drop");
    }
}
