use retubed_core::progress::ProgressEvent;
use retubed_pipeline::preflight::{
    discover_base_hdog, discover_preorder_hdog, BASE_CONTAINER_NAME, EMPTY_PLAYER_MARKER,
    GAME_PACKAGE_DIR, PREORDER_CONTAINER_NAME,
};
use retubed_pipeline::{ConvertConfig, PreflightReport, STAGES};
use std::collections::VecDeque;
use std::path::{Path, PathBuf};

pub const MAX_LOG_LINES: usize = 5000;
#[allow(dead_code)]
pub const LIABILITY_SENTENCE: &str = "Yes, I'm sure, and I accept liability.";

// Stage weights matching `recomp/release/rl_build.py` (measured seconds).
pub const STAGE_WEIGHTS_BESIDE: &[(&str, f64)] = &[
    ("verify", 0.2),
    ("unpack", 1.1),
    ("recover", 79.0),
    ("sanitize", 15.5),
    ("derive", 2.1),
    ("patch", 289.3),
    ("compile", 13.6),
    ("ilpp", 10.9),
    ("stubs", 2.6),
    ("content", 3.2),
    ("textures", 76.2),
    ("assemble", 20.1),
];

pub const STAGE_WEIGHTS_SERIAL: &[(&str, f64)] = &[
    ("verify", 0.2),
    ("unpack", 1.1),
    ("recover", 79.0),
    ("sanitize", 14.7),
    ("derive", 1.4),
    ("patch", 209.0),
    ("compile", 14.1),
    ("ilpp", 10.8),
    ("stubs", 2.6),
    ("content", 253.2),
    ("textures", 76.2),
    ("assemble", 19.9),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Setup,
    Building,
    Ready,
    Error,
}

#[derive(Debug, Clone, PartialEq)]
pub enum StageState {
    Pending,
    Running {
        fraction: Option<f32>,
        detail: String,
    },
    UpToDate,
    Done {
        seconds: f64,
    },
    Skipped,
    Failed(String),
}

impl StageState {
    #[allow(dead_code)]
    pub fn label(&self) -> String {
        match self {
            Self::Pending => "pending".into(),
            Self::Running { fraction, detail } => match (fraction, detail.is_empty()) {
                (Some(f), true) => format!("{}%", (f.clamp(0.0, 1.0) * 100.0).round() as i32),
                (Some(f), false) => {
                    format!("{}% — {detail}", (f.clamp(0.0, 1.0) * 100.0).round() as i32)
                }
                (None, false) => detail.clone(),
                (None, true) => "running".into(),
            },
            Self::UpToDate => "up to date".into(),
            Self::Done { seconds } => format!("{seconds:.1} s"),
            Self::Skipped => "skipped".into(),
            Self::Failed(err) => format!("failed: {err}"),
        }
    }
}

#[allow(dead_code)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LiabilityCheck {
    Accepted,
    Mismatch(&'static str),
}

/// Validate the exact unsupported-build liability bypass phrase matching `Retubed.cs`.
#[allow(dead_code)]
pub fn validate_liability_phrase(input: &str) -> LiabilityCheck {
    let trimmed = input.trim();
    if trimmed == LIABILITY_SENTENCE {
        return LiabilityCheck::Accepted;
    }
    if trimmed.eq_ignore_ascii_case(LIABILITY_SENTENCE) {
        return LiabilityCheck::Mismatch("capitalization");
    }
    let strip_punct = |s: &str| -> String {
        s.chars()
            .filter(|c| c.is_alphanumeric() || c.is_whitespace())
            .collect::<String>()
            .to_ascii_lowercase()
    };
    if strip_punct(trimmed) == strip_punct(LIABILITY_SENTENCE) {
        return LiabilityCheck::Mismatch("punctuation");
    }
    LiabilityCheck::Mismatch("spelling")
}

/// Human-friendly label for a pipeline stage.
pub fn stage_display_name(stage: &str) -> &'static str {
    match stage {
        "verify" => "Verify APK",
        "unpack" => "Unpack binaries",
        "recover" => "Recover game code",
        "sanitize" => "Sanitize C#",
        "derive" => "Derive tables",
        "patch" => "Patch source",
        "compile" => "Compile assemblies",
        "ilpp" => "IL post-process",
        "stubs" => "Quiet stubs",
        "content" => "Convert content",
        "textures" => "Texture mipgroups",
        "assemble" => "Assemble player",
        _ => "Unknown stage",
    }
}

pub fn format_elapsed(secs: f64) -> String {
    let total = secs.max(0.0).floor() as u64;
    format!("{}:{:02}", total / 60, total % 60)
}

#[allow(dead_code)]
#[derive(Debug, Clone)]
pub struct GuiState {
    pub page: Page,
    pub apk_path: String,
    pub base_hdog_path: String,
    pub preorder_hdog_path: String,
    pub empty_player_path: String,
    pub tools_json_path: String,
    pub port_root_path: String,
    pub work_dir: String,
    pub out_dir: String,

    // Advanced options
    pub patch_mode: String,
    pub content_backend: String,
    pub textures_backend: String,
    pub threads: String,
    pub force_stages: String,
    pub skip_xr_layer: bool,
    pub allow_unknown_build: bool,

    // Runtime state
    pub content_beside: bool,
    pub stages: Vec<(String, StageState)>,
    pub overall_progress: f32,
    pub current_stage: Option<String>,
    pub logs: VecDeque<String>,
    pub details_open: bool,
    pub auto_scroll: bool,
    pub confirm_cancel_open: bool,
    pub error_message: Option<String>,
    pub total_seconds: Option<f64>,
    pub preflight: Option<PreflightReport>,

    // Wrong-build liability modal
    pub liability_modal_open: bool,
    pub liability_input: String,
    pub liability_error: Option<&'static str>,

    // Status line for drag-and-drop or validation feedback
    pub drop_notice: Option<String>,
}

impl Default for GuiState {
    fn default() -> Self {
        let stages = STAGES
            .iter()
            .map(|&s| (s.to_string(), StageState::Pending))
            .collect();
        Self {
            page: Page::Setup,
            apk_path: String::new(),
            base_hdog_path: String::new(),
            preorder_hdog_path: String::new(),
            empty_player_path: String::new(),
            tools_json_path: String::new(),
            port_root_path: String::new(),
            work_dir: String::new(),
            out_dir: String::new(),
            patch_mode: "native-only".into(),
            content_backend: "native".into(),
            textures_backend: "native".into(),
            threads: String::new(),
            force_stages: String::new(),
            skip_xr_layer: false,
            allow_unknown_build: false,
            content_beside: true,
            stages,
            overall_progress: 0.0,
            current_stage: None,
            logs: VecDeque::with_capacity(256),
            details_open: false,
            auto_scroll: true,
            confirm_cancel_open: false,
            error_message: None,
            total_seconds: None,
            preflight: None,
            liability_modal_open: false,
            liability_input: String::new(),
            liability_error: None,
            drop_notice: None,
        }
    }
}

#[allow(dead_code)]
impl GuiState {
    pub fn reset_for_build(&mut self, content_beside: bool) {
        self.page = Page::Building;
        self.content_beside = content_beside;
        for (_, st) in &mut self.stages {
            *st = StageState::Pending;
        }
        self.overall_progress = 0.0;
        self.current_stage = None;
        self.logs.clear();
        self.error_message = None;
        self.total_seconds = None;
        self.confirm_cancel_open = false;
    }

    pub fn has_resumable_work(&self) -> bool {
        if self.work_dir.trim().is_empty() {
            return false;
        }
        Path::new(self.work_dir.trim()).join("manifest.json").is_file()
    }

    pub fn is_unsupported_build_error(&self) -> bool {
        self.error_message
            .as_deref()
            .map(|e| e.to_ascii_lowercase().contains("not the supported build"))
            .unwrap_or(false)
    }

    pub fn can_build(&self) -> bool {
        !self.apk_path.trim().is_empty()
            && !self.work_dir.trim().is_empty()
            && !self.out_dir.trim().is_empty()
    }

    pub fn build_config(&self) -> ConvertConfig {
        let opt_path = |s: &str| {
            let t = s.trim();
            if t.is_empty() {
                None
            } else {
                Some(PathBuf::from(t))
            }
        };
        let threads = self.threads.trim().parse::<usize>().ok().filter(|&n| n > 0);
        let mut addons = Vec::new();
        if let Some(dlc) = opt_path(&self.preorder_hdog_path) {
            addons.push(dlc);
        }
        ConvertConfig {
            apk: PathBuf::from(self.apk_path.trim()),
            work: PathBuf::from(self.work_dir.trim()),
            out: PathBuf::from(self.out_dir.trim()),
            force: self.force_stages.trim().to_string(),
            threads,
            tools: opt_path(&self.tools_json_path),
            patch_mode: self.patch_mode.clone(),
            port_root: opt_path(&self.port_root_path),
            data: opt_path(&self.base_hdog_path),
            empty_player: opt_path(&self.empty_player_path),
            content_backend: self.content_backend.clone(),
            textures_backend: self.textures_backend.clone(),
            content_beside: if self.content_beside {
                "auto".into()
            } else {
                "no".into()
            },
            allow_unknown: self.allow_unknown_build,
            addons,
            no_xr_layer: self.skip_xr_layer,
            ..Default::default()
        }
    }

    pub fn apply_preflight(&mut self, report: PreflightReport) {
        if self.port_root_path.is_empty() {
            if let Some(ref p) = report.port_root {
                self.port_root_path = p.to_string_lossy().into_owned();
            }
        }
        if self.tools_json_path.is_empty() {
            if let Some(ref p) = report.tools_json {
                self.tools_json_path = p.to_string_lossy().into_owned();
            }
        }
        if self.empty_player_path.is_empty() {
            if let Some(ref p) = report.empty_player {
                self.empty_player_path = p.to_string_lossy().into_owned();
            }
        }
        if self.base_hdog_path.is_empty() {
            if let Some(ref p) = report.base_hdog {
                self.base_hdog_path = p.to_string_lossy().into_owned();
            }
        }
        if self.preorder_hdog_path.is_empty() {
            if let Some(ref p) = report.preorder_hdog {
                self.preorder_hdog_path = p.to_string_lossy().into_owned();
            }
        }
        self.content_beside = report.content_beside_ok;
        self.preflight = Some(report);
    }

    pub fn push_log(&mut self, line: impl Into<String>) {
        if self.logs.len() >= MAX_LOG_LINES {
            self.logs.pop_front();
        }
        self.logs.push_back(line.into());
    }

    pub fn logs_as_text(&self) -> String {
        let mut out = String::new();
        for (i, line) in self.logs.iter().enumerate() {
            if i > 0 {
                out.push('\n');
            }
            out.push_str(line);
        }
        out
    }

    /// Classify dropped files or folders and populate the corresponding setup fields.
    pub fn handle_dropped_paths(&mut self, paths: &[PathBuf]) -> usize {
        let mut matched = 0usize;
        for path in paths {
            if path.is_dir() {
                matched += self.classify_dir(path);
            } else {
                matched += self.classify_file(path);
            }
        }
        if matched > 0 {
            self.drop_notice = Some(format!("Imported {matched} item(s) from drop."));
        } else if !paths.is_empty() {
            self.drop_notice = Some("No recognized game files found in dropped item(s).".into());
        }
        matched
    }

    fn classify_file(&mut self, path: &Path) -> usize {
        let name = path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_ascii_lowercase();
        if name.ends_with(".apk") {
            let mut count = 1usize;
            self.apk_path = path.to_string_lossy().into_owned();
            if self.base_hdog_path.is_empty() {
                if let Some(base) = discover_base_hdog(path) {
                    self.base_hdog_path = base.to_string_lossy().into_owned();
                    count += 1;
                }
            }
            if self.preorder_hdog_path.is_empty() {
                let base_ref = if self.base_hdog_path.is_empty() {
                    None
                } else {
                    Some(Path::new(self.base_hdog_path.as_str()))
                };
                if let Some(dlc) = discover_preorder_hdog(base_ref, Some(path)) {
                    self.preorder_hdog_path = dlc.to_string_lossy().into_owned();
                    count += 1;
                }
            }
            return count;
        }
        if name == PREORDER_CONTAINER_NAME || (name.contains("preorder") && name.ends_with(".hdog"))
        {
            self.preorder_hdog_path = path.to_string_lossy().into_owned();
            return 1;
        }
        if name == BASE_CONTAINER_NAME || name.ends_with(".hdog") {
            self.base_hdog_path = path.to_string_lossy().into_owned();
            return 1;
        }
        if name == "tools.json" {
            self.tools_json_path = path.to_string_lossy().into_owned();
            return 1;
        }
        if name == EMPTY_PLAYER_MARKER {
            if let Some(parent) = path.parent() {
                self.empty_player_path = parent.to_string_lossy().into_owned();
                return 1;
            }
        }
        0
    }

    fn classify_dir(&mut self, dir: &Path) -> usize {
        if dir.join(EMPTY_PLAYER_MARKER).is_file() {
            self.empty_player_path = dir.to_string_lossy().into_owned();
            return 1;
        }
        let mut found = 0usize;
        if let Ok(entries) = std::fs::read_dir(dir) {
            let mut apks = Vec::new();
            for entry in entries.filter_map(|e| e.ok()) {
                let p = entry.path();
                if p.is_file() {
                    let lname = entry.file_name().to_string_lossy().to_ascii_lowercase();
                    if lname.ends_with(".apk") {
                        apks.push(p);
                    } else if lname == BASE_CONTAINER_NAME
                        || lname == PREORDER_CONTAINER_NAME
                        || lname == "tools.json"
                    {
                        found += self.classify_file(&p);
                    }
                }
            }
            if let Some(apk) = apks.into_iter().next() {
                found += self.classify_file(&apk);
            }
        }
        let nested_base = dir.join(GAME_PACKAGE_DIR).join(BASE_CONTAINER_NAME);
        if nested_base.is_file() && self.base_hdog_path.is_empty() {
            self.base_hdog_path = nested_base.to_string_lossy().into_owned();
            found += 1;
        }
        let nested_dlc = dir.join(GAME_PACKAGE_DIR).join(PREORDER_CONTAINER_NAME);
        if nested_dlc.is_file() && self.preorder_hdog_path.is_empty() {
            self.preorder_hdog_path = nested_dlc.to_string_lossy().into_owned();
            found += 1;
        }
        found
    }

    /// Apply a structured pipeline `ProgressEvent` to the GUI state machine.
    pub fn apply_event(&mut self, ev: ProgressEvent) {
        match ev {
            ProgressEvent::Log(msg) => {
                self.push_log(msg);
            }
            ProgressEvent::StageStart { stage, .. } => {
                self.page = Page::Building;
                self.current_stage = Some(stage.clone());
                self.set_stage_state(
                    &stage,
                    StageState::Running {
                        fraction: Some(0.0),
                        detail: String::new(),
                    },
                );
                self.push_log(format!("{stage}: running"));
                self.recompute_progress();
            }
            ProgressEvent::StageProgress {
                stage,
                fraction,
                detail,
            } => {
                self.current_stage = Some(stage.clone());
                let prev_frac = self.stage_state(&stage).and_then(|s| match s {
                    StageState::Running { fraction, .. } => *fraction,
                    _ => None,
                });
                let next_frac = fraction.or(prev_frac);
                self.set_stage_state(
                    &stage,
                    StageState::Running {
                        fraction: next_frac,
                        detail: detail.clone(),
                    },
                );
                self.recompute_progress();
            }
            ProgressEvent::StageDone {
                stage,
                seconds,
                skipped,
                up_to_date,
            } => {
                let st = if up_to_date {
                    self.push_log(format!("{stage}: up to date"));
                    StageState::UpToDate
                } else if skipped {
                    self.push_log(format!("{stage}: skipped"));
                    StageState::Skipped
                } else {
                    self.push_log(format!("{stage}: done in {seconds:.1} s"));
                    StageState::Done { seconds }
                };
                self.set_stage_state(&stage, st);
                self.recompute_progress();
            }
            ProgressEvent::StageFailed { stage, error } => {
                self.push_log(format!("{stage}: FAILED: {error}"));
                self.set_stage_state(&stage, StageState::Failed(error.clone()));
                self.error_message = Some(error);
                self.confirm_cancel_open = false;
                self.page = Page::Error;
                self.recompute_progress();
            }
            ProgressEvent::PipelineDone {
                total_seconds,
                out_dir,
            } => {
                self.total_seconds = Some(total_seconds);
                self.out_dir = out_dir.to_string_lossy().into_owned();
                self.overall_progress = 1.0;
                self.current_stage = None;
                self.confirm_cancel_open = false;
                self.page = Page::Ready;
                self.push_log(format!("Done in {total_seconds:.1} s"));
            }
        }
    }

    pub fn stage_state(&self, stage: &str) -> Option<&StageState> {
        self.stages
            .iter()
            .find(|(name, _)| name == stage)
            .map(|(_, st)| st)
    }

    fn set_stage_state(&mut self, stage: &str, state: StageState) {
        if let Some((_, st)) = self.stages.iter_mut().find(|(name, _)| name == stage) {
            *st = state;
        } else {
            self.stages.push((stage.to_string(), state));
        }
    }

    pub fn recompute_progress(&mut self) {
        let weights = if self.content_beside {
            STAGE_WEIGHTS_BESIDE
        } else {
            STAGE_WEIGHTS_SERIAL
        };
        let total: f64 = weights.iter().map(|(_, w)| *w).sum();
        if total <= 0.0 {
            self.overall_progress = 0.0;
            return;
        }
        let mut done = 0.0f64;
        for (name, w) in weights {
            let frac = match self.stage_state(name) {
                Some(StageState::Done { .. })
                | Some(StageState::UpToDate)
                | Some(StageState::Skipped) => 1.0,
                Some(StageState::Running { fraction, .. }) => {
                    fraction.unwrap_or(0.0).clamp(0.0, 1.0) as f64
                }
                _ => 0.0,
            };
            done += w * frac;
        }
        let ratio = (done / total).clamp(0.0, 1.0) as f32;
        if ratio > self.overall_progress {
            self.overall_progress = ratio;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn liability_validator_matches_exact_sentence_and_errors() {
        assert_eq!(
            validate_liability_phrase(LIABILITY_SENTENCE),
            LiabilityCheck::Accepted
        );
        assert_eq!(
            validate_liability_phrase("  Yes, I'm sure, and I accept liability.  "),
            LiabilityCheck::Accepted
        );
        assert_eq!(
            validate_liability_phrase("yes, i'm sure, and i accept liability."),
            LiabilityCheck::Mismatch("capitalization")
        );
        assert_eq!(
            validate_liability_phrase("Yes Im sure and I accept liability"),
            LiabilityCheck::Mismatch("punctuation")
        );
        assert_eq!(
            validate_liability_phrase("Yes I accept"),
            LiabilityCheck::Mismatch("spelling")
        );
    }

    #[test]
    fn weighted_progress_differs_between_beside_and_serial() {
        let mut beside = GuiState::default();
        beside.reset_for_build(true);
        let mut serial = GuiState::default();
        serial.reset_for_build(false);

        for s in ["verify", "unpack", "recover", "sanitize", "derive", "patch", "compile", "ilpp", "stubs", "content"] {
            beside.apply_event(ProgressEvent::StageDone {
                stage: s.into(),
                seconds: 1.0,
                skipped: false,
                up_to_date: false,
            });
            serial.apply_event(ProgressEvent::StageDone {
                stage: s.into(),
                seconds: 1.0,
                skipped: false,
                up_to_date: false,
            });
        }
        assert!(beside.overall_progress > 0.7 && beside.overall_progress < 0.9);
        assert!(serial.overall_progress > 0.8 && serial.overall_progress < 0.95);

        let mut b_content = GuiState::default();
        b_content.reset_for_build(true);
        let mut s_content = GuiState::default();
        s_content.reset_for_build(false);
        b_content.apply_event(ProgressEvent::StageDone {
            stage: "content".into(),
            seconds: 3.0,
            skipped: false,
            up_to_date: false,
        });
        s_content.apply_event(ProgressEvent::StageDone {
            stage: "content".into(),
            seconds: 250.0,
            skipped: false,
            up_to_date: false,
        });
        assert!(
            s_content.overall_progress > b_content.overall_progress * 10.0,
            "serial content weight should dominate beside content weight"
        );
    }

    #[test]
    fn apply_event_handles_transitions_and_ring_buffer_cap() {
        let mut st = GuiState::default();
        st.apply_event(ProgressEvent::StageStart {
            stage: "verify".into(),
            index: 0,
            total: 12,
        });
        assert_eq!(st.page, Page::Building);
        st.apply_event(ProgressEvent::StageProgress {
            stage: "verify".into(),
            fraction: Some(0.5),
            detail: "hashing".into(),
        });
        assert_eq!(
            st.stage_state("verify"),
            Some(&StageState::Running {
                fraction: Some(0.5),
                detail: "hashing".into()
            })
        );
        for i in 0..(MAX_LOG_LINES + 50) {
            st.apply_event(ProgressEvent::Log(format!("line {i}")));
        }
        assert_eq!(st.logs.len(), MAX_LOG_LINES);
        assert_eq!(st.logs.front().map(String::as_str), Some("line 50"));

        st.apply_event(ProgressEvent::StageFailed {
            stage: "verify".into(),
            error: "not the supported build v200599".into(),
        });
        assert_eq!(st.page, Page::Error);
        assert!(st.is_unsupported_build_error());

        st.apply_event(ProgressEvent::PipelineDone {
            total_seconds: 42.5,
            out_dir: PathBuf::from("game_out"),
        });
        assert_eq!(st.page, Page::Ready);
        assert_eq!(st.overall_progress, 1.0);
        assert_eq!(st.total_seconds, Some(42.5));
    }

    #[test]
    fn handle_dropped_paths_classifies_files_and_folders() {
        let unique = format!(
            "retubed_gui_drop_test_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        );
        let root = std::env::temp_dir().join(unique);
        let pkg = root.join(GAME_PACKAGE_DIR);
        fs::create_dir_all(&pkg).unwrap();
        let apk = root.join("com.rustltd.h3vr2.apk");
        let base = pkg.join(BASE_CONTAINER_NAME);
        let dlc = pkg.join(PREORDER_CONTAINER_NAME);
        let tools = root.join("tools.json");
        let ep = root.join("empty_player");
        fs::create_dir_all(&ep).unwrap();
        fs::write(&apk, b"").unwrap();
        fs::write(&base, b"").unwrap();
        fs::write(&dlc, b"").unwrap();
        fs::write(&tools, b"{}").unwrap();
        fs::write(ep.join(EMPTY_PLAYER_MARKER), b"{}").unwrap();

        let mut st = GuiState::default();
        let n = st.handle_dropped_paths(&[root.clone(), ep.clone()]);
        assert!(n >= 4);
        assert_eq!(st.apk_path, apk.to_string_lossy());
        assert_eq!(st.base_hdog_path, base.to_string_lossy());
        assert_eq!(st.preorder_hdog_path, dlc.to_string_lossy());
        assert_eq!(st.tools_json_path, tools.to_string_lossy());
        assert_eq!(st.empty_player_path, ep.to_string_lossy());

        let _ = fs::remove_dir_all(&root);
    }
}
