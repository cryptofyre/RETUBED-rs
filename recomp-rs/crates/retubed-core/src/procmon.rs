use anyhow::{Context, Result};
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io;
use std::path::Path;
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

pub const LOW_MEMORY_GB: u64 = 16;
pub const LOW_MEMORY_TOTAL_GB: u64 = 15;
pub const MIN_FREE_GB: f64 = 1.5;
pub const MIN_COMMIT_GB: f64 = 1.0;
pub const TEST_INSTALLED_ENV: &str = "RECOMP_TEST_INSTALLED_GB";

const GIB: f64 = 1073741824.0; // 2^30

#[derive(Debug, Clone, Copy)]
pub enum WatchRule {
    MinFreeGb(f64),
    MinCommitGb(f64),
}

#[derive(Debug, Clone)]
pub struct RunResult {
    pub rc: i32,
    pub wall_s: f64,
    pub peak_private: u64,
    pub peak_ws: u64,
    pub killed: bool,
    pub min_free: Option<u64>,
    pub min_commit: Option<u64>,
}

pub fn gb(n: u64) -> f64 {
    ((n as f64 / GIB) * 100.0).round() / 100.0
}

pub fn stopped_why(rule: &WatchRule) -> String {
    match rule {
        WatchRule::MinCommitGb(g) => format!("free memory fell below {g} GB, page file included"),
        WatchRule::MinFreeGb(g) => format!("free memory fell below {g} GB"),
    }
}

pub fn watch_rule(min_free_gb: Option<f64>) -> WatchRule {
    if let Some(g) = min_free_gb {
        return WatchRule::MinFreeGb(g);
    }
    if low_memory() {
        WatchRule::MinCommitGb(MIN_COMMIT_GB)
    } else {
        WatchRule::MinFreeGb(MIN_FREE_GB)
    }
}

pub fn installed_memory() -> u64 {
    if let Ok(v) = std::env::var(TEST_INSTALLED_ENV) {
        if let Ok(f) = v.parse::<f64>() {
            return (f * GIB) as u64;
        }
    }
    installed_kb().saturating_mul(1024)
}

pub fn low_memory() -> bool {
    let fitted = installed_memory();
    if fitted > 0 {
        return fitted < LOW_MEMORY_GB * (1 << 30);
    }
    let total = machine_memory().0;
    total > 0 && total < LOW_MEMORY_TOTAL_GB * (1 << 30)
}

#[cfg(windows)]
pub fn machine_memory() -> (u64, u64) {
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    unsafe {
        let mut m: MEMORYSTATUSEX = std::mem::zeroed();
        m.dwLength = std::mem::size_of::<MEMORYSTATUSEX>() as u32;
        if GlobalMemoryStatusEx(&mut m) != 0 {
            (m.ullTotalPhys, m.ullAvailPhys)
        } else {
            (0, 0)
        }
    }
}

#[cfg(not(windows))]
pub fn machine_memory() -> (u64, u64) {
    (0, 0)
}

#[cfg(windows)]
fn installed_kb() -> u64 {
    use windows_sys::Win32::System::SystemInformation::GetPhysicallyInstalledSystemMemory;
    unsafe {
        let mut kb: u64 = 0;
        if GetPhysicallyInstalledSystemMemory(&mut kb) != 0 {
            kb
        } else {
            0
        }
    }
}

#[cfg(not(windows))]
fn installed_kb() -> u64 {
    0
}

#[cfg(windows)]
pub fn mem_counters(handle: windows_sys::Win32::Foundation::HANDLE) -> (u64, u64) {
    use windows_sys::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS_EX};
    unsafe {
        let mut pmc: PROCESS_MEMORY_COUNTERS_EX = std::mem::zeroed();
        pmc.cb = std::mem::size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32;
        let ok = GetProcessMemoryInfo(
            handle,
            &mut pmc as *mut PROCESS_MEMORY_COUNTERS_EX as *mut _,
            pmc.cb,
        );
        if ok != 0 {
            (pmc.PeakPagefileUsage as u64, pmc.PeakWorkingSetSize as u64)
        } else {
            (0, 0)
        }
    }
}

#[cfg(windows)]
pub fn page_file_growth(total_phys: u64) -> u64 {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::System::Registry::{RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_LOCAL_MACHINE, KEY_READ, REG_MULTI_SZ, REG_SZ};
    use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;

    fn wide(s: &str) -> Vec<u16> {
        OsStr::new(s).encode_wide().chain(std::iter::once(0)).collect()
    }

    let subkey = wide(r"SYSTEM\CurrentControlSet\Control\Session Manager\Memory Management");
    let value = wide("PagingFiles");
    let mut entries: Vec<String> = Vec::new();
    unsafe {
        let mut hkey: HKEY = std::ptr::null_mut();
        if RegOpenKeyExW(HKEY_LOCAL_MACHINE, subkey.as_ptr(), 0, KEY_READ, &mut hkey) != 0 {
            return 0;
        }
        let mut typ: u32 = 0;
        let mut len: u32 = 0;
        let rc = RegQueryValueExW(hkey, value.as_ptr(), std::ptr::null_mut(), &mut typ, std::ptr::null_mut(), &mut len);
        if rc == 0 && len > 0 {
            let mut buf = vec![0u16; (len as usize + 1) / 2];
            let rc2 = RegQueryValueExW(hkey, value.as_ptr(), std::ptr::null_mut(), &mut typ, buf.as_mut_ptr() as *mut u8, &mut len);
            if rc2 == 0 {
                if typ == REG_MULTI_SZ {
                    let s = String::from_utf16_lossy(&buf);
                    for part in s.split('\0') {
                        if !part.is_empty() {
                            entries.push(part.to_string());
                        }
                    }
                } else if typ == REG_SZ {
                    let s = String::from_utf16_lossy(&buf);
                    let trimmed = s.trim_end_matches('\0');
                    if !trimmed.is_empty() {
                        entries.push(trimmed.to_string());
                    }
                }
            }
        }
        RegCloseKey(hkey);
    }

    let total_phys = if total_phys > 0 { total_phys } else { machine_memory().0 };
    let sys_drive = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".to_string());
    let mut room: u64 = 0;
    for e in entries {
        let parts: Vec<&str> = e.split_whitespace().collect();
        if parts.is_empty() {
            continue;
        }
        let mut path = parts[0].to_string();
        if path.starts_with("?:") {
            path = format!("{sys_drive}{}", &path[2..]);
        }
        let now = match fs::metadata(&path) {
            Ok(m) => m.len(),
            Err(_) => continue,
        };
        let drive = path.get(..2).map(|d| format!("{d}\\")).unwrap_or_else(|| format!("{sys_drive}\\"));
        let wdrive = wide(&drive);
        let mut free_avail: u64 = 0;
        let mut total_bytes: u64 = 0;
        let mut total_free: u64 = 0;
        let ok = unsafe { GetDiskFreeSpaceExW(wdrive.as_ptr(), &mut free_avail, &mut total_bytes, &mut total_free) };
        if ok == 0 {
            continue;
        }
        let nums: Vec<u64> = parts.iter().skip(1).take(2).filter_map(|p| p.parse::<u64>().ok()).collect();
        let most = if nums.len() < 2 || (nums[0] == 0 && nums[1] == 0) {
            std::cmp::min(std::cmp::max(3u64.saturating_mul(total_phys), 4 * (1 << 30)), total_bytes / 8)
        } else {
            nums[1].saturating_mul(1 << 20)
        };
        let by_max = most.saturating_sub(now);
        let by_disk = free_avail.saturating_sub(1 << 30);
        room = room.saturating_add(std::cmp::min(by_max, by_disk));
    }
    room
}

#[cfg(not(windows))]
pub fn page_file_growth(_total_phys: u64) -> u64 {
    0
}

#[cfg(windows)]
pub fn commit_room(growth: Option<u64>) -> Option<u64> {
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    unsafe {
        let mut m: MEMORYSTATUSEX = std::mem::zeroed();
        m.dwLength = std::mem::size_of::<MEMORYSTATUSEX>() as u32;
        if GlobalMemoryStatusEx(&mut m) == 0 {
            return None;
        }
        let g = growth.unwrap_or_else(|| page_file_growth(m.ullTotalPhys));
        Some(m.ullAvailPageFile.saturating_add(g))
    }
}

#[cfg(not(windows))]
pub fn commit_room(_growth: Option<u64>) -> Option<u64> {
    None
}

pub fn kill_tree(pid: u32) {
    #[cfg(windows)]
    {
        let _ = Command::new("taskkill")
            .args(["/T", "/F", "/PID", &pid.to_string()])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
    #[cfg(not(windows))]
    {
        let _ = Command::new("kill")
            .args(["-9", &pid.to_string()])
            .status();
    }
}

/// Run a child process while sampling peak memory and enforcing a memory watchdog.
pub fn run_monitored(
    cmd: &[String],
    cwd: Option<&Path>,
    log_path: Option<&Path>,
    env: Option<&BTreeMap<String, String>>,
    rule: &WatchRule,
    background: bool,
) -> Result<RunResult> {
    run_monitored_cancellable(cmd, cwd, log_path, env, rule, background, None)
}

/// Run a child process while sampling peak memory, enforcing a memory watchdog,
/// and honoring a cooperative `CancelToken` (kills the child process tree on cancel).
pub fn run_monitored_cancellable(
    cmd: &[String],
    cwd: Option<&Path>,
    log_path: Option<&Path>,
    env: Option<&BTreeMap<String, String>>,
    rule: &WatchRule,
    background: bool,
    cancel: Option<&crate::progress::CancelToken>,
) -> Result<RunResult> {
    if cmd.is_empty() {
        anyhow::bail!("empty command");
    }
    let mut command = Command::new(&cmd[0]);
    command.args(&cmd[1..]);
    if let Some(d) = cwd {
        command.current_dir(d);
    }
    if let Some(e) = env {
        command.env_clear();
        command.envs(e);
    }
    if let Some(lp) = log_path {
        if let Some(p) = lp.parent() {
            fs::create_dir_all(p)?;
        }
        let out = File::create(lp).with_context(|| format!("create log {}", lp.display()))?;
        let err = out.try_clone()?;
        command.stdout(Stdio::from(out));
        command.stderr(Stdio::from(err));
    } else {
        command.stdout(Stdio::null());
        command.stderr(Stdio::null());
    }
    #[cfg(windows)]
    if background {
        use std::os::windows::process::CommandExt;
        use windows_sys::Win32::System::Threading::BELOW_NORMAL_PRIORITY_CLASS;
        command.creation_flags(BELOW_NORMAL_PRIORITY_CLASS);
    }
    let _ = background;

    let t0 = Instant::now();
    let mut child = command.spawn().with_context(|| format!("spawn {}", cmd[0]))?;
    let pid = child.id();

    let mut peak_private: u64 = 0;
    let mut peak_ws: u64 = 0;
    let mut killed = false;
    let mut min_free: Option<u64> = None;
    let mut min_commit: Option<u64> = None;
    let mut growth: u64 = 0;
    let mut grown_at: Option<Instant> = None;
    let poll = Duration::from_millis(250);
    let growth_every = Duration::from_secs(20);

    let sample = |child: &std::process::Child, pp: &mut u64, pw: &mut u64| {
        #[cfg(windows)]
        {
            use std::os::windows::io::AsRawHandle;
            let h = child.as_raw_handle();
            let (p, w) = mem_counters(h);
            if p > *pp {
                *pp = p;
            }
            if w > *pw {
                *pw = w;
            }
        }
        #[cfg(not(windows))]
        let _ = (child, pp, pw);
    };

    loop {
        match child.try_wait()? {
            Some(_) => break,
            None => {
                sample(&child, &mut peak_private, &mut peak_ws);
                let (_, free) = machine_memory();
                if free > 0 {
                    min_free = Some(min_free.map_or(free, |m| m.min(free)));
                }
                let is_low = match *rule {
                    WatchRule::MinCommitGb(g) => {
                        if grown_at.map_or(true, |t| t.elapsed() >= growth_every) {
                            growth = page_file_growth(0);
                            grown_at = Some(Instant::now());
                        }
                        let room = commit_room(Some(growth));
                        if let Some(r) = room {
                            min_commit = Some(min_commit.map_or(r, |m| m.min(r)));
                            r < (g * GIB) as u64
                        } else {
                            false
                        }
                    }
                    WatchRule::MinFreeGb(g) => free > 0 && g > 0.0 && free < (g * GIB) as u64,
                };
                if cancel.map_or(false, |c| c.is_cancelled()) {
                    killed = true;
                    kill_tree(pid);
                    let _ = child.kill();
                    break;
                }
                if is_low {
                    killed = true;
                    kill_tree(pid);
                    let _ = child.kill();
                    break;
                }
                thread::sleep(poll);
            }
        }
    }

    let status = child.wait().unwrap_or_else(|_| {
        // Fallback shouldn't happen on normal wait
        panic!("wait failed for child {pid}");
    });
    sample(&child, &mut peak_private, &mut peak_ws);

    let rc = status.code().unwrap_or(-1);
    let wall_s = (t0.elapsed().as_secs_f64() * 100.0).round() / 100.0;
    let _ = io::ErrorKind::Other;

    Ok(RunResult {
        rc,
        wall_s,
        peak_private,
        peak_ws,
        killed,
        min_free,
        min_commit,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn machine_memory_works() {
        let (total, free) = machine_memory();
        if cfg!(windows) {
            assert!(total > 0);
            assert!(free > 0);
            assert!(total >= free);
        }
    }
}
