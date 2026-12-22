use chrono::{Local, TimeZone};
use eframe::egui;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{mpsc, Arc, Mutex};
use std::thread;
use std::time::Instant;

pub const LIABILITY_SENTENCE: &str = "Yes, I'm sure, and I accept liability.";
pub const PREORDER_FILE_NAME: &str = "footlong.preorder_meta.hdog";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LaunchMode {
    Normal,
    Setup,
    Update(Option<PathBuf>),
    Addon(PathBuf),
    DropFile(PathBuf),
}

#[derive(Debug, Clone)]
pub struct LaunchEnv {
    pub here: PathBuf,
    pub app: PathBuf,
    pub data: PathBuf,
    pub port_root: Option<PathBuf>,
    pub python: Option<PathBuf>,
    pub pythonw: Option<PathBuf>,
    pub gui_py: Option<PathBuf>,
    pub headset_py: Option<PathBuf>,
    pub rl_play_py: Option<PathBuf>,
    pub saves_dest: Option<PathBuf>,
    pub saves_adb: Option<PathBuf>,
    pub mode: LaunchMode,
}

impl LaunchEnv {
    pub fn discover() -> Self {
        let exe = std::env::current_exe().unwrap_or_else(|_| PathBuf::from("."));
        let here = exe
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")));
        let cwd = std::env::current_dir().unwrap_or_else(|_| here.clone());

        let app_candidate = here.join("app");
        let app = if app_candidate.is_dir() {
            app_candidate
        } else {
            here.clone()
        };

        // Locate repository / converter root containing recomp/release/gui.py or recomp/supported.json.
        let app_converter = app.join("converter");
        let port_root = find_converter_root(&app_converter)
            .or_else(|| find_converter_root(&here))
            .or_else(|| find_converter_root(&cwd));

        // Parse CLI args.
        let raw_args: Vec<String> = std::env::args().skip(1).collect();
        let mut data_override: Option<PathBuf> = None;
        let mut saves_dest: Option<PathBuf> = None;
        let mut saves_adb: Option<PathBuf> = None;
        let mut rest: Vec<String> = Vec::new();
        let mut i = 0;
        while i < raw_args.len() {
            match raw_args[i].as_str() {
                "--data" if i + 1 < raw_args.len() => {
                    data_override = Some(PathBuf::from(&raw_args[i + 1]));
                    i += 2;
                }
                "--saves-dest" if i + 1 < raw_args.len() => {
                    saves_dest = Some(PathBuf::from(&raw_args[i + 1]));
                    i += 2;
                }
                "--saves-adb" if i + 1 < raw_args.len() => {
                    saves_adb = Some(PathBuf::from(&raw_args[i + 1]));
                    i += 2;
                }
                other => {
                    rest.push(other.to_string());
                    i += 1;
                }
            }
        }

        let data = if let Some(d) = data_override {
            d
        } else if let Some(env_d) = std::env::var_os("RECOMPLAUNCHER_DATA")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
        {
            env_d
        } else if let Some(ref root) = port_root {
            if is_inside_cargo_target(&here) {
                root.join("recompdata")
            } else {
                here.join("recompdata")
            }
        } else {
            here.join("recompdata")
        };

        let mode = if rest.first().map(String::as_str) == Some("--setup") {
            LaunchMode::Setup
        } else if rest.first().map(String::as_str) == Some("--update") {
            LaunchMode::Update(rest.get(1).map(PathBuf::from))
        } else if rest.len() == 1 {
            let p = PathBuf::from(&rest[0]);
            if is_addon_file(&p) {
                LaunchMode::Addon(p)
            } else if is_mod_droppable(&p) {
                LaunchMode::DropFile(p)
            } else {
                LaunchMode::Normal
            }
        } else {
            LaunchMode::Normal
        };

        let bundled_py = app.join("python").join(if cfg!(windows) {
            "python.exe"
        } else {
            "python3"
        });
        let bundled_pyw = app.join("python").join(if cfg!(windows) {
            "pythonw.exe"
        } else {
            "python3"
        });

        let python = if bundled_py.is_file() {
            Some(bundled_py)
        } else {
            find_in_path(&["python", "python3"])
        };
        let pythonw = if bundled_pyw.is_file() {
            Some(bundled_pyw)
        } else {
            find_in_path(&["pythonw"]).or_else(|| python.clone())
        };

        let rt_dir = port_root.as_ref().map(|r| {
            let rt = r.join("runtime");
            if rt.join("supported.json").is_file() || rt.is_dir() {
                rt
            } else {
                r.join("recomp")
            }
        });
        let gui_py = rt_dir
            .as_ref()
            .map(|r| r.join("release").join("gui.py"))
            .filter(|p| p.is_file());
        let headset_py = rt_dir
            .as_ref()
            .map(|r| r.join("headset.py"))
            .filter(|p| p.is_file());
        let rl_play_py = rt_dir
            .as_ref()
            .map(|r| r.join("release").join("rl_play.py"))
            .filter(|p| p.is_file());

        Self {
            here,
            app,
            data,
            port_root,
            python,
            pythonw,
            gui_py,
            headset_py,
            rl_play_py,
            saves_dest,
            saves_adb,
            mode,
        }
    }

    pub fn has_python_backend(&self) -> bool {
        self.python.is_some() && self.gui_py.is_some()
    }
}

fn find_converter_root(start: &Path) -> Option<PathBuf> {
    let mut cur = start.to_path_buf();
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

fn is_inside_cargo_target(path: &Path) -> bool {
    path.components()
        .any(|c| c.as_os_str().eq_ignore_ascii_case("target"))
}

fn find_in_path(names: &[&str]) -> Option<PathBuf> {
    let path_var = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path_var) {
        for name in names {
            let candidate = dir.join(name);
            if candidate.is_file() {
                return Some(candidate);
            }
            #[cfg(windows)]
            {
                let exe = dir.join(format!("{name}.exe"));
                if exe.is_file() {
                    return Some(exe);
                }
            }
        }
    }
    None
}

// --------------------------------------------------------------------------- JSON models

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct ReleaseInfo {
    pub version: String,
    pub game_build: String,
    pub game_version: String,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct FilesInfo {
    pub apk: String,
    pub content: String,
    pub how: String,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct UpdateOffer {
    pub version: String,
    pub notes: Vec<String>,
    pub needs_quest: bool,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct UpdatesInfo {
    pub asked: bool,
    pub on: bool,
    pub last_check: f64,
    pub offer: Option<UpdateOffer>,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct SpaceInfo {
    pub free_gb: Option<f64>,
    pub need_gb: f64,
    pub low: bool,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct PathRoomInfo {
    pub folder: String,
    pub length: usize,
    pub most: usize,
    pub long: bool,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct ModUpdatesSummary {
    pub auto: bool,
    pub looking: bool,
    pub available: usize,
    pub ready: usize,
    pub checking: bool,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct ModsSummary {
    pub on: bool,
    pub folder: String,
    pub version: String,
    pub console: Option<bool>,
    pub root: String,
    pub count: usize,
    pub enabled: usize,
    pub bepinex: usize,
    pub quest: usize,
    pub problems: usize,
    pub updates: ModUpdatesSummary,
    pub quest_available: bool,
    pub pending: bool,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct StatusData {
    pub ok: bool,
    pub release: ReleaseInfo,
    pub built: bool,
    pub stale: bool,
    pub accepted: bool,
    pub files: Option<FilesInfo>,
    pub updates: UpdatesInfo,
    pub runtime: bool,
    pub saves: Option<String>,
    pub venture: bool,
    pub space: SpaceInfo,
    pub path: PathRoomInfo,
    pub addons: Vec<String>,
    pub addons_found: Vec<String>,
    pub addons_on: bool,
    pub build_minutes: String,
    pub low_memory: bool,
    pub busy: bool,
    pub logs: String,
    pub mods: ModsSummary,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct VentureSaveSlot {
    pub slot: i32,
    pub saved: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct VentureLookData {
    pub ok: bool,
    pub installed: bool,
    pub game: bool,
    pub build: Option<String>,
    pub build_ok: bool,
    pub saves: Vec<VentureSaveSlot>,
    pub addons: Vec<String>,
    pub wanted_build: String,
    pub looked: Vec<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct ModOption {
    pub id: String,
    pub name: String,
    pub description: String,
    pub why: String,
    pub on: bool,
    pub available: bool,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct ModUpdateInfo {
    pub version: String,
    pub state: String,
    pub note: String,
    pub notes: String,
    pub undo: String,
    pub can_update: bool,
    pub problem: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct ModItem {
    pub id: String,
    pub group: String,
    pub kind: String,
    #[serde(rename = "type")]
    pub mod_type: String,
    pub name: String,
    pub version: String,
    pub author: String,
    pub description: String,
    pub state: String,
    pub note: String,
    pub installed: String,
    pub enabled: bool,
    pub size: u64,
    pub problems: Vec<String>,
    pub needs: Vec<String>,
    pub shares: Vec<String>,
    pub share_count: usize,
    pub warnings: Vec<String>,
    pub conflicts: Vec<String>,
    pub options: Vec<ModOption>,
    pub can_up: bool,
    pub can_down: bool,
    pub has_settings: bool,
    pub used_by_text: String,
    pub needed_by: Vec<String>,
    pub needed_by_count: usize,
    pub update: Option<ModUpdateInfo>,
}

impl ModItem {
    pub fn has_problem(&self) -> bool {
        !self.problems.is_empty()
    }

    pub fn shares_text(&self) -> String {
        let mut s = self.shares.join(" and ");
        let total = self.share_count.max(self.shares.len());
        if total > self.shares.len() {
            s.push_str(&format!(" and {} more", total - self.shares.len()));
        }
        s
    }

    pub fn needed_text(&self) -> String {
        if self.needed_by.is_empty() {
            return String::new();
        }
        let total = self.needed_by_count.max(self.needed_by.len());
        let names = if total > self.needed_by.len() {
            format!(
                "{} and {} more",
                self.needed_by.join(", "),
                total - self.needed_by.len()
            )
        } else if self.needed_by.len() <= 2 {
            self.needed_by.join(" and ")
        } else {
            let last = &self.needed_by[self.needed_by.len() - 1];
            let head = self.needed_by[..self.needed_by.len() - 1].join(", ");
            format!("{head}, and {last}")
        };
        if total == 1 {
            format!("{names} needs it and does not load without it.")
        } else {
            format!("{names} need it and do not load without it.")
        }
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct PluginSettingEntry {
    #[serde(rename = "ref")]
    pub key_ref: String,
    pub section: String,
    pub key: String,
    pub kind: String,
    pub value: String,
    pub default: Option<String>,
    pub description: String,
    pub low: String,
    pub high: String,
    pub readonly: bool,
    pub choices: Vec<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct ModSettingsData {
    pub id: String,
    pub name: String,
    pub version: String,
    pub file: String,
    pub can_save: bool,
    pub note: String,
    pub more: String,
    pub message: String,
    pub entries: Vec<PluginSettingEntry>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct DroppedKindEntry {
    pub kind: String,
    pub text: String,
}

// --------------------------------------------------------------------------- Task runners

#[derive(Debug, Clone)]
pub enum GuiEvent {
    Line(String),
    Note(String),
    Progress { pct: Option<f32>, text: String },
    Done { code: i32, result: Option<Value>, stderr: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuiTaskTag {
    Status,
    Quest,
    VentureLook,
    Venture,
    Pick,
    Build,
    Update,
    Check,
    SetUpdates,
    Addons,
    AddonsFile,
    Logs,
    WhatDropped,
    ModsList,
    ModsSwitch,
    ModsInstall,
    ModsToggle,
    ModsMove,
    ModsOption,
    ModsConsole,
    ModsUninstall,
    ModsPrepare,
    ModsSettingsLoad,
    ModsSettingsSave,
    ModsUpdate,
    ModsUndo,
    ModsAutoUpdate,
    ModsAutoSet,
}

#[cfg(windows)]
struct JobHandle(windows_sys::Win32::Foundation::HANDLE);

#[cfg(windows)]
unsafe impl Send for JobHandle {}

#[cfg(windows)]
impl JobHandle {
    fn assign(pid: u32) -> Option<Self> {
        use std::mem::size_of;
        use windows_sys::Win32::Foundation::CloseHandle;
        use windows_sys::Win32::System::JobObjects::{
            AssignProcessToJobObject, CreateJobObjectW, JobObjectExtendedLimitInformation,
            SetInformationJobObject, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
            JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
        };
        use windows_sys::Win32::System::Threading::{
            OpenProcess, PROCESS_SET_QUOTA, PROCESS_TERMINATE,
        };
        unsafe {
            let job = CreateJobObjectW(std::ptr::null(), std::ptr::null());
            if job.is_null() {
                return None;
            }
            let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
            info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            let ok = SetInformationJobObject(
                job,
                JobObjectExtendedLimitInformation,
                &info as *const _ as *const _,
                size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
            );
            if ok == 0 {
                CloseHandle(job);
                return None;
            }
            let proc_h = OpenProcess(PROCESS_SET_QUOTA | PROCESS_TERMINATE, 0, pid);
            if proc_h.is_null() {
                CloseHandle(job);
                return None;
            }
            let assigned = AssignProcessToJobObject(job, proc_h);
            CloseHandle(proc_h);
            if assigned == 0 {
                CloseHandle(job);
                return None;
            }
            Some(Self(job))
        }
    }

    fn terminate(self) {
        use windows_sys::Win32::Foundation::CloseHandle;
        use windows_sys::Win32::System::JobObjects::TerminateJobObject;
        unsafe {
            TerminateJobObject(self.0, 15);
            CloseHandle(self.0);
        }
    }
}

#[cfg(windows)]
fn apply_no_window(cmd: &mut Command) {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    cmd.creation_flags(CREATE_NO_WINDOW);
}

#[cfg(not(windows))]
fn apply_no_window(_cmd: &mut Command) {}

pub struct RunningGuiTask {
    pub tag: GuiTaskTag,
    pub rx: mpsc::Receiver<GuiEvent>,
    pub started: Instant,
    pid: Arc<Mutex<Option<u32>>>,
    #[cfg(windows)]
    job: Arc<Mutex<Option<JobHandle>>>,
}

impl RunningGuiTask {
    pub fn spawn(
        env: &LaunchEnv,
        tag: GuiTaskTag,
        args: Vec<String>,
        tree: bool,
        ctx: &egui::Context,
    ) -> Result<Self, String> {
        let python = env
            .python
            .as_ref()
            .ok_or_else(|| "Python runtime was not found.".to_string())?
            .clone();
        let script = env
            .gui_py
            .as_ref()
            .ok_or_else(|| "recomp/release/gui.py was not found.".to_string())?
            .clone();
        let data = env.data.clone();
        let cwd = env.here.clone();

        let (tx, rx) = mpsc::channel();
        let repaint = ctx.clone();
        let pid_slot = Arc::new(Mutex::new(None));
        let pid_worker = Arc::clone(&pid_slot);
        #[cfg(windows)]
        let job_slot = Arc::new(Mutex::new(None));
        #[cfg(windows)]
        let job_worker = Arc::clone(&job_slot);

        let mut cmd = Command::new(&python);
        cmd.arg("-E")
            .arg("-s")
            .arg(&script)
            .args(&args)
            .arg("--data")
            .arg(&data)
            .current_dir(&cwd)
            .env_remove("RECOMPLAUNCHER")
            .env_remove("RECOMPLAUNCHER_DATA")
            .env("PYTHONIOENCODING", "utf-8")
            .env("PYTHONUTF8", "1")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        apply_no_window(&mut cmd);

        let mut child = cmd
            .spawn()
            .map_err(|e| format!("Could not start Python: {e}"))?;
        let pid = child.id();
        *pid_worker.lock().unwrap() = Some(pid);
        #[cfg(windows)]
        if tree {
            *job_worker.lock().unwrap() = JobHandle::assign(pid);
        }

        let stdout = child.stdout.take();
        let stderr = child.stderr.take();

        let err_buf = Arc::new(Mutex::new(String::new()));
        let err_reader_buf = Arc::clone(&err_buf);
        let err_thread = stderr.map(|se| {
            thread::spawn(move || {
                let reader = BufReader::new(se);
                for line in reader.lines().map_while(Result::ok) {
                    let mut guard = err_reader_buf.lock().unwrap();
                    if guard.len() < 16_000 {
                        if !guard.is_empty() {
                            guard.push('\n');
                        }
                        guard.push_str(&line);
                    }
                }
            })
        });

        thread::spawn(move || {
            let mut result_val: Option<Value> = None;
            if let Some(so) = stdout {
                let reader = BufReader::new(so);
                for line in reader.lines().map_while(Result::ok) {
                    if let Ok(v) = serde_json::from_str::<Value>(&line) {
                        if let Some(ev) = v.get("e").and_then(Value::as_str) {
                            match ev {
                                "result" => {
                                    result_val = Some(v);
                                    continue;
                                }
                                "line" => {
                                    let t = v
                                        .get("text")
                                        .and_then(Value::as_str)
                                        .unwrap_or("")
                                        .to_string();
                                    let _ = tx.send(GuiEvent::Line(t));
                                    repaint.request_repaint();
                                    continue;
                                }
                                "note" => {
                                    let t = v
                                        .get("text")
                                        .and_then(Value::as_str)
                                        .unwrap_or("")
                                        .to_string();
                                    let _ = tx.send(GuiEvent::Note(t));
                                    repaint.request_repaint();
                                    continue;
                                }
                                "progress" => {
                                    let pct = v
                                        .get("pct")
                                        .and_then(Value::as_f64)
                                        .map(|p| (p as f32 / 100.0).clamp(0.0, 1.0));
                                    let t = v
                                        .get("text")
                                        .and_then(Value::as_str)
                                        .unwrap_or("")
                                        .to_string();
                                    let _ = tx.send(GuiEvent::Progress { pct, text: t });
                                    repaint.request_repaint();
                                    continue;
                                }
                                _ => {}
                            }
                        }
                    }
                    let clipped = if line.len() > 2000 {
                        format!("{}...", &line[..2000])
                    } else {
                        line
                    };
                    let _ = tx.send(GuiEvent::Line(clipped));
                    repaint.request_repaint();
                }
            }

            let status = child.wait();
            if let Some(et) = err_thread {
                let _ = et.join();
            }
            let code = status.ok().and_then(|s| s.code()).unwrap_or(13);
            let err_text = err_buf.lock().unwrap().trim().to_string();
            *pid_worker.lock().unwrap() = None;
            #[cfg(windows)]
            {
                let _ = job_worker.lock().unwrap().take();
            }
            let _ = tx.send(GuiEvent::Done {
                code,
                result: result_val,
                stderr: err_text,
            });
            repaint.request_repaint();
        });

        Ok(Self {
            tag,
            rx,
            started: Instant::now(),
            pid: pid_slot,
            #[cfg(windows)]
            job: job_slot,
        })
    }

    pub fn stop(&self) {
        #[cfg(windows)]
        if let Some(job) = self.job.lock().unwrap().take() {
            job.terminate();
            return;
        }
        if let Some(pid) = *self.pid.lock().unwrap() {
            #[cfg(windows)]
            {
                let mut cmd = Command::new("taskkill");
                cmd.args(["/PID", &pid.to_string(), "/T", "/F"]);
                apply_no_window(&mut cmd);
                let _ = cmd.spawn();
            }
            #[cfg(not(windows))]
            {
                let _ = Command::new("kill")
                    .args(["-TERM", &pid.to_string()])
                    .spawn();
            }
        }
    }
}

#[derive(Debug, Clone)]
pub struct HeadsetOutput {
    pub code: i32,
    pub stdout: String,
    pub stderr: String,
}

pub fn spawn_headset_cmd(
    env: &LaunchEnv,
    args: Vec<String>,
    ctx: &egui::Context,
) -> Result<mpsc::Receiver<HeadsetOutput>, String> {
    let python = env
        .python
        .as_ref()
        .ok_or_else(|| "Python runtime was not found.".to_string())?
        .clone();
    let script = env
        .headset_py
        .as_ref()
        .ok_or_else(|| "recomp/headset.py was not found.".to_string())?
        .clone();
    let cwd = env.here.clone();
    let work_dir = env.data.join("saves_import");
    let dest = env.saves_dest.clone();
    let adb = env.saves_adb.clone();

    let (tx, rx) = mpsc::channel();
    let repaint = ctx.clone();

    thread::spawn(move || {
        let mut cmd = Command::new(&python);
        cmd.arg("-E")
            .arg("-s")
            .arg(&script)
            .args(&args)
            .arg("--work-dir")
            .arg(&work_dir);
        if let Some(d) = dest {
            cmd.arg("--dest").arg(d);
        }
        if let Some(a) = adb {
            cmd.arg("--adb").arg(a);
        }
        cmd.current_dir(&cwd)
            .env("PYTHONIOENCODING", "utf-8")
            .env("PYTHONUTF8", "1")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        apply_no_window(&mut cmd);

        let out = match cmd.output() {
            Ok(o) => HeadsetOutput {
                code: o.status.code().unwrap_or(13),
                stdout: String::from_utf8_lossy(&o.stdout).into_owned(),
                stderr: String::from_utf8_lossy(&o.stderr).into_owned(),
            },
            Err(e) => HeadsetOutput {
                code: 13,
                stdout: String::new(),
                stderr: format!("The save tool could not start. {e}"),
            },
        };
        let _ = tx.send(out);
        repaint.request_repaint();
    });

    Ok(rx)
}

#[derive(Debug, Clone)]
pub enum PlayEvent {
    Retry { attempt: u32, max: u32 },
    Finished {
        code: i32,
        stderr: String,
        elapsed_secs: f64,
    },
}

pub fn spawn_play(
    env: &LaunchEnv,
    debug: bool,
    extra: &[String],
    ctx: &egui::Context,
) -> Result<mpsc::Receiver<PlayEvent>, String> {
    let exe = env
        .pythonw
        .as_ref()
        .ok_or_else(|| "Python windowless runtime was not found.".to_string())?
        .clone();
    let script = env
        .rl_play_py
        .as_ref()
        .ok_or_else(|| "recomp/release/rl_play.py was not found.".to_string())?
        .clone();
    let game_dir = env.data.join("game");
    let cwd = env.here.clone();

    let (tx, rx) = mpsc::channel();
    let repaint = ctx.clone();

    let mut cmd = Command::new(&exe);
    cmd.arg("-E")
        .arg("-s")
        .arg(&script)
        .arg("--game")
        .arg(&game_dir);
    if debug {
        cmd.arg("--debug");
    }
    // the game's own flags (--desktop, --range) go after rl_play's: it passes them on to the player
    cmd.args(extra);
    cmd.current_dir(&cwd)
        .env_remove("RECOMPLAUNCHER")
        .env_remove("RECOMPLAUNCHER_DATA")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    apply_no_window(&mut cmd);

    let mut child = cmd
        .spawn()
        .map_err(|e| format!("Could not start the game: {e}"))?;
    let stdout = child.stdout.take();
    let stderr = child.stderr.take();

    let err_buf = Arc::new(Mutex::new(String::new()));
    let err_reader = Arc::clone(&err_buf);
    let err_thread = stderr.map(|se| {
        thread::spawn(move || {
            for line in BufReader::new(se).lines().map_while(Result::ok) {
                let mut g = err_reader.lock().unwrap();
                if g.len() < 4000 {
                    if !g.is_empty() {
                        g.push('\n');
                    }
                    g.push_str(&line);
                }
            }
        })
    });

    thread::spawn(move || {
        let mut began = Instant::now();
        if let Some(so) = stdout {
            for line in BufReader::new(so).lines().map_while(Result::ok) {
                if let Some((attempt, max)) = parse_play_retry(&line) {
                    began = Instant::now();
                    let _ = tx.send(PlayEvent::Retry { attempt, max });
                    repaint.request_repaint();
                }
            }
        }
        let code = child.wait().ok().and_then(|s| s.code()).unwrap_or(1);
        if let Some(t) = err_thread {
            let _ = t.join();
        }
        let err = err_buf.lock().unwrap().trim().to_string();
        let _ = tx.send(PlayEvent::Finished {
            code,
            stderr: err,
            elapsed_secs: began.elapsed().as_secs_f64(),
        });
        repaint.request_repaint();
    });

    Ok(rx)
}

// --------------------------------------------------------------------------- Self-update swap

pub fn has_pending_staged_update(env: &LaunchEnv) -> bool {
    env.data.join("update").join("ready.json").is_file()
}

pub fn apply_staged_update(env: &LaunchEnv) -> Result<(), String> {
    let up = env.data.join("update");
    let staged = up.join("staged");
    let ready = up.join("ready.json");
    let new_app = staged.join("app");
    let old_app = env.app.with_extension("old");
    if env.app == env.here {
        return Err(
            "This RETUBED folder uses an old layout. Unpack the new zip into a new folder."
                .to_string(),
        );
    }
    if !new_app.join("release.json").is_file() || !staged.join("RETUBED.exe").is_file() {
        return Err("The unpacked update is incomplete. Start the update again.".to_string());
    }
    let _lock = retubed_pipeline::LockGuard::acquire(&env.data)
        .map_err(|_| "RETUBED is already setting up the game in another window.".to_string())?;

    let _ = try_remove_path(&old_app);
    if old_app.exists() {
        return Err(format!(
            "The folder {} is in use and could not be removed. Close other RETUBED windows and try again.",
            old_app.display()
        ));
    }
    std::fs::rename(&env.app, &old_app)
        .map_err(|e| format!("The update could not be put in place. {e}"))?;
    if let Err(e) = std::fs::rename(&new_app, &env.app) {
        let _ = std::fs::rename(&old_app, &env.app);
        return Err(format!("The update could not be put in place. {e}"));
    }

    let self_exe = std::env::current_exe().ok();
    if let Ok(entries) = std::fs::read_dir(&staged) {
        for entry in entries.flatten() {
            let src = entry.path();
            let dst = env.here.join(entry.file_name());
            let is_self = self_exe
                .as_ref()
                .map(|me| paths_equal(me, &dst))
                .unwrap_or(false);
            if is_self {
                let self_old = dst.with_extension("exe.old");
                let _ = try_remove_path(&self_old);
                if let Some(me) = self_exe.as_ref() {
                    std::fs::rename(me, &self_old)
                        .map_err(|e| format!("The update could not be put in place. {e}"))?;
                }
            } else if dst.exists() {
                let _ = try_remove_path(&dst);
            }
            std::fs::rename(&src, &dst)
                .map_err(|e| format!("The update could not be put in place. {e}"))?;
        }
    }
    let _ = try_remove_path(&ready);
    let _ = try_remove_path(&staged);
    Ok(())
}

pub fn relaunch_self(env: &LaunchEnv) -> Result<(), String> {
    let target = env.here.join("RETUBED.exe");
    let exe = if target.is_file() {
        target
    } else {
        std::env::current_exe().map_err(|e| e.to_string())?
    };
    Command::new(exe)
        .current_dir(&env.here)
        .spawn()
        .map_err(|e| format!("RETUBED was updated. Start RETUBED.exe again. {e}"))?;
    Ok(())
}

fn try_remove_path(path: &Path) -> std::io::Result<()> {
    if path.is_dir() {
        std::fs::remove_dir_all(path)
    } else if path.is_file() {
        std::fs::remove_file(path)
    } else {
        Ok(())
    }
}

fn paths_equal(a: &Path, b: &Path) -> bool {
    a.to_string_lossy()
        .eq_ignore_ascii_case(&b.to_string_lossy())
}

// --------------------------------------------------------------------------- Pure helpers

pub fn parse_play_retry(line: &str) -> Option<(u32, u32)> {
    let parts: Vec<&str> = line.trim().split(' ').collect();
    if parts.len() == 3 && parts[0] == "retry" {
        let n = parts[1].parse::<u32>().ok()?;
        let most = parts[2].parse::<u32>().ok()?;
        if n > 1 && n <= most && most < 100 {
            return Some((n, most));
        }
    }
    None
}

pub fn is_addon_file(path: &Path) -> bool {
    path.file_name()
        .map(|n| n.to_string_lossy().eq_ignore_ascii_case(PREORDER_FILE_NAME))
        .unwrap_or(false)
        && path.is_file()
}

pub fn is_mod_droppable(path: &Path) -> bool {
    let ext = path
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    matches!(ext.as_str(), "zip" | "dll" | "h3mod" | "hdog") && path.is_file()
}

pub fn is_mod_candidate(path: &Path) -> bool {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    if name.ends_with(".hdog") && name.starts_with("footlong.") {
        return false;
    }
    let ext = path
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    matches!(ext.as_str(), "zip" | "dll" | "h3mod" | "hdog") && !is_addon_file(path) && path.is_file()
}

pub fn format_last_checked(last_check: f64, auto_on: bool) -> String {
    let auto_suffix = if auto_on {
        ""
    } else {
        " Automatic checks are off."
    };
    if last_check <= 0.0 {
        return format!("Never checked for updates.{auto_suffix}");
    }
    let secs = last_check as i64;
    let Some(utc) = Local.timestamp_opt(secs, 0).single() else {
        return format!("Never checked for updates.{auto_suffix}");
    };
    let today = Local::now().date_naive();
    let d = utc.date_naive();
    let day = if d == today {
        "today".to_string()
    } else if d == today.pred_opt().unwrap_or(today) {
        "yesterday".to_string()
    } else {
        utc.format("%B %-d, %Y").to_string()
    };
    format!(
        "Last checked for updates {day} at {}.{auto_suffix}",
        utc.format("%-I:%M %p")
    )
}

/// Exact port of `Retubed.cs::SentenceErrors`.
pub fn sentence_errors(typed: &str) -> Option<String> {
    if typed == LIABILITY_SENTENCE {
        return None;
    }
    let marks = |s: &str| -> String {
        s.chars()
            .filter(|c| !c.is_alphabetic() && *c != ' ')
            .collect()
    };
    let words = |s: &str| -> String {
        s.chars()
            .filter(|c| c.is_alphabetic() || *c == ' ')
            .collect()
    };
    let caps = |s: &str| -> String { s.chars().filter(|c| c.is_uppercase()).collect() };

    let mut errors = Vec::new();
    let spelling = words(typed).to_lowercase() != words(LIABILITY_SENTENCE).to_lowercase();
    let caps_wrong = if spelling {
        caps(typed) != caps(LIABILITY_SENTENCE)
    } else {
        words(typed) != words(LIABILITY_SENTENCE)
    };
    if caps_wrong {
        errors.push("capitalization");
    }
    if marks(typed) != marks(LIABILITY_SENTENCE) {
        errors.push("punctuation");
    }
    if spelling {
        errors.push("spelling");
    }
    if errors.is_empty() {
        errors.push("spelling");
    }
    Some(format!("error: {}", errors.join(", ")))
}

pub fn is_newer_version(offer: &str, current: &str) -> bool {
    let Some(o) = parse_version_parts(offer) else {
        return false;
    };
    let Some(c) = parse_version_parts(current) else {
        return false;
    };
    let len = o.len().max(c.len());
    for i in 0..len {
        let ov = o.get(i).copied().unwrap_or(0);
        let cv = c.get(i).copied().unwrap_or(0);
        if ov != cv {
            return ov > cv;
        }
    }
    false
}

fn parse_version_parts(raw: &str) -> Option<Vec<u64>> {
    let s = raw.trim();
    let s = s.strip_prefix('v').or_else(|| s.strip_prefix('V')).unwrap_or(s);
    let core = s.split(['-', '+']).next().unwrap_or("").trim();
    if core.is_empty() {
        return None;
    }
    let mut parts = Vec::new();
    for seg in core.split('.') {
        if seg.is_empty() {
            return None;
        }
        parts.push(seg.parse::<u64>().ok()?);
    }
    if parts.is_empty() {
        None
    } else {
        Some(parts)
    }
}

pub fn filter_stale_offer(status: &mut StatusData) {
    if let Some(ref offer) = status.updates.offer {
        if !is_newer_version(&offer.version, &status.release.version) {
            status.updates.offer = None;
        }
    }
}

pub fn offer_notes_lines(offer: &UpdateOffer) -> Vec<String> {
    let mut out = Vec::new();
    for line in offer.notes.iter().take(3) {
        if line.chars().count() > 78 {
            let cut: String = line.chars().take(75).collect();
            out.push(format!("{cut}..."));
        } else {
            out.push(line.clone());
        }
    }
    if offer.needs_quest {
        out.push(
            "It is for a newer game version. You will need your Quest with the game updated."
                .to_string(),
        );
    }
    out
}

pub fn open_path(path: &Path) {
    if path.as_os_str().is_empty() {
        return;
    }
    #[cfg(windows)]
    {
        let _ = Command::new("explorer").arg(path).spawn();
    }
    #[cfg(target_os = "macos")]
    {
        let _ = Command::new("open").arg(path).spawn();
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let _ = Command::new("xdg-open").arg(path).spawn();
    }
}

pub fn show_in_folder(path: &Path) {
    #[cfg(windows)]
    {
        let _ = Command::new("explorer")
            .arg(format!("/select,{}", path.display()))
            .spawn();
    }
    #[cfg(not(windows))]
    {
        if let Some(parent) = path.parent() {
            open_path(parent);
        }
    }
}

pub fn result_lines(v: &Value, key: &str) -> Vec<String> {
    v.get(key)
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(Value::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default()
}

pub fn join_non_empty(lines: &[String], fallback: &str) -> String {
    let keep: Vec<&str> = lines
        .iter()
        .map(|l| l.trim())
        .filter(|l| !l.is_empty())
        .collect();
    if keep.is_empty() {
        fallback.to_string()
    } else {
        keep.join("\n")
    }
}

pub fn updates_stamp(data: &Path) -> String {
    let dir = data.join("mods");
    let f = dir.join("updates.json");
    let m = dir.join("updates.running");
    let ticks = std::fs::metadata(&f)
        .and_then(|md| md.modified())
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let looking = std::fs::metadata(&m)
        .and_then(|md| md.modified())
        .ok()
        .and_then(|t| t.elapsed().ok())
        .map(|d| d.as_secs() < 120)
        .unwrap_or(false);
    format!("{ticks}|{}", if looking { 1 } else { 0 })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sentence_errors_matches_retubed_cs() {
        assert_eq!(sentence_errors(LIABILITY_SENTENCE), None);
        assert_eq!(
            sentence_errors("yes, i'm sure, and i accept liability."),
            Some("error: capitalization".into())
        );
        assert_eq!(
            sentence_errors("Yes Im sure and I accept liability"),
            Some("error: punctuation".into())
        );
        assert_eq!(
            sentence_errors("Yes, I'm sur, and I accept liability."),
            Some("error: spelling".into())
        );
    }

    #[test]
    fn parse_play_retry_works() {
        assert_eq!(parse_play_retry("retry 2 3"), Some((2, 3)));
        assert_eq!(parse_play_retry("retry 1 3"), None);
        assert_eq!(parse_play_retry("hello"), None);
    }

    #[test]
    fn last_checked_never() {
        assert_eq!(format_last_checked(0.0, true), "Never checked for updates.");
        assert_eq!(
            format_last_checked(0.0, false),
            "Never checked for updates. Automatic checks are off."
        );
    }

    #[test]
    fn is_newer_version_strict_semver() {
        assert!(!is_newer_version("0.2.19", "0.2.19"));
        assert!(!is_newer_version("v0.2.19", "0.2.19"));
        assert!(!is_newer_version("0.2.18", "0.2.19"));
        assert!(is_newer_version("0.2.20", "0.2.19"));
        assert!(is_newer_version("v0.3.0", "0.2.19"));
        assert!(is_newer_version("0.2.19.1", "0.2.19"));
        assert!(!is_newer_version("0.2.19.0", "0.2.19"));
        assert!(!is_newer_version("0.2.19-rc1", "0.2.19"));
        assert!(!is_newer_version("", "0.2.19"));
        assert!(!is_newer_version("0.2.20", "invalid"));
    }

    #[test]
    fn filter_stale_offer_clears_equal_and_older() {
        let mut st = StatusData::default();
        st.release.version = "0.2.19".into();
        st.updates.offer = Some(UpdateOffer {
            version: "0.2.19".into(),
            ..Default::default()
        });
        filter_stale_offer(&mut st);
        assert!(st.updates.offer.is_none());

        st.updates.offer = Some(UpdateOffer {
            version: "0.2.18".into(),
            ..Default::default()
        });
        filter_stale_offer(&mut st);
        assert!(st.updates.offer.is_none());

        st.updates.offer = Some(UpdateOffer {
            version: "0.2.20".into(),
            ..Default::default()
        });
        filter_stale_offer(&mut st);
        assert_eq!(st.updates.offer.as_ref().map(|o| o.version.as_str()), Some("0.2.20"));
    }

    #[test]
    fn status_data_deserializes_live_shape() {
        let json = r#"{"e":"result","ok":true,"code":0,"release":{"version":"0.2.19","game_build":"v200599","game_version":"20261215C"},"built":true,"stale":false,"accepted":false,"files":null,"updates":{"asked":true,"on":true,"last_check":0.0,"offer":null},"runtime":true,"saves":null,"venture":true,"space":{"free_gb":100.5,"need_gb":17,"low":false},"path":{"folder":"short","length":10,"most":62,"long":false},"addons":[],"addons_found":[],"addons_on":true,"build_minutes":"10 to 30","low_memory":false,"busy":false,"logs":"logs","mods":{"on":false,"folder":"mods","version":"5.4.23.6","console":null,"root":"mods","count":0,"enabled":0,"bepinex":0,"quest":0,"problems":0,"updates":{"auto":false,"looking":false,"available":0,"ready":0,"checking":false},"quest_available":true,"pending":false}}"#;
        let st: StatusData = serde_json::from_str(json).expect("StatusData parse");
        assert!(st.ok && st.built && st.venture);
        assert_eq!(st.release.game_build, "v200599");
        assert_eq!(st.release.game_version, "20261215C");
        assert_eq!(st.mods.version, "5.4.23.6");
    }
}
