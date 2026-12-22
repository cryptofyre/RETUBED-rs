use crate::backend::{
    apply_staged_update, filter_stale_offer, format_last_checked, has_pending_staged_update,
    is_addon_file, is_mod_candidate, is_newer_version, join_non_empty, offer_notes_lines,
    open_path, relaunch_self, result_lines, sentence_errors, show_in_folder, spawn_play,
    updates_stamp, DroppedKindEntry, GuiEvent, GuiTaskTag, LaunchEnv, LaunchMode, ModItem,
    ModSettingsData, ModsSummary, PlayEvent, RunningGuiTask, StatusData, UpdateOffer,
    VentureLookData, LIABILITY_SENTENCE, PREORDER_FILE_NAME,
};
use crate::mods_view::{
    render_mod_settings, render_mods, ModSettingsState, ModsAction, ModsViewState,
};
use crate::recomp_settings::GpuRisk;
use crate::saves_view::SavesViewState;
use crate::settings_view::{SettingsAction, SettingsViewState};
use crate::state::{
    format_elapsed, stage_display_name, validate_liability_phrase, GuiState, LiabilityCheck, Page,
    StageState, STAGE_WEIGHTS_BESIDE, STAGE_WEIGHTS_SERIAL,
};
use crate::theme;
use base64::engine::general_purpose::STANDARD as BASE64;
use base64::Engine;
use chrono::Local;
use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, Frame, Layout, Margin, RichText, ScrollArea,
    Stroke, StrokeKind, Vec2,
};
use retubed_core::progress::{CancelToken, ProgressEvent, ProgressSink};
use retubed_pipeline::{run_convert, run_preflight, LockGuard, LOW_MEMORY_WARNING};
use rfd::FileDialog;
use serde_json::Value;
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

const MAX_LOG_LINES: usize = 3000;

#[derive(Debug, Clone, PartialEq, Eq)]
enum Screen {
    Loading,
    Welcome { again: bool },
    VentureSummary(VentureSummaryData),
    Offer,
    Stale,
    Ready,
    Working { kind: WorkKind, headline: String, body: String, warning: Option<String> },
    Looking { headline: String },
    Playing { debug: bool, retry: Option<(u32, u32)> },
    DebugDone { code: i32, dir: PathBuf, newest: Option<PathBuf>, first_err: String },
    Options,
    Message(MessageState),
    Saves,
    Mods,
    ModSettings,
    Settings,
    CustomBuild,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct VentureSummaryData {
    saves_count: usize,
    has_pack: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum WorkKind {
    Copy,
    Build,
    Update,
    Addons,
    ModsOn,
    ModsInstall,
    ModsUpdate,
    Prepare,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MsgAction {
    Reload,
    Route,
    Quest,
    VentureGuide,
    Pick,
    StartBuild,
    Options,
    LookForAddons,
    OpenFolder(MsgPath),
    ShowInFolder,
    ModsPage,
    ModsInstallAfter,
    ConfirmUninstall,
    ConfirmTurnOff,
    PlayAfterPrepare,
    OpenSettings,
    ResetGraphicsAndReload,
    PlaySafeGraphics,
    CloseApp,
    UpdateRetry,
    DisableAnyBuildReload,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MsgPath {
    LongFolder,
    BuildLog,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct MsgBtn {
    text: String,
    primary: bool,
    action: MsgAction,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct MessageState {
    headline: String,
    body: String,
    buttons: Vec<MsgBtn>,
    show_browse_dlc: bool,
    show_anyway_link: bool,
    show_keep_settings: bool,
    path_folder: String,
    log_path: String,
    zip_path: String,
    uninstall_id: String,
    toggle_off_id: String,
    pending_mod_paths: Vec<PathBuf>,
    anyway_target: Option<AnywayTarget>,
}

impl MessageState {
    fn simple(headline: impl Into<String>, body: impl Into<String>, buttons: Vec<MsgBtn>) -> Self {
        Self {
            headline: headline.into(),
            body: body.into(),
            buttons,
            show_browse_dlc: false,
            show_anyway_link: false,
            show_keep_settings: false,
            path_folder: String::new(),
            log_path: String::new(),
            zip_path: String::new(),
            uninstall_id: String::new(),
            toggle_off_id: String::new(),
            pending_mod_paths: Vec::new(),
            anyway_target: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AnywayTarget {
    Quest,
    Build,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AfterAddon {
    Reload,
    StartBuild,
    VentureGuide,
}

pub struct RetubedApp {
    env: LaunchEnv,
    pending_mode: LaunchMode,
    screen: Screen,
    status: Option<StatusData>,

    // Shared UI state
    details_open: bool,
    logs: VecDeque<String>,
    notes: Vec<String>,
    offer_shown: bool,
    mods_auto_done: bool,
    stopping: bool,
    any_build: bool,
    any_files: Option<(String, String)>,
    last_update_zip: Option<String>,
    debug_play: bool,
    play_menu_open: bool,
    start_range: bool,
    play_desktop: bool,
    play_safe_graphics: bool,
    play_started: Option<Instant>,

    // Setup checkboxes
    chk_saves: bool,
    chk_dlc: bool,
    chk_ask: bool,
    chk_keep_settings: bool,
    want_saves: bool,
    ask_arg: Option<bool>,
    dlc_arg: Option<bool>,
    after_addon: AfterAddon,

    // Progress state
    progress_pct: Option<f32>,
    progress_text: String,

    // Active background tasks
    gui_task: Option<RunningGuiTask>,
    play_rx: Option<Receiver<PlayEvent>>,
    play_pending_mods: bool,
    mods_select_after: Option<String>,
    mods_install_after: Option<Vec<PathBuf>>,
    mods_status_after: Option<(String, Option<String>)>,
    mods_prepare_then_play: bool,

    // Modals
    anyway_modal_open: bool,
    anyway_input: String,
    anyway_error: Option<String>,
    anyway_target: AnywayTarget,
    close_confirm_open: bool,
    close_after_stop: bool,

    // Sub-views
    saves_view: SavesViewState,
    mods_view: ModsViewState,
    settings_view: SettingsViewState,
    mod_settings: Option<ModSettingsState>,
    last_mods_poll: Instant,

    // Native Rust custom build view (preserved from retubed-pipeline)
    custom: GuiState,
    custom_rx: Option<Receiver<ProgressEvent>>,
    custom_cancel: Option<CancelToken>,
    custom_started: Option<Instant>,

    // Viewport sizing cache
    last_target_size: Vec2,
}

impl RetubedApp {
    pub fn new(cc: &eframe::CreationContext<'_>, env: LaunchEnv) -> Self {
        theme::apply(&cc.egui_ctx);

        // Apply pending staged update if one was downloaded earlier.
        if has_pending_staged_update(&env) {
            if apply_staged_update(&env).is_ok() {
                let _ = relaunch_self(&env);
                std::process::exit(0);
            }
        }

        let mut custom = GuiState::default();
        let cwd = env
            .port_root
            .clone()
            .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")));
        let work_default = env.data.join("cache").join("work");
        let out_default = env.data.join("game");
        custom.work_dir = work_default.to_string_lossy().into_owned();
        custom.out_dir = out_default.to_string_lossy().into_owned();
        let report = run_preflight(&work_default, None, Some(&cwd));
        custom.apply_preflight(report);

        let pending_mode = env.mode.clone();
        let has_py = env.has_python_backend();

        let mut settings_view = SettingsViewState::default();
        settings_view.open(&env);

        let mut app = Self {
            env,
            pending_mode,
            screen: if has_py {
                Screen::Loading
            } else {
                Screen::CustomBuild
            },
            status: None,
            details_open: false,
            logs: VecDeque::with_capacity(256),
            notes: Vec::new(),
            offer_shown: false,
            mods_auto_done: false,
            stopping: false,
            any_build: false,
            any_files: None,
            last_update_zip: None,
            debug_play: false,
            play_menu_open: false,
            start_range: false,
            play_desktop: false,
            play_safe_graphics: false,
            play_started: None,
            chk_saves: true,
            chk_dlc: true,
            chk_ask: true,
            chk_keep_settings: true,
            want_saves: false,
            ask_arg: None,
            dlc_arg: None,
            after_addon: AfterAddon::Reload,
            progress_pct: None,
            progress_text: String::new(),
            gui_task: None,
            play_rx: None,
            play_pending_mods: false,
            mods_select_after: None,
            mods_install_after: None,
            mods_status_after: None,
            mods_prepare_then_play: false,
            anyway_modal_open: false,
            anyway_input: String::new(),
            anyway_error: None,
            anyway_target: AnywayTarget::Quest,
            close_confirm_open: false,
            close_after_stop: false,
            saves_view: SavesViewState::default(),
            mods_view: ModsViewState::default(),
            settings_view,
            mod_settings: None,
            last_mods_poll: Instant::now(),
            custom,
            custom_rx: None,
            custom_cancel: None,
            custom_started: None,
            last_target_size: Vec2::new(theme::MAIN_W, theme::MAIN_H),
        };

        if has_py {
            app.reload(true, &cc.egui_ctx);
        }
        app
    }

    fn log(&mut self, line: impl Into<String>) {
        if self.logs.len() >= MAX_LOG_LINES {
            self.logs.pop_front();
        }
        self.logs.push_back(line.into());
    }

    fn desired_window_size(&self) -> Vec2 {
        match self.screen {
            Screen::Saves => Vec2::new(theme::SAVES_W, theme::SAVES_H),
            Screen::Mods | Screen::ModSettings => Vec2::new(theme::MODS_W, theme::MODS_H),
            Screen::Settings => Vec2::new(theme::SETTINGS_W, theme::SETTINGS_H),
            Screen::CustomBuild => Vec2::new(theme::CUSTOM_W, theme::CUSTOM_H),
            _ => Vec2::new(
                theme::MAIN_W,
                theme::MAIN_H + if self.details_open && self.screen != Screen::Options { theme::LOG_H } else { 0.0 },
            ),
        }
    }

    fn sync_window_size(&mut self, ctx: &egui::Context) {
        let target = self.desired_window_size();
        if (target - self.last_target_size).length() > 1.0 {
            self.last_target_size = target;
            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(target));
        }
    }

    fn version_subtitle(&self) -> String {
        if let Some(ref st) = self.status {
            let v = if st.release.version.is_empty() {
                "?"
            } else {
                &st.release.version
            };
            let b = if st.release.game_build.is_empty() {
                "?"
            } else {
                &st.release.game_build
            };
            if !st.release.game_version.is_empty() {
                format!("Version {v} for game build {b} ({})", st.release.game_version)
            } else {
                format!("Version {v} for game build {b}")
            }
        } else if self.screen == Screen::CustomBuild {
            "Native Rust converter for game build v200599".to_string()
        } else {
            String::new()
        }
    }

    fn can_footer_nav(&self) -> bool {
        self.gui_task.is_none()
            && self.play_rx.is_none()
            && self.status.is_some()
            && matches!(
                self.screen,
                Screen::Welcome { .. } | Screen::Ready | Screen::Stale
            )
    }

    // ----------------------------------------------------------------------- gui.py task helpers

    fn run_gui(
        &mut self,
        tag: GuiTaskTag,
        args: Vec<String>,
        tree: bool,
        ctx: &egui::Context,
    ) {
        self.stopping = false;
        self.log(format!("> {}", args.join(" ")));
        match RunningGuiTask::spawn(&self.env, tag, args, tree, ctx) {
            Ok(task) => {
                self.gui_task = Some(task);
            }
            Err(e) => {
                self.screen = Screen::Message(MessageState::simple(
                    "Something went wrong",
                    e,
                    vec![MsgBtn {
                        text: "Try again".into(),
                        primary: true,
                        action: MsgAction::Reload,
                    }],
                ));
            }
        }
    }

    fn reload(&mut self, start: bool, ctx: &egui::Context) {
        self.screen = Screen::Loading;
        let mut args = vec!["status".to_string()];
        if start {
            args.push("--start".to_string());
        }
        self.run_gui(GuiTaskTag::Status, args, false, ctx);
    }

    fn append_setup_flags(&self, args: &mut Vec<String>) {
        if let Some(u) = self.ask_arg {
            args.push("--updates".into());
            args.push(if u { "on" } else { "off" }.into());
        }
        if let Some(d) = self.dlc_arg {
            args.push("--addons".into());
            args.push(if d { "on" } else { "off" }.into());
        }
    }

    fn remember_checks(&mut self) {
        if matches!(self.screen, Screen::Welcome { .. } | Screen::Stale) {
            let st = self.status.as_ref();
            let saves_vis = matches!(self.screen, Screen::Welcome { .. })
                && st
                    .map(|s| s.saves.as_deref() != Some("imported") || s.venture)
                    .unwrap_or(false);
            self.want_saves = saves_vis && self.chk_saves;
            if st.map(|s| !s.updates.asked).unwrap_or(false) {
                self.ask_arg = Some(self.chk_ask);
            }
            if matches!(self.screen, Screen::Welcome { .. }) {
                self.dlc_arg = Some(self.chk_dlc);
            }
        }
    }

    fn route(&mut self, ctx: &egui::Context) {
        let Some(st) = self.status.clone() else {
            self.reload(true, ctx);
            return;
        };
        if st.busy {
            self.screen = Screen::Message(MessageState::simple(
                "Setup in progress",
                "RETUBED is already setting up the game in another window.",
                vec![
                    MsgBtn {
                        text: "Try again".into(),
                        primary: true,
                        action: MsgAction::Reload,
                    },
                    MsgBtn {
                        text: "Close".into(),
                        primary: false,
                        action: MsgAction::CloseApp,
                    },
                ],
            ));
            return;
        }
        let mode = std::mem::replace(&mut self.pending_mode, LaunchMode::Normal);
        match mode {
            LaunchMode::Update(z) => {
                self.start_update(z.map(|p| p.to_string_lossy().into_owned()), ctx);
                return;
            }
            LaunchMode::Addon(p) => {
                self.pick_addon(p, ctx);
                return;
            }
            LaunchMode::DropFile(p) => {
                self.what_dropped(vec![p], ctx);
                return;
            }
            LaunchMode::Setup => {
                if st.built && !st.stale {
                    self.enter_welcome(true);
                    return;
                }
            }
            LaunchMode::Normal => {}
        }

        if (!st.built || st.stale) && self.offer_first() {
            return;
        }
        if !st.built {
            self.enter_welcome(false);
            return;
        }
        if st.stale {
            if st.accepted && st.files.is_some() {
                self.start_build(ctx);
            } else {
                self.enter_stale();
            }
            return;
        }
        if !self.mods_auto_done && self.play_rx.is_none() && st.mods.updates.ready > 0 {
            self.mods_auto_done = true;
            self.start_work(WorkKind::ModsUpdate, "Updating mods", "", None);
            self.run_gui(GuiTaskTag::ModsAutoUpdate, vec!["mods".into(), "autoupdate".into()], false, ctx);
            return;
        }
        self.mods_auto_done = true;
        self.screen = Screen::Ready;
    }

    fn offer_first(&mut self) -> bool {
        let has_offer = self
            .status
            .as_ref()
            .and_then(|s| s.updates.offer.as_ref())
            .is_some();
        if !has_offer || self.offer_shown {
            return false;
        }
        self.offer_shown = true;
        self.screen = Screen::Offer;
        true
    }

    fn enter_welcome(&mut self, again: bool) {
        if let Some(ref st) = self.status {
            if !again && st.path.long && !st.built {
                let msg = format!(
                    "This folder's path is {} characters long. The build needs {} or fewer.\n1. Close RETUBED.\n2. Move this folder somewhere short near the drive root (e.g. a top-level RETUBED folder).\n3. Start RETUBED.exe there.\nZip programs often put the folder inside a second folder with the same name. Move the inner one.",
                    st.path.length, st.path.most
                );
                let mut m = MessageState::simple(
                    "Move RETUBED to a shorter folder",
                    msg,
                    vec![
                        MsgBtn {
                            text: "Open this folder".into(),
                            primary: true,
                            action: MsgAction::OpenFolder(MsgPath::LongFolder),
                        },
                        MsgBtn {
                            text: "Close".into(),
                            primary: false,
                            action: MsgAction::CloseApp,
                        },
                    ],
                );
                m.path_folder = st.path.folder.clone();
                self.screen = Screen::Message(m);
                return;
            }
            self.chk_saves = st.saves.as_deref() != Some("imported") || st.venture;
            self.chk_dlc = st.addons_on;
            self.chk_ask = !st.updates.asked;
        }
        self.after_addon = AfterAddon::Reload;
        self.screen = Screen::Welcome { again };
    }

    fn enter_stale(&mut self) {
        if let Some(ref st) = self.status {
            self.chk_ask = !st.updates.asked;
        }
        self.screen = Screen::Stale;
    }

    fn start_work(
        &mut self,
        kind: WorkKind,
        headline: impl Into<String>,
        body: impl Into<String>,
        warning: Option<String>,
    ) {
        self.progress_pct = None;
        self.progress_text.clear();
        self.screen = Screen::Working {
            kind,
            headline: headline.into(),
            body: body.into(),
            warning,
        };
    }

    fn start_quest(&mut self, ctx: &egui::Context) {
        self.start_work(
            WorkKind::Copy,
            "Copying the game from your Quest",
            "Keep the Quest connected and awake. About 3 GB. A minute or two over USB 3, longer over USB 2.",
            None,
        );
        let mut args = vec!["quest".into()];
        if self.want_saves {
            args.push("--saves".into());
        }
        if self.any_build {
            args.push("--any-build".into());
        }
        self.append_setup_flags(&mut args);
        self.run_gui(GuiTaskTag::Quest, args, true, ctx);
    }

    fn start_venture_guide(&mut self, ctx: &egui::Context) {
        self.screen = Screen::Looking {
            headline: "Looking at Venture".into(),
        };
        self.run_gui(GuiTaskTag::VentureLook, vec!["venture-look".into()], false, ctx);
    }

    fn start_venture(&mut self, ctx: &egui::Context) {
        self.screen = Screen::Looking {
            headline: "Looking for the game in Venture".into(),
        };
        let mut args = vec!["venture".into()];
        if self.want_saves {
            args.push("--saves".into());
        }
        self.append_setup_flags(&mut args);
        self.run_gui(GuiTaskTag::Venture, args, false, ctx);
    }

    fn pick_game_folder(&mut self, ctx: &egui::Context) {
        if let Some(dir) = FileDialog::new()
            .set_title("Choose the folder with com.rustltd.h3vr2.apk and footlong.base.hdog")
            .pick_folder()
        {
            self.pick_paths(vec![dir], ctx);
        }
    }

    fn pick_paths(&mut self, paths: Vec<PathBuf>, ctx: &egui::Context) {
        self.screen = Screen::Looking {
            headline: "Looking at the files".into(),
        };
        let mut args = vec!["pick".into()];
        for p in paths {
            args.push("--path".into());
            args.push(p.to_string_lossy().into_owned());
        }
        if self.want_saves {
            args.push("--saves".into());
        }
        self.append_setup_flags(&mut args);
        self.run_gui(GuiTaskTag::Pick, args, false, ctx);
    }

    fn start_build(&mut self, ctx: &egui::Context) {
        let again = self.status.as_ref().map(|s| s.built).unwrap_or(false);
        let mins = self
            .status
            .as_ref()
            .map(|s| s.build_minutes.clone())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "10 to 30".into());
        let body = if again {
            "Only changed parts are rebuilt. Your saves and settings stay.".to_string()
        } else {
            format!("This takes about {mins} minutes. Keep this window open. If you close it, the build continues next time.")
        };
        let warn = self
            .status
            .as_ref()
            .and_then(|s| s.low_memory.then(|| LOW_MEMORY_WARNING.to_string()));
        self.start_work(WorkKind::Build, "Building the game", body, warn);

        let mut args = vec!["build".into()];
        if self.any_build {
            args.push("--any-build".into());
            if let Some((ref apk, ref content)) = self.any_files {
                args.push("--apk".into());
                args.push(apk.clone());
                args.push("--content".into());
                args.push(content.clone());
            }
        }
        self.append_setup_flags(&mut args);
        self.run_gui(GuiTaskTag::Build, args, true, ctx);
    }

    fn start_update(&mut self, from_zip: Option<String>, ctx: &egui::Context) {
        self.last_update_zip = from_zip.clone();
        let built = self.status.as_ref().map(|s| s.built).unwrap_or(false);
        let body = if built {
            "The game is rebuilt afterwards. Your saves and settings stay."
        } else {
            "Setup continues afterwards."
        };
        self.start_work(WorkKind::Update, "Updating RETUBED", body, None);
        let mut args = vec!["update".into()];
        if let Some(z) = from_zip {
            args.push("--zip".into());
            args.push(z);
        }
        self.run_gui(GuiTaskTag::Update, args, true, ctx);
    }

    fn check_updates_now(&mut self, ctx: &egui::Context) {
        self.screen = Screen::Looking {
            headline: "Looking for a newer version".into(),
        };
        self.run_gui(GuiTaskTag::Check, vec!["check".into()], false, ctx);
    }

    fn look_for_addons(&mut self, ctx: &egui::Context) {
        self.start_work(
            WorkKind::Addons,
            "Looking for the pre-order DLC",
            "Checking Venture on this PC and your Quest, if it is connected.",
            None,
        );
        self.run_gui(GuiTaskTag::Addons, vec!["addons".into()], true, ctx);
    }

    fn browse_addon(&mut self, ctx: &egui::Context) {
        if let Some(file) = FileDialog::new()
            .set_title("Choose footlong.preorder_meta.hdog")
            .add_filter("Pre-order DLC", &["hdog"])
            .pick_file()
        {
            self.pick_addon(file, ctx);
        }
    }

    fn pick_addon(&mut self, path: PathBuf, ctx: &egui::Context) {
        self.remember_checks();
        self.screen = Screen::Looking {
            headline: "Looking at the file".into(),
        };
        self.run_gui(
            GuiTaskTag::AddonsFile,
            vec![
                "addons".into(),
                "--file".into(),
                path.to_string_lossy().into_owned(),
            ],
            false,
            ctx,
        );
    }

    fn save_logs_dialog(&mut self, ctx: &egui::Context) {
        let default_name = format!("RETUBED-logs-{}.zip", Local::now().format("%Y%m%d-%H%M"));
        if let Some(dest) = FileDialog::new()
            .set_title("Save your RETUBED logs as")
            .add_filter("Zip file", &["zip"])
            .set_file_name(&default_name)
            .save_file()
        {
            self.screen = Screen::Looking {
                headline: "Zipping your logs".into(),
            };
            self.run_gui(
                GuiTaskTag::Logs,
                vec![
                    "logs".into(),
                    "--out".into(),
                    dest.to_string_lossy().into_owned(),
                ],
                false,
                ctx,
            );
        }
    }

    fn what_dropped(&mut self, files: Vec<PathBuf>, ctx: &egui::Context) {
        self.screen = Screen::Looking {
            headline: "Looking at the files".into(),
        };
        let mut args = vec!["mods".into(), "kind".into()];
        for f in &files {
            args.push(f.to_string_lossy().into_owned());
        }
        self.mods_install_after = Some(files);
        self.run_gui(GuiTaskTag::WhatDropped, args, false, ctx);
    }

    fn open_mods_page(&mut self, install_after: Option<Vec<PathBuf>>, ctx: &egui::Context) {
        self.screen = Screen::Mods;
        self.mods_view.busy = true;
        self.mods_view.say("Loading...", None);
        self.mods_install_after = install_after;
        self.mods_view.updates_stamp = updates_stamp(&self.env.data);
        self.run_gui(
            GuiTaskTag::ModsList,
            vec!["mods".into(), "list".into()],
            false,
            ctx,
        );
    }

    fn start_mods_install(&mut self, files: Vec<PathBuf>, ctx: &egui::Context) {
        let headline = if files.len() == 1 {
            "Installing a mod".to_string()
        } else {
            format!("Installing {} mods", files.len())
        };
        self.start_work(WorkKind::ModsInstall, headline, "", None);
        let mut args = vec!["mods".into(), "install".into()];
        for f in files {
            args.push(f.to_string_lossy().into_owned());
        }
        self.run_gui(GuiTaskTag::ModsInstall, args, false, ctx);
    }

    fn play_chosen(&mut self, debug: bool, ctx: &egui::Context) {
        self.debug_play = debug;
        if self
            .status
            .as_ref()
            .map(|s| s.mods.pending)
            .unwrap_or(false)
        {
            self.mods_prepare_then_play = true;
            self.start_work(
                WorkKind::Prepare,
                "Setting up Quest mods",
                "This takes a few seconds.",
                None,
            );
            self.run_gui(
                GuiTaskTag::ModsPrepare,
                vec!["mods".into(), "prepare".into()],
                false,
                ctx,
            );
            return;
        }
        self.launch_play_now(ctx);
    }

    fn launch_play_now(&mut self, ctx: &egui::Context) {
        let mut extra: Vec<String> = Vec::new();
        if self.play_desktop {
            extra.push("--desktop".into());
        }
        if self.start_range {
            extra.push("--range".into());
        }
        if self.play_safe_graphics {
            extra.push("-pcvr-safe-graphics".into());
        }
        match spawn_play(&self.env, self.debug_play, &extra, ctx) {
            Ok(rx) => {
                self.play_started = Some(Instant::now());
                self.play_rx = Some(rx);
                self.play_pending_mods = false;
                self.screen = Screen::Playing {
                    debug: self.debug_play,
                    retry: None,
                };
            }
            Err(e) => {
                self.screen = Screen::Message(MessageState::simple(
                    "The game could not be started",
                    e,
                    vec![MsgBtn {
                        text: "OK".into(),
                        primary: true,
                        action: MsgAction::Route,
                    }],
                ));
            }
        }
    }

    // ----------------------------------------------------------------------- Event draining

    fn drain_gui_task(&mut self, ctx: &egui::Context) {
        let mut finished: Option<(GuiTaskTag, i32, Option<Value>, String)> = None;
        let mut lines = Vec::new();
        let mut notes = Vec::new();
        let mut prog = None;

        if let Some(ref task) = self.gui_task {
            while let Ok(ev) = task.rx.try_recv() {
                match ev {
                    GuiEvent::Line(l) => lines.push(l),
                    GuiEvent::Note(n) => {
                        lines.push(n.clone());
                        notes.push(n);
                    }
                    GuiEvent::Progress { pct, text } => {
                        prog = Some((pct, text));
                    }
                    GuiEvent::Done {
                        code,
                        result,
                        stderr,
                    } => {
                        finished = Some((task.tag, code, result, stderr));
                        break;
                    }
                }
            }
        }
        for l in lines {
            self.log(l);
        }
        self.notes.extend(notes);
        if let Some((pct, text)) = prog {
            self.progress_pct = pct;
            self.progress_text = text;
        }
        if let Some((tag, code, res, stderr)) = finished {
            self.gui_task = None;
            if !stderr.is_empty() {
                self.log(&stderr);
            }
            if self.close_after_stop {
                self.close_after_stop = false;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                return;
            }
            self.handle_gui_done(tag, code, res, &stderr, ctx);
        }
    }

    fn handle_gui_done(
        &mut self,
        tag: GuiTaskTag,
        code: i32,
        res: Option<Value>,
        stderr: &str,
        ctx: &egui::Context,
    ) {
        let ok = res
            .as_ref()
            .and_then(|v| v.get("ok"))
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let lines = res
            .as_ref()
            .map(|v| result_lines(v, "lines"))
            .unwrap_or_default();
        let fallback_err = if !stderr.is_empty() {
            stderr.lines().last().unwrap_or("Something went wrong.").to_string()
        } else {
            "Something went wrong. Details has more.".to_string()
        };

        // Sync mods summary whenever present.
        if let Some(m) = res.as_ref().and_then(|v| v.get("mods")) {
            if let Ok(sum) = serde_json::from_value::<ModsSummary>(m.clone()) {
                if let Some(ref mut st) = self.status {
                    st.mods = sum.clone();
                }
                self.mods_view.summary = sum;
            }
        }

        match tag {
            GuiTaskTag::Status => {
                if ok {
                    if let Some(v) = res {
                        if let Ok(mut st) = serde_json::from_value::<StatusData>(v) {
                            filter_stale_offer(&mut st);
                            self.mods_view.summary = st.mods.clone();
                            self.status = Some(st);
                            self.route(ctx);
                            return;
                        }
                    }
                }
                self.screen = Screen::Message(MessageState::simple(
                    "Something went wrong",
                    join_non_empty(&lines, "RETUBED could not read its own folder."),
                    vec![MsgBtn {
                        text: "Try again".into(),
                        primary: true,
                        action: MsgAction::Reload,
                    }],
                ));
            }
            GuiTaskTag::Quest => {
                if self.stopping {
                    self.reload(false, ctx);
                    return;
                }
                if ok {
                    let addons_empty = res
                        .as_ref()
                        .and_then(|v| v.get("addons"))
                        .and_then(Value::as_array)
                        .map(|a| a.is_empty())
                        .unwrap_or(false);
                    if self.dlc_arg == Some(true) && addons_empty {
                        self.after_addon = AfterAddon::StartBuild;
                        self.screen = Screen::Message(MessageState::simple(
                            "Pre-order DLC not found",
                            "Install it in the game first. It is on the panel left of the mirror in the Hub. Then try again.",
                            vec![
                                MsgBtn {
                                    text: "Continue without it".into(),
                                    primary: true,
                                    action: MsgAction::StartBuild,
                                },
                                MsgBtn {
                                    text: "Browse...".into(),
                                    primary: false,
                                    action: MsgAction::LookForAddons,
                                },
                                MsgBtn {
                                    text: "Cancel".into(),
                                    primary: false,
                                    action: MsgAction::Reload,
                                },
                            ],
                        ));
                        return;
                    }
                    self.start_build(ctx);
                    return;
                }
                let why = res
                    .as_ref()
                    .and_then(|v| v.get("why"))
                    .and_then(Value::as_str)
                    .unwrap_or("");
                let wrong_build = res
                    .as_ref()
                    .and_then(|v| v.get("wrong_build"))
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                let first = lines.first().map(String::as_str).unwrap_or("");
                let (headline, body) = if why == "headset" && first == "No headset found." {
                    (
                        "No headset found".to_string(),
                        "Connect your Quest with a USB cable, turn it on, and put it on. When it asks \"Allow USB debugging?\", choose Allow.\nDeveloper mode must be on. In the Meta Horizon app on your phone, go to Devices, your headset, Headset settings, Developer mode.".to_string(),
                    )
                } else if why == "headset" && lines.len() > 1 {
                    (
                        first.trim_end_matches('.').to_string(),
                        join_non_empty(&lines[1..], ""),
                    )
                } else if why == "game" {
                    (
                        "The game on your Quest is another version".to_string(),
                        join_non_empty(&lines, &fallback_err),
                    )
                } else {
                    (
                        "The game files were not copied".to_string(),
                        join_non_empty(&lines, &fallback_err),
                    )
                };
                let mut m = MessageState::simple(
                    headline,
                    body,
                    vec![
                        MsgBtn {
                            text: "Try again".into(),
                            primary: true,
                            action: MsgAction::Quest,
                        },
                        MsgBtn {
                            text: "From this PC...".into(),
                            primary: false,
                            action: MsgAction::Pick,
                        },
                        MsgBtn {
                            text: "Back".into(),
                            primary: false,
                            action: MsgAction::Reload,
                        },
                    ],
                );
                if why == "game" && wrong_build {
                    m.show_anyway_link = true;
                    m.anyway_target = Some(AnywayTarget::Quest);
                }
                self.screen = Screen::Message(m);
            }
            GuiTaskTag::VentureLook => {
                let parsed = res
                    .and_then(|v| serde_json::from_value::<VentureLookData>(v).ok())
                    .unwrap_or_default();
                if !parsed.ok {
                    self.screen = Screen::Message(MessageState::simple(
                        "Could not read Venture",
                        join_non_empty(&lines, &fallback_err),
                        vec![
                            MsgBtn { text: "Look again".into(), primary: true, action: MsgAction::VentureGuide },
                            MsgBtn { text: "From this PC...".into(), primary: false, action: MsgAction::Pick },
                            MsgBtn { text: "Back".into(), primary: false, action: MsgAction::Reload },
                        ],
                    ));
                    return;
                }
                if !parsed.installed {
                    self.screen = Screen::Message(MessageState::simple(
                        "Coming from Venture?",
                        "Venture is not on this PC.\n1. Install Venture and sign in with your Meta account.\n2. Install Hot Dogs, Horseshoes & Hand Grenades 2 in it. Start it once to have a save to bring.\n3. Press Look again.",
                        vec![
                            MsgBtn { text: "Look again".into(), primary: true, action: MsgAction::VentureGuide },
                            MsgBtn { text: "From this PC...".into(), primary: false, action: MsgAction::Pick },
                            MsgBtn { text: "Back".into(), primary: false, action: MsgAction::Reload },
                        ],
                    ));
                    return;
                }
                if !parsed.game {
                    self.screen = Screen::Message(MessageState::simple(
                        "The game is not in Venture yet",
                        "Venture is on this PC, but the game is not.\n1. Install Hot Dogs, Horseshoes & Hand Grenades 2 in Venture and let it finish downloading.\n2. Press Look again.\nIf Venture keeps its games in another folder, press From this PC... and choose it.",
                        vec![
                            MsgBtn { text: "Look again".into(), primary: true, action: MsgAction::VentureGuide },
                            MsgBtn { text: "From this PC...".into(), primary: false, action: MsgAction::Pick },
                            MsgBtn { text: "Back".into(), primary: false, action: MsgAction::Reload },
                        ],
                    ));
                    return;
                }
                self.chk_saves = !parsed.saves.is_empty();
                self.chk_dlc = !parsed.addons.is_empty()
                    && self
                        .dlc_arg
                        .unwrap_or_else(|| self.status.as_ref().map(|s| s.addons_on).unwrap_or(true));
                self.after_addon = AfterAddon::VentureGuide;
                self.screen = Screen::VentureSummary(VentureSummaryData {
                    saves_count: parsed.saves.len(),
                    has_pack: !parsed.addons.is_empty(),
                });
            }
            GuiTaskTag::Venture => {
                if ok {
                    self.start_build(ctx);
                } else {
                    self.screen = Screen::Message(MessageState::simple(
                        "The game was not found in Venture",
                        join_non_empty(&lines, &fallback_err),
                        vec![
                            MsgBtn { text: "From this PC...".into(), primary: true, action: MsgAction::Pick },
                            MsgBtn { text: "From my Quest".into(), primary: false, action: MsgAction::Quest },
                            MsgBtn { text: "Back".into(), primary: false, action: MsgAction::Reload },
                        ],
                    ));
                }
            }
            GuiTaskTag::Pick => {
                if ok {
                    self.start_build(ctx);
                } else {
                    self.screen = Screen::Message(MessageState::simple(
                        "The game files were not found",
                        join_non_empty(&lines, &fallback_err),
                        vec![
                            MsgBtn { text: "Choose another folder...".into(), primary: true, action: MsgAction::Pick },
                            MsgBtn { text: "From my Quest".into(), primary: false, action: MsgAction::Quest },
                            MsgBtn { text: "Back".into(), primary: false, action: MsgAction::Reload },
                        ],
                    ));
                }
            }
            GuiTaskTag::Build => {
                if self.stopping {
                    self.reload(false, ctx);
                    return;
                }
                if res.as_ref().and_then(|v| v.get("busy")).and_then(Value::as_bool).unwrap_or(false) {
                    self.screen = Screen::Message(MessageState::simple(
                        "Setup in progress",
                        join_non_empty(&lines, "RETUBED is already setting up the game in another window."),
                        vec![
                            MsgBtn { text: "Try again".into(), primary: true, action: MsgAction::StartBuild },
                            MsgBtn { text: "Close".into(), primary: false, action: MsgAction::CloseApp },
                        ],
                    ));
                    return;
                }
                if ok {
                    ctx.send_viewport_cmd(egui::ViewportCommand::RequestUserAttention(
                        egui::UserAttentionType::Informational,
                    ));
                    self.reload(false, ctx);
                    return;
                }
                let need_files = res
                    .as_ref()
                    .and_then(|v| v.get("need_files"))
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                if need_files {
                    let mut m = MessageState::simple(
                        "There is a problem with your game files",
                        join_non_empty(&lines, ""),
                        vec![
                            MsgBtn { text: "From my Quest".into(), primary: true, action: MsgAction::Quest },
                            MsgBtn { text: "From this PC...".into(), primary: false, action: MsgAction::Pick },
                            MsgBtn { text: "Back".into(), primary: false, action: MsgAction::Reload },
                        ],
                    );
                    let has_wb = res
                        .as_ref()
                        .and_then(|v| v.get("wrong_build"))
                        .map(|wb| !wb.is_null())
                        .unwrap_or(false);
                    if has_wb {
                        let apk = res.as_ref().and_then(|v| v.get("apk")).and_then(Value::as_str).unwrap_or("");
                        let cnt = res.as_ref().and_then(|v| v.get("content")).and_then(Value::as_str).unwrap_or("");
                        if !apk.is_empty() && !cnt.is_empty() {
                            self.any_files = Some((apk.into(), cnt.into()));
                        }
                        m.show_anyway_link = true;
                        m.anyway_target = Some(AnywayTarget::Build);
                    }
                    self.screen = Screen::Message(m);
                    return;
                }
                let log_path = res
                    .as_ref()
                    .and_then(|v| v.get("log"))
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string();
                let mut m = if self.any_build {
                    let first = lines.first().map(|s| format!("{s}\n")).unwrap_or_default();
                    MessageState::simple(
                        "The build stopped",
                        format!("{first}This RETUBED does not support this game version, and there is no support for it. Update the game, or wait for a RETUBED release for your version."),
                        vec![
                            MsgBtn { text: "Open the log".into(), primary: true, action: MsgAction::OpenFolder(MsgPath::BuildLog) },
                            MsgBtn { text: "Back".into(), primary: false, action: MsgAction::DisableAnyBuildReload },
                        ],
                    )
                } else {
                    MessageState::simple(
                        "The build stopped",
                        format!(
                            "{}\nTry again to continue where it stopped. If it stops at the same place, report it on the project page with the log.",
                            join_non_empty(&lines, &format!("The build stopped with code {code}."))
                        ),
                        vec![
                            MsgBtn { text: "Try again".into(), primary: true, action: MsgAction::StartBuild },
                            MsgBtn { text: "Open the log".into(), primary: false, action: MsgAction::OpenFolder(MsgPath::BuildLog) },
                            MsgBtn { text: "Back".into(), primary: false, action: MsgAction::Reload },
                        ],
                    )
                };
                m.log_path = log_path;
                self.screen = Screen::Message(m);
            }
            GuiTaskTag::Update => {
                if self.stopping {
                    self.reload(false, ctx);
                    return;
                }
                let staged = res
                    .as_ref()
                    .and_then(|v| v.get("staged"))
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                if ok && staged {
                    match apply_staged_update(&self.env) {
                        Ok(()) => {
                            if let Err(e) = relaunch_self(&self.env) {
                                self.screen = Screen::Message(MessageState::simple(
                                    "The update could not be put in place",
                                    e,
                                    vec![MsgBtn { text: "OK".into(), primary: true, action: MsgAction::Reload }],
                                ));
                            } else {
                                std::process::exit(0);
                            }
                        }
                        Err(why) => {
                            self.screen = Screen::Message(MessageState::simple(
                                "The update could not be put in place",
                                why,
                                vec![MsgBtn { text: "OK".into(), primary: true, action: MsgAction::Reload }],
                            ));
                        }
                    }
                    return;
                }
                if ok {
                    self.screen = Screen::Message(MessageState::simple(
                        "Nothing to update",
                        join_non_empty(&lines, "This is the newest version."),
                        vec![MsgBtn { text: "OK".into(), primary: true, action: MsgAction::Reload }],
                    ));
                } else {
                    self.screen = Screen::Message(MessageState::simple(
                        "The update did not work",
                        join_non_empty(&lines, &fallback_err),
                        vec![
                            MsgBtn { text: "Try again".into(), primary: true, action: MsgAction::UpdateRetry },
                            MsgBtn { text: "Back".into(), primary: false, action: MsgAction::Reload },
                        ],
                    ));
                }
            }
            GuiTaskTag::Check => {
                if !ok {
                    self.screen = Screen::Message(MessageState::simple(
                        "The release page could not be read",
                        join_non_empty(&lines, &fallback_err),
                        vec![MsgBtn { text: "OK".into(), primary: true, action: MsgAction::Route }],
                    ));
                    return;
                }
                let mut offer: Option<UpdateOffer> = res
                    .as_ref()
                    .and_then(|v| v.get("offer"))
                    .and_then(|o| serde_json::from_value(o.clone()).ok());
                if let (Some(ref off), Some(ref st)) = (&offer, &self.status) {
                    if !is_newer_version(&off.version, &st.release.version) {
                        offer = None;
                    }
                }
                let last_check = res
                    .as_ref()
                    .and_then(|v| v.get("last_check"))
                    .and_then(Value::as_f64)
                    .unwrap_or(0.0);
                if let Some(ref mut st) = self.status {
                    st.updates.offer = offer.clone();
                    st.updates.last_check = last_check;
                }
                if offer.is_none() {
                    let auto_on = self.status.as_ref().map(|s| s.updates.on).unwrap_or(false);
                    let body = format!(
                        "{}\n{}",
                        join_non_empty(&lines, "This is the newest version."),
                        format_last_checked(last_check, auto_on)
                    );
                    self.screen = Screen::Message(MessageState::simple(
                        "No newer version",
                        body,
                        vec![MsgBtn { text: "OK".into(), primary: true, action: MsgAction::Route }],
                    ));
                } else {
                    self.offer_shown = false;
                    self.route(ctx);
                }
            }
            GuiTaskTag::SetUpdates => {
                if let (Some(st), Some(on)) = (
                    self.status.as_mut(),
                    res.as_ref().and_then(|v| v.get("on")).and_then(Value::as_bool),
                ) {
                    st.updates.on = on;
                    st.updates.asked = true;
                    if !on {
                        st.updates.offer = None;
                    }
                }
            }
            GuiTaskTag::Addons | GuiTaskTag::AddonsFile => {
                if self.stopping {
                    self.reload(false, ctx);
                    return;
                }
                let is_setup = matches!(self.after_addon, AfterAddon::StartBuild | AfterAddon::VentureGuide)
                    || !self.status.as_ref().map(|s| s.built).unwrap_or(false);
                if tag == GuiTaskTag::AddonsFile && is_setup && ok {
                    match self.after_addon {
                        AfterAddon::StartBuild => self.start_build(ctx),
                        AfterAddon::VentureGuide => self.start_venture_guide(ctx),
                        AfterAddon::Reload => self.reload(false, ctx),
                    }
                    return;
                }
                let have = res
                    .as_ref()
                    .map(|v| result_lines(v, "have"))
                    .unwrap_or_default();
                let rebuild = res
                    .as_ref()
                    .and_then(|v| v.get("rebuild"))
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                if !ok {
                    let mut m = MessageState::simple(
                        "That did not work",
                        join_non_empty(&lines, &fallback_err),
                        vec![MsgBtn { text: "OK".into(), primary: true, action: MsgAction::Route }],
                    );
                    m.show_browse_dlc = true;
                    self.screen = Screen::Message(m);
                } else if rebuild && !have.is_empty() {
                    self.screen = Screen::Message(MessageState::simple(
                        "Pre-order DLC found",
                        "Adding it takes a few minutes. Your saves and settings stay.",
                        vec![
                            MsgBtn { text: "Add it now".into(), primary: true, action: MsgAction::StartBuild },
                            MsgBtn { text: "Later".into(), primary: false, action: MsgAction::Route },
                        ],
                    ));
                } else if !have.is_empty() {
                    self.screen = Screen::Message(MessageState::simple(
                        "Pre-order DLC already added",
                        "",
                        vec![MsgBtn { text: "OK".into(), primary: true, action: MsgAction::Route }],
                    ));
                } else {
                    let mut m = MessageState::simple(
                        "Pre-order DLC not found",
                        format!(
                            "{}\nIf you own it, install it on your Quest or in Venture, connect the Quest, and look again. Or browse for {PREORDER_FILE_NAME}.",
                            join_non_empty(&lines, "")
                        ),
                        vec![
                            MsgBtn { text: "Look again".into(), primary: true, action: MsgAction::LookForAddons },
                            MsgBtn { text: "Back".into(), primary: false, action: MsgAction::Route },
                        ],
                    );
                    m.show_browse_dlc = true;
                    self.screen = Screen::Message(m);
                }
            }
            GuiTaskTag::Logs => {
                if !ok {
                    self.screen = Screen::Message(MessageState::simple(
                        "The logs were not zipped",
                        join_non_empty(&lines, &fallback_err),
                        vec![MsgBtn { text: "OK".into(), primary: true, action: MsgAction::Options }],
                    ));
                    return;
                }
                let made = res.as_ref().and_then(|v| v.get("path")).and_then(Value::as_str).unwrap_or("").to_string();
                let size_mb = res.as_ref().and_then(|v| v.get("size")).and_then(Value::as_f64).unwrap_or(0.0) / 1e6;
                let kept = res.as_ref().and_then(|v| v.get("sessions")).and_then(Value::as_i64).unwrap_or(0);
                let found = res.as_ref().and_then(|v| v.get("found")).and_then(Value::as_i64).unwrap_or(0);
                let dropped = res.as_ref().and_then(|v| v.get("dropped")).and_then(Value::as_i64).unwrap_or(0);
                let limit_mb = res.as_ref().and_then(|v| v.get("limit_mb")).and_then(Value::as_i64).unwrap_or(20);
                let trimmed = res.as_ref().and_then(|v| v.get("trimmed")).and_then(Value::as_bool).unwrap_or(false);
                let mut body = format!("{made}, {size_mb:.1} MB\n");
                if found == 0 {
                    body.push_str("No play sessions yet.");
                } else if kept == 1 {
                    body.push_str("Logs of your last play session, the latest setup, and your VR app.");
                } else {
                    body.push_str(&format!("Logs of your last {kept} play sessions, the latest setup, and your VR app."));
                }
                if trimmed {
                    body.push_str("\nA debug log was too large, so only its start, its end, and its important lines are in the zip.");
                }
                if dropped > 0 {
                    body.push_str(&format!("\nOnly the newest {kept} of {found} sessions fit under {limit_mb} MB. The older {dropped} were left out."));
                }
                let mut m = MessageState::simple(
                    "Your logs are zipped",
                    body,
                    vec![
                        MsgBtn { text: "Show in folder".into(), primary: true, action: MsgAction::ShowInFolder },
                        MsgBtn { text: "OK".into(), primary: false, action: MsgAction::Options },
                    ],
                );
                m.zip_path = made;
                self.screen = Screen::Message(m);
            }
            GuiTaskTag::WhatDropped => {
                let files = self.mods_install_after.take().unwrap_or_default();
                let entries: Vec<DroppedKindEntry> = res
                    .as_ref()
                    .and_then(|v| v.get("files"))
                    .and_then(|f| serde_json::from_value(f.clone()).ok())
                    .unwrap_or_default();
                if entries.len() != files.len() {
                    if files.len() == 1
                        && files[0]
                            .extension()
                            .map(|e| e.eq_ignore_ascii_case("zip"))
                            .unwrap_or(false)
                    {
                        self.start_update(Some(files[0].to_string_lossy().into_owned()), ctx);
                    } else {
                        self.route(ctx);
                    }
                    return;
                }
                if files.len() == 1 && entries[0].kind == "release" {
                    self.start_update(Some(files[0].to_string_lossy().into_owned()), ctx);
                    return;
                }
                let texts: Vec<String> = entries.iter().map(|e| e.text.clone()).collect();
                if entries.iter().all(|e| e.kind == "bepinex" || e.kind == "quest") {
                    let mut m = MessageState::simple(
                        if files.len() == 1 {
                            "This is a mod, not a RETUBED update"
                        } else {
                            "These are mods"
                        },
                        join_non_empty(&texts, ""),
                        vec![
                            MsgBtn { text: "Install on the Mods page".into(), primary: true, action: MsgAction::ModsInstallAfter },
                            MsgBtn { text: "Cancel".into(), primary: false, action: MsgAction::Route },
                        ],
                    );
                    m.pending_mod_paths = files;
                    self.screen = Screen::Message(m);
                } else {
                    self.screen = Screen::Message(MessageState::simple(
                        "That is not a RETUBED update",
                        format!("{}\nDrop a RETUBED release zip here to update. Mods go on the Mods page.", join_non_empty(&texts, "")),
                        vec![
                            MsgBtn { text: "OK".into(), primary: true, action: MsgAction::Route },
                            MsgBtn { text: "Mods".into(), primary: false, action: MsgAction::ModsPage },
                        ],
                    ));
                }
            }
            GuiTaskTag::ModsList
            | GuiTaskTag::ModsToggle
            | GuiTaskTag::ModsMove
            | GuiTaskTag::ModsOption
            | GuiTaskTag::ModsConsole
            | GuiTaskTag::ModsUninstall
            | GuiTaskTag::ModsUndo => {
                let items: Option<Vec<ModItem>> = res
                    .as_ref()
                    .and_then(|v| v.get("items"))
                    .and_then(|x| serde_json::from_value(x.clone()).ok());
                let sel = self.mods_select_after.take();
                self.mods_view.apply_response(None, items, sel.as_deref());
                self.mods_view.busy = false;
                if let Some((msg, sum)) = self.mods_status_after.take() {
                    self.mods_view.say(&msg, sum);
                } else if ok {
                    if tag == GuiTaskTag::ModsUndo {
                        self.mods_view.say(&join_non_empty(&lines, ""), None);
                    } else if tag != GuiTaskTag::ModsList {
                        self.mods_view.say("", None);
                    } else {
                        self.mods_view.say("", None);
                    }
                } else {
                    self.mods_view.say(&join_non_empty(&lines, &fallback_err), None);
                }
                if self.screen != Screen::Mods {
                    self.screen = Screen::Mods;
                }
                if let Some(install) = self.mods_install_after.take() {
                    self.start_mods_install(install, ctx);
                }
            }
            GuiTaskTag::ModsSwitch => {
                if self.stopping {
                    self.open_mods_page(None, ctx);
                    return;
                }
                let items: Option<Vec<ModItem>> = res
                    .as_ref()
                    .and_then(|v| v.get("items"))
                    .and_then(|x| serde_json::from_value(x.clone()).ok());
                self.mods_view.apply_response(None, items, None);
                self.mods_view.busy = false;
                if !ok {
                    self.screen = Screen::Message(MessageState::simple(
                        "Mods were not turned on",
                        join_non_empty(&lines, &fallback_err),
                        vec![MsgBtn { text: "OK".into(), primary: true, action: MsgAction::ModsPage }],
                    ));
                } else {
                    self.mods_view.say("", None);
                    self.screen = Screen::Mods;
                }
            }
            GuiTaskTag::ModsInstall => {
                if self.stopping {
                    self.open_mods_page(None, ctx);
                    return;
                }
                let items: Option<Vec<ModItem>> = res
                    .as_ref()
                    .and_then(|v| v.get("items"))
                    .and_then(|x| serde_json::from_value(x.clone()).ok());
                let ids = res.as_ref().map(|v| result_lines(v, "installed")).unwrap_or_default();
                let first = ids.first().map(String::as_str);
                self.mods_view.apply_response(None, items, first);
                let refused = res.as_ref().and_then(|v| v.get("refused")).and_then(Value::as_i64).unwrap_or(0);
                let summary = if lines.len() > 1 {
                    let names: Vec<String> = ids
                        .iter()
                        .filter_map(|id| self.mods_view.find(id).map(|m| m.name.clone()))
                        .collect();
                    let mut done = if names.is_empty() {
                        "Nothing was installed.".to_string()
                    } else if names.len() <= 3 {
                        format!("Installed {}.", names.join(", "))
                    } else {
                        format!("Installed {} mods.", names.len())
                    };
                    if refused == 1 {
                        done.push_str(" 1 file was not installed. Point here for why.");
                    } else if refused > 1 {
                        done.push_str(&format!(" {refused} files were not installed. Point here for why."));
                    }
                    Some(done)
                } else {
                    None
                };
                let joined = join_non_empty(&lines, "");
                self.mods_view.say(&joined, summary);
                self.mods_view.busy = false;
                if ok {
                    self.screen = Screen::Mods;
                } else {
                    self.screen = Screen::Message(MessageState::simple(
                        if ids.is_empty() { "Nothing was installed" } else { "Not everything was installed" },
                        join_non_empty(&lines, &fallback_err),
                        vec![MsgBtn { text: "OK".into(), primary: true, action: MsgAction::ModsPage }],
                    ));
                }
            }
            GuiTaskTag::ModsUpdate => {
                if self.stopping {
                    self.open_mods_page(None, ctx);
                    return;
                }
                let items: Option<Vec<ModItem>> = res
                    .as_ref()
                    .and_then(|v| v.get("items"))
                    .and_then(|x| serde_json::from_value(x.clone()).ok());
                self.mods_view.apply_response(None, items, None);
                self.mods_view.say(&join_non_empty(&lines, ""), None);
                self.mods_view.busy = false;
                self.screen = Screen::Mods;
            }
            GuiTaskTag::ModsAutoUpdate => {
                let done = res.as_ref().map(|v| result_lines(v, "updated")).unwrap_or_default();
                if !done.is_empty() {
                    let names = if done.len() <= 2 {
                        done.join(" and ")
                    } else {
                        format!("{}, and {}", done[..done.len() - 1].join(", "), done[done.len() - 1])
                    };
                    self.notes.push(format!("Updated {names}."));
                }
                self.reload(false, ctx);
            }
            GuiTaskTag::ModsAutoSet => {}
            GuiTaskTag::ModsPrepare => {
                let play_next = self.mods_prepare_then_play;
                self.mods_prepare_then_play = false;
                if self.stopping {
                    self.reload(false, ctx);
                    return;
                }
                if ok {
                    if play_next {
                        self.launch_play_now(ctx);
                    } else {
                        self.open_mods_page(None, ctx);
                    }
                    return;
                }
                self.screen = Screen::Message(MessageState::simple(
                    "Some Quest mods will not load",
                    join_non_empty(&lines, &fallback_err),
                    vec![
                        MsgBtn { text: "Play anyway".into(), primary: true, action: MsgAction::PlayAfterPrepare },
                        MsgBtn { text: "Mods".into(), primary: false, action: MsgAction::ModsPage },
                        MsgBtn { text: "Back".into(), primary: false, action: MsgAction::Reload },
                    ],
                ));
            }
            GuiTaskTag::ModsSettingsLoad => {
                self.mods_view.busy = false;
                let parsed = res
                    .as_ref()
                    .and_then(|v| v.get("settings"))
                    .and_then(|s| serde_json::from_value::<ModSettingsData>(s.clone()).ok());
                if let (true, Some(data)) = (ok, parsed) {
                    self.mod_settings = Some(ModSettingsState::from_data(data));
                    self.screen = Screen::ModSettings;
                } else {
                    self.mods_view.say(&join_non_empty(&lines, &fallback_err), None);
                    self.screen = Screen::Mods;
                }
            }
            GuiTaskTag::ModsSettingsSave => {
                if ok && res.as_ref().and_then(|v| v.get("items")).is_some() {
                    let items: Option<Vec<ModItem>> = res
                        .as_ref()
                        .and_then(|v| v.get("items"))
                        .and_then(|x| serde_json::from_value(x.clone()).ok());
                    let id = res.as_ref().and_then(|v| v.get("id")).and_then(Value::as_str);
                    self.mods_view.apply_response(None, items, id);
                    self.mods_view.say(&join_non_empty(&lines, ""), None);
                    self.mods_view.busy = false;
                    self.mod_settings = None;
                    self.screen = Screen::Mods;
                } else if let Some(ref mut ms) = self.mod_settings {
                    ms.busy = false;
                    ms.status = join_non_empty(&lines, &fallback_err);
                    ms.status_problem = true;
                }
            }
        }
    }

    fn drain_play(&mut self, ctx: &egui::Context) {
        let mut finish = None;
        let mut retry = None;
        if let Some(ref rx) = self.play_rx {
            while let Ok(ev) = rx.try_recv() {
                match ev {
                    PlayEvent::Retry { attempt, max } => retry = Some((attempt, max)),
                    PlayEvent::Finished {
                        code,
                        stderr,
                        elapsed_secs,
                    } => {
                        finish = Some((code, stderr, elapsed_secs));
                        break;
                    }
                }
            }
        }
        if let Some(r) = retry {
            if let Screen::Playing { ref mut retry, .. } = self.screen {
                *retry = Some(r);
            }
        }
        if let Some((code, stderr, elapsed)) = finish {
            self.play_rx = None;
            let was_debug = self.debug_play;
            let was_safe = self.play_safe_graphics;
            self.debug_play = false;
            self.play_safe_graphics = false;
            self.settings_view.reload(&self.env);
            let custom_gfx = self.settings_view.doc.settings.has_custom_graphics_or_display()
                || self.settings_view.doc.corrupt_error.is_some();
            if was_debug {
                let dir = self.env.data.join("logs").join("debug");
                let newest = newest_debug_log(&dir);
                let first_err = stderr.lines().next().unwrap_or("").trim().to_string();
                self.screen = Screen::DebugDone {
                    code,
                    dir,
                    newest,
                    first_err,
                };
            } else if code != 0 && !stderr.is_empty() {
                let mut btns = vec![MsgBtn {
                    text: "OK".into(),
                    primary: true,
                    action: MsgAction::Reload,
                }];
                if custom_gfx && !was_safe {
                    btns.insert(
                        0,
                        MsgBtn {
                            text: "Play (Safe Graphics)".into(),
                            primary: true,
                            action: MsgAction::PlaySafeGraphics,
                        },
                    );
                    btns[1].primary = false;
                    btns.insert(
                        1,
                        MsgBtn {
                            text: "Graphics settings".into(),
                            primary: false,
                            action: MsgAction::OpenSettings,
                        },
                    );
                }
                self.screen = Screen::Message(MessageState::simple(
                    if elapsed < 60.0 {
                        "The game did not start"
                    } else {
                        "The game stopped"
                    },
                    stderr,
                    btns,
                ));
            } else if code != 0 && elapsed < 60.0 && code != 22610 && custom_gfx && !was_safe {
                let summary = self.settings_view.doc.settings.graphics_summary();
                self.screen = Screen::Message(MessageState::simple(
                    "The game closed unexpectedly",
                    format!(
                        "Custom graphics settings are active ({summary}), which may have exceeded GPU memory or display support. Try Safe Graphics or reset to Quest defaults — your saves will not be touched."
                    ),
                    vec![
                        MsgBtn {
                            text: "Play (Safe Graphics)".into(),
                            primary: true,
                            action: MsgAction::PlaySafeGraphics,
                        },
                        MsgBtn {
                            text: "Reset graphics".into(),
                            primary: false,
                            action: MsgAction::ResetGraphicsAndReload,
                        },
                        MsgBtn {
                            text: "Graphics settings".into(),
                            primary: false,
                            action: MsgAction::OpenSettings,
                        },
                        MsgBtn {
                            text: "OK".into(),
                            primary: false,
                            action: MsgAction::Reload,
                        },
                    ],
                ));
            } else {
                self.reload(false, ctx);
            }
        }
    }

    fn handle_mods_action(&mut self, act: ModsAction, ctx: &egui::Context) {
        match act {
            ModsAction::SwitchMaster(on) => {
                if !on {
                    self.mods_view.busy = true;
                    self.run_gui(GuiTaskTag::ModsToggle, vec!["mods".into(), "off".into()], false, ctx);
                } else {
                    self.start_work(
                        WorkKind::ModsOn,
                        "Turning mods on",
                        "BepInEx is downloaded once. It is under 1 MB.",
                        None,
                    );
                    self.run_gui(GuiTaskTag::ModsSwitch, vec!["mods".into(), "on".into()], false, ctx);
                }
            }
            ModsAction::ToggleConsole(on) => {
                self.mods_view.busy = true;
                self.run_gui(
                    GuiTaskTag::ModsConsole,
                    vec!["mods".into(), "console".into(), if on { "on" } else { "off" }.into()],
                    false,
                    ctx,
                );
            }
            ModsAction::ToggleMod { id, on } => {
                if !on {
                    if let Some(it) = self.mods_view.find(&id).cloned() {
                        if it.enabled && !it.needed_by.is_empty() {
                            let mut m = MessageState::simple(
                                format!("Turn off {}?", it.name),
                                it.needed_text(),
                                vec![
                                    MsgBtn { text: "Turn off".into(), primary: true, action: MsgAction::ConfirmTurnOff },
                                    MsgBtn { text: "Cancel".into(), primary: false, action: MsgAction::ModsPage },
                                ],
                            );
                            m.toggle_off_id = it.id;
                            self.screen = Screen::Message(m);
                            return;
                        }
                    }
                }
                self.mods_view.busy = true;
                self.mods_select_after = Some(id.clone());
                self.run_gui(
                    GuiTaskTag::ModsToggle,
                    vec!["mods".into(), if on { "enable" } else { "disable" }.into(), id],
                    false,
                    ctx,
                );
            }
            ModsAction::MoveMod { id, dir } => {
                self.mods_view.busy = true;
                self.mods_select_after = Some(id.clone());
                self.run_gui(
                    GuiTaskTag::ModsMove,
                    vec!["mods".into(), "move".into(), id, dir.into()],
                    false,
                    ctx,
                );
            }
            ModsAction::ToggleOption { id, option, on } => {
                self.mods_view.busy = true;
                self.mods_select_after = Some(id.clone());
                self.run_gui(
                    GuiTaskTag::ModsOption,
                    vec!["mods".into(), "option".into(), id, option, if on { "on" } else { "off" }.into()],
                    false,
                    ctx,
                );
            }
            ModsAction::InstallFiles(files) => {
                if !files.is_empty() {
                    self.start_mods_install(files, ctx);
                }
            }
            ModsAction::RequestUninstall(id) => {
                if let Some(it) = self.mods_view.find(&id).cloned() {
                    let mut parts = Vec::new();
                    if !it.shares.is_empty() {
                        let total = it.share_count.max(it.shares.len());
                        if total == 1 {
                            parts.push(format!("{} shares its file and is uninstalled too.", it.shares_text()));
                        } else {
                            parts.push(format!("{} share its file and are uninstalled too.", it.shares_text()));
                        }
                    }
                    if !it.needed_by.is_empty() {
                        parts.push(it.needed_text());
                    }
                    let mut m = MessageState::simple(
                        format!("Uninstall {}?", it.name),
                        parts.join(" "),
                        vec![
                            MsgBtn { text: "Uninstall".into(), primary: true, action: MsgAction::ConfirmUninstall },
                            MsgBtn { text: "Cancel".into(), primary: false, action: MsgAction::ModsPage },
                        ],
                    );
                    m.uninstall_id = it.id;
                    m.show_keep_settings = it.kind == "bepinex" && it.has_settings;
                    self.chk_keep_settings = true;
                    self.screen = Screen::Message(m);
                }
            }
            ModsAction::OpenFolder => {
                let dir = self
                    .status
                    .as_ref()
                    .map(|s| PathBuf::from(&s.mods.root))
                    .filter(|p| !p.as_os_str().is_empty())
                    .unwrap_or_else(|| self.env.data.join("mods"));
                let _ = std::fs::create_dir_all(&dir);
                open_path(&dir);
            }
            ModsAction::OpenSettings(id) => {
                self.mods_view.busy = true;
                self.mods_view.say("Loading...", None);
                self.run_gui(
                    GuiTaskTag::ModsSettingsLoad,
                    vec!["mods".into(), "settings".into(), id],
                    false,
                    ctx,
                );
            }
            ModsAction::UpdateMod(id) => {
                self.start_work(WorkKind::ModsUpdate, "Updating a mod", "", None);
                self.run_gui(
                    GuiTaskTag::ModsUpdate,
                    vec!["mods".into(), "update".into(), id],
                    false,
                    ctx,
                );
            }
            ModsAction::UpdateAll => {
                self.start_work(WorkKind::ModsUpdate, "Updating mods", "", None);
                self.run_gui(
                    GuiTaskTag::ModsUpdate,
                    vec!["mods".into(), "update".into(), "all".into()],
                    false,
                    ctx,
                );
            }
            ModsAction::UndoUpdate(id) => {
                self.mods_view.busy = true;
                self.mods_select_after = Some(id.clone());
                self.run_gui(
                    GuiTaskTag::ModsUndo,
                    vec!["mods".into(), "undo".into(), id],
                    false,
                    ctx,
                );
            }
            ModsAction::Back => {
                self.route(ctx);
            }
            ModsAction::SaveSettings { id, changes } => {
                let payload = serde_json::to_string(&changes).unwrap_or_else(|_| "[]".into());
                let blob = BASE64.encode(payload.as_bytes());
                let arg = if blob.len() > 16_000 {
                    let file = self.env.data.join("mods").join("settings_changes.tmp");
                    if let Some(parent) = file.parent() {
                        let _ = std::fs::create_dir_all(parent);
                    }
                    if let Err(e) = std::fs::write(&file, &blob) {
                        if let Some(ref mut ms) = self.mod_settings {
                            ms.status = e.to_string();
                            ms.status_problem = true;
                        }
                        return;
                    }
                    format!("@{}", file.display())
                } else {
                    blob
                };
                if let Some(ref mut ms) = self.mod_settings {
                    ms.busy = true;
                }
                self.run_gui(
                    GuiTaskTag::ModsSettingsSave,
                    vec!["mods".into(), "settings".into(), id, arg],
                    false,
                    ctx,
                );
            }
            ModsAction::CancelSettings => {
                self.mod_settings = None;
                self.mods_view.say("", None);
                self.screen = Screen::Mods;
            }
        }
    }

    fn handle_msg_action(&mut self, action: MsgAction, ctx: &egui::Context) {
        let msg = if let Screen::Message(ref m) = self.screen {
            Some(m.clone())
        } else {
            None
        };
        match action {
            MsgAction::Reload => self.reload(false, ctx),
            MsgAction::Route => self.route(ctx),
            MsgAction::Quest => self.start_quest(ctx),
            MsgAction::VentureGuide => self.start_venture_guide(ctx),
            MsgAction::Pick => self.pick_game_folder(ctx),
            MsgAction::StartBuild => self.start_build(ctx),
            MsgAction::Options => self.screen = Screen::Options,
            MsgAction::LookForAddons => self.look_for_addons(ctx),
            MsgAction::OpenFolder(which) => {
                if let Some(m) = msg {
                    match which {
                        MsgPath::LongFolder => open_path(Path::new(&m.path_folder)),
                        MsgPath::BuildLog => open_path(Path::new(&m.log_path)),
                    }
                }
            }
            MsgAction::ShowInFolder => {
                if let Some(m) = msg {
                    show_in_folder(Path::new(&m.zip_path));
                }
            }
            MsgAction::ModsPage => self.open_mods_page(None, ctx),
            MsgAction::ModsInstallAfter => {
                let paths = msg.map(|m| m.pending_mod_paths).unwrap_or_default();
                self.open_mods_page(Some(paths), ctx);
            }
            MsgAction::ConfirmUninstall => {
                if let Some(m) = msg {
                    let mut args = vec!["mods".into(), "uninstall".into(), m.uninstall_id];
                    if m.show_keep_settings && !self.chk_keep_settings {
                        args.push("--drop-settings".into());
                    }
                    self.screen = Screen::Looking {
                        headline: "Uninstalling mod".into(),
                    };
                    self.run_gui(GuiTaskTag::ModsUninstall, args, false, ctx);
                }
            }
            MsgAction::ConfirmTurnOff => {
                if let Some(m) = msg {
                    self.mods_view.busy = true;
                    self.mods_select_after = Some(m.toggle_off_id.clone());
                    self.screen = Screen::Mods;
                    self.run_gui(
                        GuiTaskTag::ModsToggle,
                        vec!["mods".into(), "disable".into(), m.toggle_off_id],
                        false,
                        ctx,
                    );
                }
            }
            MsgAction::PlayAfterPrepare => self.launch_play_now(ctx),
            MsgAction::OpenSettings => {
                self.settings_view.open(&self.env);
                self.screen = Screen::Settings;
            }
            MsgAction::ResetGraphicsAndReload => {
                let _ = self.settings_view.doc.reset_safe_recovery_and_save();
                self.reload(false, ctx);
            }
            MsgAction::PlaySafeGraphics => {
                self.play_desktop = false;
                self.play_safe_graphics = true;
                self.play_chosen(false, ctx);
            }
            MsgAction::CloseApp => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
            MsgAction::UpdateRetry => self.start_update(self.last_update_zip.clone(), ctx),
            MsgAction::DisableAnyBuildReload => {
                self.any_build = false;
                self.reload(false, ctx);
            }
        }
    }

    fn handle_file_drops(&mut self, ctx: &egui::Context) {
        let dropped: Vec<PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .map(|df| df.path().to_path_buf())
                .collect()
        });
        if dropped.is_empty() {
            return;
        }
        if self.screen == Screen::CustomBuild {
            self.custom.handle_dropped_paths(&dropped);
            self.refresh_custom_preflight();
            return;
        }
        if self.gui_task.is_some() || self.play_rx.is_some() {
            return;
        }
        if self.screen == Screen::Mods {
            self.start_mods_install(dropped, ctx);
            return;
        }
        if !matches!(
            self.screen,
            Screen::Welcome { .. } | Screen::Stale | Screen::Ready | Screen::Message(_)
        ) {
            return;
        }
        if dropped.iter().any(|p| is_mod_candidate(p)) {
            self.what_dropped(dropped, ctx);
            return;
        }
        let mut pack: Option<PathBuf> = None;
        let mut rest = Vec::new();
        for p in dropped {
            if is_addon_file(&p) {
                pack = Some(p);
            } else {
                rest.push(p);
            }
        }
        if let Some(p) = pack {
            if rest.is_empty() {
                self.pick_addon(p, ctx);
                return;
            }
        }
        if self.screen == Screen::Ready {
            return;
        }
        self.remember_checks();
        self.pick_paths(rest, ctx);
    }

    fn handle_close(&mut self, ctx: &egui::Context) {
        let wants_close = ctx.input(|i| i.viewport().close_requested());
        if wants_close {
            let busy_launcher = self.gui_task.is_some()
                && matches!(self.screen, Screen::Working { kind: WorkKind::Build | WorkKind::Copy | WorkKind::Update, .. });
            let busy_custom = self.screen == Screen::CustomBuild
                && self.custom.page == Page::Building
                && self.custom_rx.is_some();
            if busy_launcher || busy_custom {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                self.close_confirm_open = true;
            }
        }
    }

    // ----------------------------------------------------------------------- Custom Rust Build

    fn refresh_custom_preflight(&mut self) {
        let check_dir = if self.custom.work_dir.trim().is_empty() {
            self.env.data.clone()
        } else {
            PathBuf::from(self.custom.work_dir.trim())
        };
        let apk = (!self.custom.apk_path.trim().is_empty())
            .then(|| PathBuf::from(self.custom.apk_path.trim()));
        let root = (!self.custom.port_root_path.trim().is_empty())
            .then(|| PathBuf::from(self.custom.port_root_path.trim()));
        let report = run_preflight(&check_dir, apk.as_deref(), root.as_deref());
        self.custom.apply_preflight(report);
    }

    fn start_custom_build(&mut self, ctx: &egui::Context) {
        if !self.custom.can_build() || self.custom_rx.is_some() {
            return;
        }
        self.refresh_custom_preflight();
        let config = self.custom.build_config();
        let beside = self
            .custom
            .preflight
            .as_ref()
            .map(|p| p.content_beside_ok)
            .unwrap_or(false)
            && config.content_beside != "no";
        self.custom.reset_for_build(beside);
        self.custom_started = Some(Instant::now());

        let (tx, rx) = mpsc::channel();
        let cancel = CancelToken::new();
        let wc = cancel.clone();
        let repaint = ctx.clone();
        let emitted_fail = Arc::new(AtomicBool::new(false));
        let sf = Arc::clone(&emitted_fail);
        let sink: ProgressSink = Arc::new(move |ev| {
            if matches!(ev, ProgressEvent::StageFailed { .. }) {
                sf.store(true, Ordering::SeqCst);
            }
            let _ = tx.send(ev);
            repaint.request_repaint();
        });
        let err_sink = sink.clone();
        thread::spawn(move || {
            let lock = match LockGuard::acquire(&config.work) {
                Ok(g) => g,
                Err(e) => {
                    err_sink(ProgressEvent::StageFailed {
                        stage: "verify".into(),
                        error: e.to_string(),
                    });
                    return;
                }
            };
            let res = run_convert(config, Some(&sink), Some(&wc));
            drop(lock);
            if let Err(e) = res {
                if !emitted_fail.load(Ordering::SeqCst) {
                    err_sink(ProgressEvent::StageFailed {
                        stage: "verify".into(),
                        error: e.to_string(),
                    });
                }
            }
        });
        self.custom_rx = Some(rx);
        self.custom_cancel = Some(cancel);
    }

    fn drain_custom(&mut self) {
        let mut disconnected = false;
        if let Some(ref rx) = self.custom_rx {
            loop {
                match rx.try_recv() {
                    Ok(ev) => self.custom.apply_event(ev),
                    Err(mpsc::TryRecvError::Empty) => break,
                    Err(mpsc::TryRecvError::Disconnected) => {
                        disconnected = true;
                        break;
                    }
                }
            }
        }
        if disconnected {
            self.custom_rx = None;
            self.custom_cancel = None;
            self.custom_started = None;
            if self.custom.page == Page::Building {
                self.custom.page = Page::Error;
                self.custom.error_message = Some("Build worker exited unexpectedly.".into());
            }
        }
    }

    // ----------------------------------------------------------------------- Rendering

    fn render_main_header(&self, ui: &mut egui::Ui) {
        ui.label(
            RichText::new("RETUBED")
                .font(theme::font_semibold(26.0))
                .color(theme::INK),
        );
        ui.add_space(8.0);
    }

    fn render_footer(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let can_nav = self.can_footer_nav();
        let (line, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), egui::Sense::hover());
        ui.painter()
            .line_segment([line.left_center(), line.right_center()], Stroke::new(1.0, theme::LINE));
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 20.0;
            if theme::link_button(ui, "Saves", 13.0, theme::DIM, can_nav).clicked() && can_nav {
                self.saves_view.open(&self.env, &ctx);
                self.screen = Screen::Saves;
            }
            if theme::link_button(ui, "Graphics", 13.0, theme::DIM, can_nav).clicked() && can_nav {
                self.settings_view.open(&self.env);
                self.screen = Screen::Settings;
            }
            if theme::link_button(ui, "Options", 13.0, theme::DIM, can_nav).clicked() && can_nav {
                self.screen = Screen::Options;
            }
            if theme::link_button(ui, "Mods", 13.0, theme::DIM, can_nav).clicked() && can_nav {
                self.open_mods_page(None, &ctx);
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let c = if self.details_open { theme::INK } else { theme::DIM };
                if theme::link_button(ui, "Details", 13.0, c, true).clicked() {
                    self.details_open = !self.details_open;
                }
                let (r, _) = ui.allocate_exact_size(Vec2::new(14.0, 14.0), egui::Sense::hover());
                for (i, w) in [10.0f32, 10.0, 6.0].iter().enumerate() {
                    let y = r.top() + 3.0 + 4.0 * i as f32;
                    ui.painter().line_segment(
                        [egui::pos2(r.left() + 2.0, y), egui::pos2(r.left() + 2.0 + w, y)],
                        Stroke::new(1.4, c),
                    );
                }
            });
        });
    }

    fn logs_dir(&self) -> PathBuf {
        self.status
            .as_ref()
            .map(|s| PathBuf::from(&s.logs))
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or_else(|| self.env.data.join("logs"))
    }

    fn render_details_drawer(&self, ui: &mut egui::Ui) {
        if !self.details_open {
            return;
        }
        let ctx = ui.ctx().clone();
        let open = egui::emath::easing::cubic_out(theme::appear_t(
            &ctx,
            egui::Id::new("details_drawer"),
            theme::motion(0.24),
        ));
        ui.multiply_opacity(open);
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 14.0;
                if theme::link_button(ui, "Open folder", 12.0, theme::SOFT, true).clicked() {
                    let dir = self.logs_dir();
                    let _ = std::fs::create_dir_all(&dir);
                    open_path(&dir);
                }
                if theme::link_button(ui, "Copy", 12.0, theme::SOFT, !self.logs.is_empty()).clicked() {
                    ctx.copy_text(self.logs.iter().cloned().collect::<Vec<_>>().join("\n"));
                }
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    let path = self.logs_dir().display().to_string();
                    ui.add(
                        egui::Label::new(
                            RichText::new(format!("Log · {path}"))
                                .font(theme::font_regular(12.0))
                                .color(theme::DIM),
                        )
                        .truncate(),
                    )
                    .on_hover_text(path);
                });
            });
        });
        ui.add_space(4.0);
        Frame::new()
            .fill(theme::LIST_BG)
            .corner_radius(CornerRadius::same(theme::RADIUS))
            .inner_margin(Margin::symmetric(10, 8))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.set_height((theme::LOG_H - 72.0) * open);
                ScrollArea::vertical()
                    .id_salt("details_log_scroll")
                    .stick_to_bottom(true)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let mut job = egui::text::LayoutJob::default();
                        if self.logs.is_empty() {
                            log_section(&mut job, "No activity yet.", theme::DIM);
                        }
                        for (i, line) in self.logs.iter().enumerate() {
                            if i > 0 {
                                log_section(&mut job, "\n", theme::DIM);
                            }
                            log_line_job(&mut job, line);
                        }
                        ui.add(egui::Label::new(job).selectable(true).extend());
                    });
            });
    }

    fn headline(ui: &mut egui::Ui, text: &str) {
        ui.label(RichText::new(text).font(theme::font_semibold(20.0)).color(theme::INK));
    }

    fn body(ui: &mut egui::Ui, text: &str) {
        if !text.is_empty() {
            ui.label(RichText::new(text).font(theme::font_regular(13.0)).color(theme::SOFT));
        }
    }

    fn screen_key(&self) -> &'static str {
        match self.screen {
            Screen::Loading => "loading",
            Screen::Welcome { .. } => "welcome",
            Screen::VentureSummary(_) => "venture",
            Screen::Offer => "offer",
            Screen::Stale => "stale",
            Screen::Ready => "ready",
            Screen::Working { .. } => "working",
            Screen::Looking { .. } => "looking",
            Screen::Playing { .. } => "playing",
            Screen::DebugDone { .. } => "debugdone",
            Screen::Options => "options",
            Screen::Message(_) => "message",
            Screen::Saves => "saves",
            Screen::Mods => "mods",
            Screen::ModSettings => "modsettings",
            Screen::Settings => "settings",
            Screen::CustomBuild => "custom",
        }
    }

    fn render_screen(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let screen = self.screen.clone();
        let key = match &screen {
            Screen::Message(m) => format!("message:{}", m.headline),
            Screen::Working { headline, .. } => format!("working:{headline}"),
            _ => self.screen_key().to_string(),
        };

        let is_options = screen == Screen::Options;
        if !is_options {
            self.render_main_header(ui);
        }
        let top = ui.cursor().min.y;
        theme::page_enter(ui, &key);

        match screen {
            Screen::Loading => {
                ui.horizontal(|ui| {
                    theme::spinner(ui, 16.0);
                    ui.label(RichText::new("Loading").font(theme::font_regular(13.5)).color(theme::SOFT));
                });
            }
            Screen::Welcome { again } => {
                let st = self.status.clone();
                let has_files = st.as_ref().and_then(|s| s.files.as_ref()).is_some();
                let low = st
                    .as_ref()
                    .filter(|s| s.space.low)
                    .map(|s| {
                        format!(
                            "Only {:.1} GB free on this drive. About {:.0} GB are needed.",
                            s.space.free_gb.unwrap_or(0.0),
                            s.space.need_gb
                        )
                    })
                    .unwrap_or_default();
                let headline = if again {
                    "Set up again"
                } else if has_files {
                    "Continue the setup"
                } else {
                    "Where is your copy of the game?"
                };
                Self::headline(ui, headline);
                if !low.is_empty() {
                    ui.add_space(2.0);
                    ui.label(RichText::new(&low).font(theme::font_regular(12.5)).color(theme::AMBER));
                }
                ui.add_space(10.0);
                if has_files && !again {
                    if theme::option_row(ui, "Continue", "The build picks up where it stopped.").clicked() {
                        self.remember_checks();
                        self.start_build(&ctx);
                    }
                    ui.add_space(5.0);
                }
                if theme::option_row(ui, "From my Quest", if has_files && !again { "" } else { "Over USB. About 3 GB." }).clicked() {
                    self.remember_checks();
                    self.start_quest(&ctx);
                }
                ui.add_space(6.0);
                let (v_title, v_sub) = if again || has_files {
                    ("From Venture", if has_files && !again { "" } else { "The Quest emulator on this PC." })
                } else {
                    ("Coming from Venture?", "Brings the game and your saves over.")
                };
                if theme::option_row(ui, v_title, v_sub).clicked() {
                    self.remember_checks();
                    if again || has_files {
                        self.start_venture(&ctx);
                    } else {
                        self.start_venture_guide(&ctx);
                    }
                }
                ui.add_space(6.0);
                if theme::option_row(ui, "From this PC…", if has_files && !again { "" } else { "Choose the game folder." }).clicked() {
                    self.remember_checks();
                    self.pick_game_folder(&ctx);
                }
                ui.add_space(10.0);
                let show_saves = st
                    .as_ref()
                    .map(|s| s.saves.as_deref() != Some("imported") || s.venture)
                    .unwrap_or(false);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 18.0;
                    if show_saves {
                        theme::retubed_checkbox(ui, &mut self.chk_saves, "Bring my saves over", true, theme::SOFT);
                    }
                    theme::retubed_checkbox(ui, &mut self.chk_dlc, "Check for pre-order DLC", true, theme::SOFT);
                    if st.as_ref().map(|s| !s.updates.asked).unwrap_or(false) {
                        theme::retubed_checkbox(ui, &mut self.chk_ask, "Check for updates automatically", true, theme::SOFT);
                    }
                });
                ui.horizontal(|ui| {
                    let have_dlc = st.as_ref().map(|s| !s.addons_found.is_empty()).unwrap_or(false);
                    let dlc_lbl = if have_dlc {
                        "Pre-order DLC included. Choose another file…"
                    } else {
                        "Browse for the pre-order DLC file…"
                    };
                    if theme::link_button(ui, dlc_lbl, 12.0, theme::DIM, true).clicked() {
                        self.browse_addon(&ctx);
                    }
                    if again {
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if theme::link_button(ui, "Back", 12.0, theme::SOFT, true).clicked() {
                                self.screen = Screen::Ready;
                            }
                        });
                    }
                });
            }
            Screen::VentureSummary(v) => {
                Self::headline(ui, "Coming from Venture");
                ui.add_space(12.0);
                let saves_line = match v.saves_count {
                    0 => "None found".to_string(),
                    1 => "1 slot".to_string(),
                    n => format!("{n} slots"),
                };
                facts_row(
                    ui,
                    &[
                        ("Game files", "Found".to_string(), theme::INK),
                        ("Saves", saves_line, theme::INK),
                        (
                            "Pre-order DLC",
                            if v.has_pack { "Found" } else { "Not found" }.to_string(),
                            if v.has_pack { theme::INK } else { theme::DIM },
                        ),
                    ],
                );
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 18.0;
                    if v.saves_count > 0 {
                        theme::retubed_checkbox(ui, &mut self.chk_saves, "Bring my saves over", true, theme::SOFT);
                    }
                    if v.has_pack {
                        theme::retubed_checkbox(ui, &mut self.chk_dlc, "Import pre-order DLC", true, theme::SOFT);
                    }
                });
                if theme::link_button(
                    ui,
                    if v.has_pack {
                        "Pre-order DLC included. Choose another file…"
                    } else {
                        "Browse for the pre-order DLC file…"
                    },
                    12.0,
                    theme::DIM,
                    true,
                )
                .clicked()
                {
                    self.browse_addon(&ctx);
                }
                ui.add_space(16.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 10.0;
                    if theme::retubed_button(ui, "Start", true, 112.0).clicked() {
                        self.want_saves = v.saves_count > 0 && self.chk_saves;
                        if v.has_pack {
                            self.dlc_arg = Some(self.chk_dlc);
                        }
                        self.start_venture(&ctx);
                    }
                    if theme::retubed_button(ui, "Back", false, 96.0).clicked() {
                        self.reload(false, &ctx);
                    }
                });
            }
            Screen::Offer => {
                if let Some(offer) = self.status.as_ref().and_then(|s| s.updates.offer.clone()) {
                    Self::headline(ui, &format!("RETUBED {} is available", offer.version));
                    ui.add_space(8.0);
                    notes_list(ui, &offer_notes_lines(&offer));
                    ui.add_space(20.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 10.0;
                        if theme::retubed_button(ui, &format!("Update to {}", offer.version), true, 130.0).clicked() {
                            self.start_update(None, &ctx);
                        }
                        if theme::retubed_button(ui, "Later", false, 96.0).clicked() {
                            self.route(&ctx);
                        }
                    });
                }
            }
            Screen::Stale => {
                let st = self.status.clone();
                let ver = st.as_ref().map(|s| s.release.version.clone()).unwrap_or_else(|| "?".into());
                let build = st.as_ref().map(|s| s.release.game_build.clone()).unwrap_or_else(|| "?".into());
                let has_files = st.as_ref().and_then(|s| s.files.as_ref()).is_some();
                let shift = ctx.input(|i| i.modifiers.shift);
                Self::headline(ui, "RETUBED was updated");
                ui.add_space(6.0);
                let body = if has_files {
                    format!("Version {ver} rebuilds the game from the files already on this PC. No headset needed, and it is quicker than the first build. Your saves and settings stay.")
                } else {
                    format!("Version {ver} is for game build {build}. Update the game on your Quest or in Venture, then get the new game files. Until then, you can play the game as it is.")
                };
                Self::body(ui, &body);
                ui.add_space(22.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    let play_lbl = if shift { "Play (Debug)" } else { "Play as it is" };
                    if has_files {
                        if theme::retubed_button(ui, "Build now", true, 112.0).clicked() {
                            self.remember_checks();
                            self.start_build(&ctx);
                        }
                        if theme::retubed_button(ui, play_lbl, false, 112.0).clicked() {
                            self.play_desktop = false;
                            self.play_safe_graphics = false;
                            self.play_chosen(shift, &ctx);
                        }
                    } else {
                        if theme::retubed_button(ui, "From my Quest", true, 108.0).clicked() {
                            self.remember_checks();
                            self.start_quest(&ctx);
                        }
                        if theme::retubed_button(ui, "From Venture", false, 100.0).clicked() {
                            self.remember_checks();
                            self.start_venture(&ctx);
                        }
                        if theme::retubed_button(ui, "From this PC…", false, 104.0).clicked() {
                            self.remember_checks();
                            self.pick_game_folder(&ctx);
                        }
                        if theme::retubed_button(ui, play_lbl, false, 96.0).clicked() {
                            self.play_desktop = false;
                            self.play_safe_graphics = false;
                            self.play_chosen(shift, &ctx);
                        }
                    }
                });
            }
            Screen::Ready => self.render_ready(ui),
            Screen::Working { kind, headline, body, warning } => {
                let elapsed = self
                    .gui_task
                    .as_ref()
                    .map(|t| t.started.elapsed().as_secs_f64())
                    .unwrap_or(0.0);
                ui.horizontal(|ui| {
                    Self::headline(ui, &headline);
                    if let Some(p) = self.progress_pct {
                        ui.with_layout(Layout::right_to_left(Align::BOTTOM), |ui| {
                            ui.spacing_mut().item_spacing.x = 1.0;
                            ui.label(RichText::new("%").font(theme::font_regular(15.0)).color(theme::DIM));
                            ui.label(
                                RichText::new(format!("{}", ((p * 100.0) as i32).min(99)))
                                    .font(theme::font_regular(26.0))
                                    .color(theme::INK),
                            );
                        });
                    }
                });
                Self::body(ui, &body);
                if let Some(w) = warning {
                    ui.add_space(2.0);
                    ui.label(RichText::new(w).font(theme::font_regular(12.0)).color(theme::DANGER));
                }
                ui.add_space(14.0);
                let stage_num = if kind == WorkKind::Build {
                    let stage = BUILD_STAGE_TEXT
                        .iter()
                        .position(|t| self.progress_text.starts_with(t));
                    // content runs beside the code stages on big machines and after them otherwise:
                    // use the table whose range for this stage holds the percentage
                    let fits = |table: &[(&str, f64)]| -> bool {
                        let (Some(i), Some(p)) = (stage, self.progress_pct) else { return false };
                        let total: f64 = table.iter().map(|(_, w)| w).sum();
                        let lo: f64 = table[..i].iter().map(|(_, w)| w).sum::<f64>() / total;
                        let hi = lo + table[i].1 / total;
                        (p as f64) >= lo - 0.02 && (p as f64) <= hi + 0.02
                    };
                    let table = if !fits(STAGE_WEIGHTS_BESIDE) && fits(STAGE_WEIGHTS_SERIAL) {
                        STAGE_WEIGHTS_SERIAL
                    } else {
                        STAGE_WEIGHTS_BESIDE
                    };
                    let weights: Vec<f64> = table.iter().map(|(_, w)| *w).collect();
                    theme::stage_bar(ui, self.progress_pct, &weights, stage);
                    stage.map(|i| i + 1)
                } else {
                    theme::stage_bar(ui, self.progress_pct, &[1.0], None);
                    None
                };
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 10.0;
                    theme::spinner(ui, 16.0);
                    let label = if self.progress_text.is_empty() { "Starting" } else { self.progress_text.as_str() };
                    ui.add(
                        egui::Label::new(RichText::new(label).font(theme::font_semibold(14.0)).color(theme::INK))
                            .truncate(),
                    );
                    if let Some(n) = stage_num {
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.label(
                                RichText::new(format!("Stage {n} of {}", BUILD_STAGE_TEXT.len()))
                                    .font(theme::font_regular(12.0))
                                    .color(theme::DIM),
                            );
                        });
                    }
                });
                ui.add_space(6.0);
                if let Some(last) = self.logs.back() {
                    Frame::new()
                        .fill(Color32::from_rgb(0x23, 0x23, 0x23))
                        .corner_radius(CornerRadius::same(4))
                        .inner_margin(Margin::symmetric(10, 7))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            let mut job = egui::text::LayoutJob::default();
                            log_section(&mut job, "› ", theme::FAINT);
                            log_line_job(&mut job, last);
                            job.wrap.max_rows = 1;
                            job.wrap.break_anywhere = true;
                            job.wrap.max_width = ui.available_width();
                            ui.add(egui::Label::new(job));
                        });
                }
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    let remain = match self.progress_pct {
                        Some(p) if p > 0.04 && p < 1.0 && elapsed > 20.0 => {
                            let left = elapsed * (1.0 - p as f64) / p as f64;
                            format!(" · about {} min left", ((left / 60.0).ceil() as i64).max(1))
                        }
                        _ => String::new(),
                    };
                    ui.label(
                        RichText::new(format!("{} elapsed{remain}", format_elapsed(elapsed)))
                            .font(theme::font_regular(12.0))
                            .color(theme::DIM),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if theme::small_button(ui, "Stop", !self.stopping, false).clicked() {
                            self.stopping = true;
                            self.log("Stopped.");
                            if let Some(ref task) = self.gui_task {
                                task.stop();
                            }
                        }
                    });
                });
                ctx.request_repaint_after(Duration::from_millis(80));
            }
            Screen::Looking { headline } => {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 10.0;
                    theme::spinner(ui, 18.0);
                    Self::headline(ui, &headline);
                });
            }
            Screen::Playing { debug, retry } => {
                Self::headline(ui, if debug { "Debug session running" } else { "The game is running" });
                ui.add_space(6.0);
                if debug {
                    Self::body(ui, "A detailed log is being written. Play until the problem happens.");
                }
                let secs = self.play_started.map(|t| t.elapsed().as_secs()).unwrap_or(0);
                let mut meta = format!(
                    "Session {}:{:02}:{:02} · {}",
                    secs / 3600,
                    (secs / 60) % 60,
                    secs % 60,
                    self.play_mode_label()
                );
                if let Some((a, m)) = retry {
                    meta.push_str(&format!(" · starting again, try {a} of {m}"));
                }
                ui.label(RichText::new(meta).font(theme::font_regular(12.0)).color(theme::DIM));
                ctx.request_repaint_after(Duration::from_millis(500));
            }
            Screen::DebugDone { code, dir, newest, first_err } => {
                Self::headline(ui, "Debug session finished");
                ui.add_space(6.0);
                let where_s = newest.as_ref().unwrap_or(&dir).display().to_string();
                let mut body = format!(
                    "{} The logs are in {where_s}. Zip them and attach the zip to your report. They include your PC's hardware, Windows version, your Windows user name in folder paths, and recent driver and crash events.",
                    if code == 0 {
                        "The game ended.".to_string()
                    } else {
                        format!("The game ended with code {code}.")
                    }
                );
                if !first_err.is_empty() {
                    body.push('\n');
                    body.push_str(&first_err);
                }
                ui.label(RichText::new(body).font(theme::font_regular(12.5)).color(theme::SOFT));
                ui.add_space(18.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    if theme::retubed_button(ui, "Zip my logs…", true, 124.0).clicked() {
                        self.save_logs_dialog(&ctx);
                    }
                    if theme::retubed_button(ui, "Open the log folder", false, 148.0).clicked() {
                        let _ = std::fs::create_dir_all(&dir);
                        open_path(&dir);
                    }
                    if theme::retubed_button(ui, "OK", false, 80.0).clicked() {
                        self.reload(false, &ctx);
                    }
                });
            }
            Screen::Options => self.render_options(ui),
            Screen::Message(m) => {
                Self::headline(ui, &m.headline);
                ui.add_space(6.0);
                Self::body(ui, &m.body);
                if m.show_keep_settings {
                    ui.add_space(8.0);
                    theme::retubed_checkbox(ui, &mut self.chk_keep_settings, "Keep settings", true, theme::SOFT);
                }
                if m.show_browse_dlc {
                    ui.add_space(6.0);
                    if theme::link_button(ui, "Browse…", 12.0, theme::DIM, true).clicked() {
                        self.browse_addon(&ctx);
                    }
                }
                if m.show_anyway_link {
                    ui.add_space(6.0);
                    if theme::link_button(ui, "I DON'T CARE, DO IT ANYWAY!", 10.5, theme::DIM, true).clicked() {
                        self.anyway_target = m.anyway_target.unwrap_or(AnywayTarget::Quest);
                        self.anyway_input.clear();
                        self.anyway_error = None;
                        self.anyway_modal_open = true;
                    }
                }
                ui.add_space(20.0);
                let mut clicked_action = None;
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    for b in &m.buttons {
                        if theme::retubed_button(ui, &b.text, b.primary, 96.0).clicked() {
                            clicked_action = Some(b.action);
                        }
                    }
                });
                if let Some(a) = clicked_action {
                    self.handle_msg_action(a, &ctx);
                }
            }
            Screen::Saves | Screen::Mods | Screen::ModSettings | Screen::Settings | Screen::CustomBuild => {}
        }
        let _ = top;

        // Pin the footer to the bottom of the page.
        if !is_options {
            let footer_h = 30.0 + if self.details_open { theme::LOG_H } else { 0.0 };
            let space_left = (ui.available_height() - footer_h).max(8.0);
            ui.add_space(space_left);
            self.render_footer(ui);
            self.render_details_drawer(ui);
        }
    }

    fn play_mode_label(&self) -> &'static str {
        if self.play_desktop {
            "without a headset"
        } else if self.play_safe_graphics {
            "safe graphics"
        } else if self.start_range {
            "in the Range"
        } else {
            "normal start"
        }
    }

    fn render_ready(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let st = self.status.clone();
        let offer = st.as_ref().and_then(|s| s.updates.offer.clone());
        let runtime_ok = st.as_ref().map(|s| s.runtime).unwrap_or(false);
        let mods = st.as_ref().map(|s| s.mods.clone());
        let shift = ctx.input(|i| i.modifiers.shift);

        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            theme::drawn_check(ui, egui::Id::new("ready_check"), 20.0);
            Self::headline(ui, "Ready to play");
        });
        ui.add_space(12.0);
        let mods_val = match mods {
            Some(m) if m.on => format!("{} on", m.enabled),
            Some(m) if m.count > 0 => "Off".to_string(),
            _ => "None".to_string(),
        };
        facts_row(
            ui,
            &[
                ("Start", if self.start_range { "In the Range" } else { "Normal" }.to_string(), theme::INK),
                ("Mods", mods_val, theme::INK),
                (
                    "VR software",
                    if runtime_ok { "Found" } else { "Not found" }.to_string(),
                    if runtime_ok { theme::INK } else { theme::AMBER },
                ),
            ],
        );
        if !self.notes.is_empty() {
            ui.add_space(8.0);
            ui.label(RichText::new(self.notes.join(" ")).font(theme::font_regular(12.5)).color(theme::SOFT));
        }
        if !runtime_ok {
            ui.add_space(8.0);
            ui.label(
                RichText::new("Install and start Quest Link, Virtual Desktop, or SteamVR.")
                    .font(theme::font_regular(12.5))
                    .color(theme::SOFT),
            );
        }
        if let Some(ref off) = offer {
            ui.add_space(10.0);
            Frame::new()
                .fill(Color32::from_rgb(0x34, 0x34, 0x34))
                .stroke(Stroke::new(1.0, Color32::from_rgb(0x4F, 0x4F, 0x4F)))
                .corner_radius(CornerRadius::same(6))
                .inner_margin(Margin::symmetric(14, 10))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(format!("RETUBED {} is available", off.version))
                                .font(theme::font_semibold(13.5))
                                .color(theme::INK),
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if theme::small_button(ui, &format!("Update to {}", off.version), true, false).clicked() {
                                self.start_update(None, &ctx);
                            }
                        });
                    });
                    notes_list(ui, &offer_notes_lines(off).into_iter().take(3).collect::<Vec<_>>());
                });
        }
        let warn_msg = if self.settings_view.doc.corrupt_error.is_some() {
            Some("recomp_settings.json could not be read — reset graphics to recover safely.")
        } else if self.settings_view.doc.has_pending_boot_crash() {
            Some("Last start did not finish with custom graphics — try Safe Graphics or reset.")
        } else if matches!(self.settings_view.doc.settings.gpu_risk(), GpuRisk::Extreme(_)) {
            Some("Very high GPU/VRAM graphics settings active — may fail to start.")
        } else {
            None
        };
        if let Some(msg) = warn_msg {
            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                ui.label(RichText::new(msg).font(theme::font_regular(12.0)).color(theme::AMBER));
                if theme::link_button(ui, "Graphics settings", 12.0, theme::SOFT, true).clicked() {
                    self.settings_view.open(&self.env);
                    self.screen = Screen::Settings;
                }
                if theme::link_button(ui, "Reset graphics", 12.0, theme::DANGER_SOFT, true).clicked() {
                    let _ = self.settings_view.doc.reset_safe_recovery_and_save();
                }
            });
        }
        ui.add_space(if offer.is_some() || warn_msg.is_some() { 12.0 } else { 20.0 });
        let label = if shift { "Play (Debug)" } else { "Play" };
        let (play, arrow, arrow_rect) = theme::split_play_button(ui, label, self.play_menu_open);
        if play {
            self.play_menu_open = false;
            self.play_desktop = false;
            self.play_safe_graphics = false;
            self.play_chosen(shift, &ctx);
        }
        if arrow {
            self.play_menu_open = !self.play_menu_open;
        }
        if self.play_menu_open {
            self.render_play_menu(&ctx, arrow_rect);
        }
    }

    fn render_play_menu(&mut self, ctx: &egui::Context, anchor: egui::Rect) {
        let items: [(&str, &str); 5] = [
            ("Normal start", if self.start_range { "" } else { "Current" }),
            ("Start in the Range", if self.start_range { "Current" } else { "" }),
            ("Play (Safe Graphics)", "Quest defaults"),
            ("Play without a headset", ""),
            ("Play (Debug)", "Shift"),
        ];
        let w = 264.0;
        let h = 12.0 + 34.0 * items.len() as f32;
        let pos = egui::pos2(anchor.right() - w, anchor.top() - h - 8.0);
        let mut chosen = None;
        let area = egui::Area::new(egui::Id::new("play_menu"))
            .order(egui::Order::Foreground)
            .fixed_pos(pos)
            .show(ctx, |ui| {
                let t = egui::emath::easing::cubic_out(theme::appear_t(
                    ctx,
                    egui::Id::new("play_menu_open"),
                    theme::motion(0.16),
                ));
                ui.multiply_opacity(t);
                Frame::new()
                    .fill(Color32::from_rgb(0x35, 0x35, 0x35))
                    .stroke(Stroke::new(1.0, Color32::from_rgb(0x4F, 0x4F, 0x4F)))
                    .corner_radius(CornerRadius::same(6))
                    .shadow(egui::Shadow { offset: [0, 10], blur: 28, spread: 0, color: Color32::from_black_alpha(110) })
                    .inner_margin(Margin::same(6))
                    .show(ui, |ui| {
                        ui.set_width(w - 12.0);
                        ui.spacing_mut().item_spacing.y = 0.0;
                        for (i, (label, hint)) in items.iter().enumerate() {
                            let (r, resp) = ui.allocate_exact_size(Vec2::new(w - 12.0, 34.0), egui::Sense::click());
                            let hv = theme::hover_t(ui, &resp);
                            if hv > 0.0 {
                                ui.painter().rect_filled(r, CornerRadius::same(4), theme::mix(Color32::from_rgb(0x35, 0x35, 0x35), theme::PANEL_HOVER, hv));
                            }
                            ui.painter().text(egui::pos2(r.left() + 10.0, r.center().y), Align2::LEFT_CENTER, *label, theme::font_regular(13.0), theme::INK);
                            ui.painter().text(egui::pos2(r.right() - 10.0, r.center().y), Align2::RIGHT_CENTER, *hint, theme::font_regular(12.0), theme::DIM);
                            if resp.hovered() {
                                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                            }
                            if resp.clicked() {
                                chosen = Some(i);
                            }
                        }
                    });
            });
        let clicked_outside = ctx.input(|i| i.pointer.any_pressed())
            && !area.response.hovered()
            && !ctx.input(|i| i.pointer.interact_pos().map(|p| anchor.contains(p)).unwrap_or(false));
        if clicked_outside || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.play_menu_open = false;
        }
        if let Some(i) = chosen {
            self.play_menu_open = false;
            match i {
                0 => self.start_range = false,
                1 => self.start_range = true,
                2 => {
                    self.play_desktop = false;
                    self.play_safe_graphics = true;
                    self.play_chosen(false, ctx);
                }
                3 => {
                    self.play_desktop = true;
                    self.play_safe_graphics = false;
                    self.play_chosen(false, ctx);
                }
                _ => {
                    self.play_desktop = false;
                    self.play_safe_graphics = false;
                    self.play_chosen(true, ctx);
                }
            }
        }
    }

    fn render_options(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let built = self.status.as_ref().map(|s| s.built).unwrap_or(false);
        let mut auto_upd = self.status.as_ref().map(|s| s.updates.on).unwrap_or(false);
        let mut auto_mods = self.status.as_ref().map(|s| s.mods.updates.auto).unwrap_or(false);
        let version = self.status.as_ref().map(|s| s.release.version.clone()).unwrap_or_default();
        let last_check = self.status.as_ref().map(|s| s.updates.last_check).unwrap_or(0.0);
        let mods = self.status.as_ref().map(|s| s.mods.clone());

        if theme::page_header(ui, "Options") {
            self.route(&ctx);
            return;
        }
        ui.add_space(10.0);
        let meta = format!(
            "{}{}",
            if version.is_empty() { String::new() } else { format!("{version}, ") },
            short_last_checked(last_check)
        );
        if theme::list_heading(ui, "Updates", &format!("{meta} ·"), Some("Check now")) {
            self.check_updates_now(&ctx);
        }
        theme::list_row(ui, "Check for updates automatically", "", |ui| {
            if theme::switch(ui, &mut auto_upd, true).changed() {
                self.run_gui(
                    GuiTaskTag::SetUpdates,
                    vec!["set".into(), "--updates".into(), if auto_upd { "on" } else { "off" }.into()],
                    false,
                    &ctx,
                );
            }
        });
        theme::list_row(ui, "Update mods automatically", "", |ui| {
            if theme::switch(ui, &mut auto_mods, auto_upd)
                .on_hover_text("Installs mod updates when RETUBED starts. Needs Check for updates automatically.")
                .changed()
            {
                self.run_gui(
                    GuiTaskTag::ModsAutoSet,
                    vec!["mods".into(), "auto".into(), if auto_mods { "on" } else { "off" }.into()],
                    false,
                    &ctx,
                );
            }
        });
        ui.add_space(14.0);
        theme::list_heading(ui, "Game", "", None);
        if built {
            let dlc = self
                .status
                .as_ref()
                .map(|s| if !s.addons.is_empty() { "· found" } else { "· not found" })
                .unwrap_or("");
            theme::list_row(ui, "Pre-order DLC", dlc, |ui| {
                if theme::small_button(ui, "Look for it", true, false).clicked() {
                    self.look_for_addons(&ctx);
                }
            });
        }
        let mods_meta = match mods {
            Some(m) if m.count > 0 => format!("· {} installed, {}", m.count, if m.on { "on" } else { "off" }),
            _ => String::new(),
        };
        theme::list_row(ui, "Mods", &mods_meta, |ui| {
            if theme::small_button(ui, "Manage", true, false).clicked() {
                self.open_mods_page(None, &ctx);
            }
        });
        let gfx_meta = format!("· {}", self.settings_view.doc.settings.graphics_summary());
        let gfx_dirty = !self.settings_view.doc.settings.graphics_are_default()
            || self.settings_view.doc.corrupt_error.is_some();
        theme::list_row(ui, "Graphics & Recomp", &gfx_meta, |ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            if theme::small_button(ui, "Open", true, false).clicked() {
                self.settings_view.open(&self.env);
                self.screen = Screen::Settings;
            }
            if gfx_dirty && theme::small_button(ui, "Reset graphics", true, false).clicked() {
                let _ = self.settings_view.doc.reset_safe_recovery_and_save();
            }
        });
        theme::list_row(ui, "Logs", "", |ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            if theme::small_button(ui, "Zip…", true, false).clicked() {
                self.save_logs_dialog(&ctx);
            }
            if theme::small_button(ui, "Open folder", true, false).clicked() {
                let dir = self.logs_dir();
                let _ = std::fs::create_dir_all(&dir);
                open_path(&dir);
            }
        });
        ui.add_space(12.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 18.0;
            if built && theme::link_button(ui, "Restart setup", 12.0, Color32::from_rgb(0xD0, 0x8A, 0x8A), true).clicked() {
                self.enter_welcome(true);
            }
            if theme::link_button(ui, "Custom Rust build…", 12.0, theme::DIM, true).clicked() {
                self.screen = Screen::CustomBuild;
            }
        });
    }

    fn render_custom_build(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Custom Rust Build")
                    .font(theme::font_semibold(22.0))
                    .color(theme::INK),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                if self.env.has_python_backend() && self.custom_rx.is_none() {
                    if theme::small_button(ui, "Back to launcher", true, false).clicked() {
                        self.route(&ctx);
                    }
                }
                if theme::small_button(ui, "Game Settings", true, false).clicked() {
                    self.settings_view.open(&self.env);
                    self.screen = Screen::Settings;
                }
            });
        });
        ui.label(
            RichText::new("Direct native Rust converter (retubed-pipeline) for developers and offline builds.")
                .font(theme::font_regular(12.0))
                .color(theme::DIM),
        );
        ui.add_space(10.0);

        match self.custom.page {
            Page::Setup => {
                ScrollArea::vertical()
                    .id_salt("custom_setup")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        if let Some(ref pf) = self.custom.preflight {
                            for w in &pf.warnings {
                                ui.label(RichText::new(w).size(11.5).color(theme::AMBER));
                            }
                            if !pf.warnings.is_empty() {
                                ui.add_space(4.0);
                            }
                        }
                        Frame::new()
                            .fill(theme::CARD_FILL)
                            .stroke(Stroke::new(1.0, theme::EDGE))
                            .inner_margin(Margin::same(12))
                            .show(ui, |ui| {
                                if custom_path_row(ui, "Game APK", &mut self.custom.apk_path, "com.rustltd.h3vr2.apk", false) {
                                    self.refresh_custom_preflight();
                                }
                                custom_path_row(ui, "Base data", &mut self.custom.base_hdog_path, "footlong.base.hdog", false);
                                custom_path_row(ui, "Pre-order DLC", &mut self.custom.preorder_hdog_path, "optional", false);
                                custom_path_row(ui, "Empty Player", &mut self.custom.empty_player_path, "recomp_empty_player.json dir", true);
                                custom_path_row(ui, "Tools JSON", &mut self.custom.tools_json_path, "tools.json", false);
                                if custom_path_row(ui, "Work dir", &mut self.custom.work_dir, "cache/work", true) {
                                    self.refresh_custom_preflight();
                                }
                                custom_path_row(ui, "Output dir", &mut self.custom.out_dir, "game output dir", true);
                            });
                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("Patch mode").size(12.0).color(theme::SOFT));
                            egui::ComboBox::from_id_salt("custom_pm")
                                .selected_text(&self.custom.patch_mode)
                                .show_ui(ui, |ui| {
                                    for o in ["hybrid", "native-only", "python-worker", "python-subprocess"] {
                                        ui.selectable_value(&mut self.custom.patch_mode, o.into(), o);
                                    }
                                });
                            ui.checkbox(&mut self.custom.skip_xr_layer, "Skip XR layer");
                        });
                        ui.add_space(12.0);
                        ui.horizontal(|ui| {
                            if theme::retubed_button(ui, "Re-check", false, 100.0).clicked() {
                                self.refresh_custom_preflight();
                            }
                            let can = self.custom.can_build();
                            ui.add_enabled_ui(can, |ui| {
                                if theme::retubed_button(ui, "Build RETUBED", true, 140.0).clicked() {
                                    self.start_custom_build(&ctx);
                                }
                            });
                        });
                    });
            }
            Page::Building => {
                let elapsed = self
                    .custom_started
                    .map(|t| t.elapsed().as_secs_f64())
                    .unwrap_or(0.0);
                theme::thin_progress_bar(ui, Some(self.custom.overall_progress), elapsed);
                ui.add_space(6.0);
                ui.label(
                    RichText::new(format!(
                        "{}%  {}",
                        (self.custom.overall_progress * 100.0) as i32,
                        format_elapsed(elapsed)
                    ))
                    .font(theme::font_regular(12.0))
                    .color(theme::DIM),
                );
                ui.add_space(8.0);
                ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
                    for (name, st) in &self.custom.stages {
                        let color = match st {
                            StageState::Running { .. } => theme::INK,
                            StageState::Done { .. } | StageState::UpToDate => theme::SOFT,
                            StageState::Failed(_) => theme::DANGER,
                            _ => theme::DIM,
                        };
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(stage_display_name(name)).color(color));
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.label(RichText::new(st.label()).size(11.5).color(color));
                            });
                        });
                    }
                });
                ui.add_space(10.0);
                if theme::retubed_button(ui, "Stop", false, 112.0).clicked() {
                    if let Some(ref c) = self.custom_cancel {
                        c.cancel();
                    }
                }
                ctx.request_repaint_after(Duration::from_millis(120));
            }
            Page::Ready => {
                ui.label(RichText::new("Build complete").font(theme::font_semibold(20.0)).color(theme::INK));
                if let Some(s) = self.custom.total_seconds {
                    ui.label(RichText::new(format!("Finished in {s:.1} s.")).color(theme::SOFT));
                }
                ui.add_space(16.0);
                ui.horizontal(|ui| {
                    if theme::retubed_button(ui, "Open output folder", true, 150.0).clicked() {
                        open_path(Path::new(&self.custom.out_dir));
                    }
                    if theme::retubed_button(ui, "Back", false, 100.0).clicked() {
                        self.custom.page = Page::Setup;
                    }
                });
            }
            Page::Error => {
                ui.label(RichText::new("Build failed").font(theme::font_semibold(20.0)).color(theme::DANGER));
                if let Some(ref err) = self.custom.error_message {
                    ui.label(RichText::new(err).color(theme::SOFT));
                }
                ui.add_space(16.0);
                ui.horizontal(|ui| {
                    if theme::retubed_button(ui, "Retry", true, 112.0).clicked() {
                        self.start_custom_build(&ctx);
                    }
                    if theme::retubed_button(ui, "Back", false, 100.0).clicked() {
                        self.custom.page = Page::Setup;
                    }
                });
            }
        }
    }

    fn render_modals(&mut self, ctx: &egui::Context) {
        if self.close_confirm_open {
            egui::Window::new("RETUBED")
                .collapsible(false)
                .resizable(false)
                .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
                .fixed_size(Vec2::new(380.0, 120.0))
                .show(ctx, |ui| {
                    let msg = match self.screen {
                        Screen::Working { kind: WorkKind::Copy, .. } => "Stop copying? It starts over next time.",
                        Screen::Working { kind: WorkKind::Update, .. } => "Stop the update?",
                        _ => "Stop the build? It continues next time.",
                    };
                    ui.label(RichText::new(msg).font(theme::font_regular(13.0)).color(theme::INK));
                    ui.add_space(14.0);
                    ui.horizontal(|ui| {
                        if theme::retubed_button(ui, "Keep running", true, 112.0).clicked() {
                            self.close_confirm_open = false;
                        }
                        if theme::retubed_button(ui, "Stop and close", false, 118.0).clicked() {
                            self.close_confirm_open = false;
                            self.close_after_stop = true;
                            if let Some(ref t) = self.gui_task {
                                t.stop();
                            }
                            if let Some(ref c) = self.custom_cancel {
                                c.cancel();
                            }
                            if self.gui_task.is_none() && self.custom_rx.is_none() {
                                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                            }
                        }
                    });
                });
        }

        if self.anyway_modal_open {
            let mut start_after = None;
            egui::Window::new("RETUBED")
                .id(egui::Id::unique("anyway_modal"))
                .collapsible(false)
                .resizable(false)
                .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
                .fixed_size(Vec2::new(490.0, 260.0))
                .show(ctx, |ui| {
                    ui.label(
                        RichText::new(
                            "Doing this will bypass the checksum verification and attempt patching an unsupported build. I will not provide support for patching unsupported builds. You will be on your own. Are you sure?",
                        )
                        .font(theme::font_regular(13.0))
                        .color(theme::INK),
                    );
                    ui.add_space(10.0);
                    ui.add(
                        egui::TextEdit::singleline(&mut self.anyway_input)
                            .desired_width(ui.available_width())
                            .hint_text(LIABILITY_SENTENCE),
                    );
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(format!("Type this exactly: \"{LIABILITY_SENTENCE}\""))
                            .size(11.5)
                            .color(theme::DIM),
                    );
                    if let Some(ref err) = self.anyway_error {
                        ui.label(RichText::new(err).size(11.5).color(theme::DANGER));
                    }
                    ui.add_space(14.0);
                    ui.horizontal(|ui| {
                        if theme::retubed_button(ui, "Please take me back, I'm scared", true, 200.0).clicked() {
                            self.anyway_modal_open = false;
                            self.anyway_error = None;
                        }
                        if theme::retubed_button(ui, "Confirm", false, 96.0).clicked() {
                            if let Some(err) = sentence_errors(&self.anyway_input) {
                                self.anyway_error = Some(err);
                            } else {
                                self.anyway_modal_open = false;
                                self.anyway_error = None;
                                self.any_build = true;
                                self.custom.allow_unknown_build = true;
                                start_after = Some(self.anyway_target);
                            }
                        }
                    });
                });
            if let Some(t) = start_after {
                match t {
                    AnywayTarget::Quest => self.start_quest(ctx),
                    AnywayTarget::Build => self.start_build(ctx),
                }
            }
        }

        // Hover drop overlay
        let hovering = ctx.input(|i| !i.raw.hovered_files.is_empty());
        if hovering
            && matches!(
                self.screen,
                Screen::Welcome { .. } | Screen::Stale | Screen::Ready | Screen::Mods | Screen::CustomBuild
            )
        {
            let rect = ctx.content_rect();
            let layer = ctx.layer_painter(egui::LayerId::new(
                egui::Order::Foreground,
                egui::Id::unique("drop_veil"),
            ));
            layer.rect_filled(rect, CornerRadius::ZERO, Color32::from_rgba_unmultiplied(30, 30, 30, 190));
            layer.rect_stroke(
                rect.shrink(14.0),
                CornerRadius::same(4),
                Stroke::new(2.0, theme::ACCENT),
                StrokeKind::Inside,
            );
            let label = match self.screen {
                Screen::Mods => "Drop mod files (.dll, .zip, .h3mod, .hdog) to install",
                Screen::CustomBuild => "Drop game APK, .hdog files, tools.json, or folder",
                _ => "Drop a RETUBED update zip, mods, pre-order DLC, or game files",
            };
            layer.text(
                rect.center(),
                Align2::CENTER_CENTER,
                label,
                theme::font_semibold(15.0),
                theme::INK,
            );
        }
        // Keep validate_liability_phrase imported & exercised cleanly for custom modal path if used.
        let _ = validate_liability_phrase("");
        let _ = LiabilityCheck::Accepted;
    }
}

impl eframe::App for RetubedApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.drain_gui_task(&ctx);
        self.drain_play(&ctx);
        self.drain_custom();
        self.handle_file_drops(&ctx);
        self.handle_close(&ctx);
        self.sync_window_size(&ctx);

        // Background watcher for mod updates while on Mods page
        if self.screen == Screen::Mods
            && !self.mods_view.busy
            && self.gui_task.is_none()
            && self.last_mods_poll.elapsed() >= Duration::from_secs(1)
        {
            self.last_mods_poll = Instant::now();
            let now_stamp = updates_stamp(&self.env.data);
            if now_stamp != self.mods_view.updates_stamp {
                self.mods_view.updates_stamp = now_stamp;
                self.run_gui(GuiTaskTag::ModsList, vec!["mods".into(), "list".into()], false, &ctx);
            }
        }

        let is_saves = self.screen == Screen::Saves;
        let panel_frame = Frame::central_panel(&ctx.global_style())
            .fill(theme::BG)
            .inner_margin(if is_saves {
                Margin::ZERO
            } else {
                Margin::symmetric(theme::MARGIN_X as i8, 22)
            });

        egui::CentralPanel::default_margins()
            .frame(panel_frame)
            .show(ui, |ui| match self.screen {
                Screen::Saves => {
                    theme::page_fade(ui, "saves");
                    if self.saves_view.ui(ui, &self.env) {
                        self.route(&ctx);
                    }
                }
                Screen::Mods => {
                    theme::page_enter(ui, "mods");
                    if let Some(act) = render_mods(ui, &mut self.mods_view) {
                        self.handle_mods_action(act, &ctx);
                    }
                }
                Screen::ModSettings => {
                    theme::page_enter(ui, "modsettings");
                    let act = self
                        .mod_settings
                        .as_mut()
                        .and_then(|ms| render_mod_settings(ui, ms));
                    if let Some(a) = act {
                        self.handle_mods_action(a, &ctx);
                    }
                }
                Screen::Settings => {
                    theme::page_enter(ui, "settings");
                    let built = self.status.as_ref().map(|s| s.built).unwrap_or(false);
                    match self.settings_view.ui(ui, &self.env, built) {
                        SettingsAction::None => {}
                        SettingsAction::Back => {
                            if self.env.has_python_backend() {
                                self.route(&ctx);
                            } else {
                                self.screen = Screen::CustomBuild;
                            }
                        }
                        SettingsAction::PlaySafeGraphics => {
                            self.play_desktop = false;
                            self.play_safe_graphics = true;
                            self.play_chosen(false, &ctx);
                        }
                    }
                }
                Screen::CustomBuild => self.render_custom_build(ui),
                _ => self.render_screen(ui),
            });

        self.render_modals(&ctx);
    }
}

fn custom_path_row(ui: &mut egui::Ui, label: &str, value: &mut String, hint: &str, folder: bool) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.allocate_ui_with_layout(Vec2::new(104.0, 24.0), Layout::left_to_right(Align::Center), |ui| {
            ui.label(RichText::new(label).size(12.0).color(theme::SOFT));
        });
        let w = (ui.available_width() - 78.0).max(120.0);
        if ui
            .add(egui::TextEdit::singleline(value).desired_width(w).hint_text(hint))
            .changed()
        {
            changed = true;
        }
        if theme::small_button(ui, "Browse", true, false).clicked() {
            let picked = if folder {
                FileDialog::new().set_title(label).pick_folder()
            } else {
                FileDialog::new().set_title(label).pick_file()
            };
            if let Some(p) = picked {
                *value = p.to_string_lossy().into_owned();
                changed = true;
            }
        }
    });
    changed
}

fn newest_debug_log(dir: &Path) -> Option<PathBuf> {
    let mut best: Option<(std::time::SystemTime, PathBuf)> = None;
    for entry in std::fs::read_dir(dir).ok()?.flatten() {
        let p = entry.path();
        let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if name.starts_with("debug_") && name.ends_with(".log") {
            if let Ok(t) = entry.metadata().and_then(|m| m.modified()) {
                if best.as_ref().map(|(bt, _)| t > *bt).unwrap_or(true) {
                    best = Some((t, p));
                }
            }
        }
    }
    best.map(|(_, p)| p)
}


/// rl_build.py's STAGE_TEXT, in build order: the progress line of a build starts with one of these.
const BUILD_STAGE_TEXT: [&str; 12] = [
    "Checking your APK",
    "Unpacking the game code",
    "Recovering the game code",
    "Cleaning up the recovered code",
    "Reading the game tables",
    "Repairing the code",
    "Compiling the game",
    "Post-processing the game code",
    "Finishing the game code",
    "Converting the game's content",
    "Building the texture quality options",
    "Putting the game folder together",
];

fn log_section(job: &mut egui::text::LayoutJob, text: &str, color: Color32) {
    job.append(
        text,
        0.0,
        egui::TextFormat {
            font_id: theme::font_mono(11.5),
            color,
            ..Default::default()
        },
    );
}

/// One log line, coloured: a leading `HH:MM:SS` dim, a `stage:` tag blue, warnings amber, errors red.
fn log_line_job(job: &mut egui::text::LayoutJob, line: &str) {
    let lower = line.to_ascii_lowercase();
    let msg_color = if lower.contains("error") || lower.contains("failed") || lower.contains("traceback") {
        theme::DANGER_SOFT
    } else if lower.contains("warning") || lower.starts_with("stopped") {
        theme::AMBER
    } else if lower.contains(" done") || lower.ends_with("ok") {
        theme::OK_GREEN
    } else {
        Color32::from_rgb(0xA8, 0xA8, 0xA8)
    };
    let mut rest = line;
    let b = rest.as_bytes();
    if b.len() > 9 && b[2] == b':' && b[5] == b':' && b[8] == b' ' && b[..8].iter().all(|c| c.is_ascii_digit() || *c == b':') {
        log_section(job, &rest[..9], theme::FAINT);
        rest = &rest[9..];
    }
    if let Some(i) = rest.find(": ") {
        let tag = &rest[..i];
        if !tag.is_empty() && tag.len() <= 12 && tag.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') {
            log_section(job, &rest[..i + 2], theme::STAGE_BLUE);
            rest = &rest[i + 2..];
        }
    }
    log_section(job, rest, msg_color);
}

/// Three facts in a row with thin dividers: a quiet label over a value.
fn facts_row(ui: &mut egui::Ui, facts: &[(&str, String, Color32)]) {
    let w = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, 56.0), egui::Sense::hover());
    let p = ui.painter();
    let line = Stroke::new(1.0, theme::LINE);
    p.line_segment([rect.left_top(), rect.right_top()], line);
    p.line_segment([rect.left_bottom(), rect.right_bottom()], line);
    let cw = w / facts.len() as f32;
    for (i, (label, value, color)) in facts.iter().enumerate() {
        let x = rect.left() + cw * i as f32;
        let pad = if i == 0 { 0.0 } else { 16.0 };
        if i > 0 {
            p.line_segment([egui::pos2(x, rect.top() + 10.0), egui::pos2(x, rect.bottom() - 10.0)], line);
        }
        p.text(egui::pos2(x + pad, rect.top() + 18.0), Align2::LEFT_CENTER, *label, theme::font_regular(12.0), theme::DIM);
        p.text(egui::pos2(x + pad, rect.top() + 37.0), Align2::LEFT_CENTER, value, theme::font_semibold(15.0), *color);
    }
}

/// Release notes as a short bulleted list.
fn notes_list(ui: &mut egui::Ui, lines: &[String]) {
    for l in lines {
        let l = l.trim_start_matches(['-', '*', '•', ' ']);
        if l.is_empty() {
            continue;
        }
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            ui.label(RichText::new("•").font(theme::font_regular(12.5)).color(theme::DIM));
            ui.label(RichText::new(l).font(theme::font_regular(12.5)).color(theme::SOFT));
        });
    }
}

/// "checked 3 h ago", "checked yesterday", "never checked".
fn short_last_checked(last_check: f64) -> String {
    if last_check <= 0.0 {
        return "never checked".into();
    }
    let now = chrono::Utc::now().timestamp() as f64;
    let ago = (now - last_check).max(0.0);
    if ago < 90.0 {
        "checked just now".into()
    } else if ago < 3600.0 {
        format!("checked {} min ago", (ago / 60.0).round() as i64)
    } else if ago < 86400.0 {
        format!("checked {} h ago", (ago / 3600.0).round() as i64)
    } else if ago < 2.0 * 86400.0 {
        "checked yesterday".into()
    } else {
        format!("checked {} days ago", (ago / 86400.0).floor() as i64)
    }
}
