use crate::backend::{spawn_headset_cmd, HeadsetOutput, LaunchEnv};
use crate::theme;
use chrono::{Local, TimeZone};
use eframe::egui::{
    self, Align2, Color32, CornerRadius, CursorIcon, Key, Pos2, Rect, Stroke, StrokeKind, Ui, Vec2,
};
use rfd::FileDialog;
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

pub const HOLD_DELETE_SECONDS: f64 = 5.0;
pub const HOLD_DRAIN_SECONDS: f64 = 0.45;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HoldFill;

impl HoldFill {
    pub fn step(fill: f64, held: bool, elapsed: f64) -> f64 {
        let dt = if elapsed < 0.0 || elapsed.is_nan() {
            0.0
        } else {
            elapsed
        };
        let next = if held {
            fill + dt / HOLD_DELETE_SECONDS
        } else {
            fill - dt / HOLD_DRAIN_SECONDS
        };
        next.clamp(0.0, 1.0)
    }

    pub fn complete(fill: f64) -> bool {
        fill >= 1.0
    }
}

#[derive(Debug, Clone, Default)]
pub struct SaveSlot {
    pub number: i32,
    pub empty: bool,
    pub saved: String,
    pub saved_time: i64,
    pub has_stats: bool,
    pub xp: i64,
    pub level: i32,
    pub certifications: i32,
    pub work_orders: i32,
    pub playtime: String,
    pub run_in_progress: bool,
}

#[derive(Debug, Clone)]
pub struct SaveSide {
    pub kind: &'static str, // "pc", "headset", "venture", "found"
    pub ready: bool,
    pub problem: String,
    pub info: String,
    pub game_running: bool,
    pub vault_files: i32,
    pub slots: [SaveSlot; 3],
}

impl SaveSide {
    fn new(kind: &'static str) -> Self {
        Self {
            kind,
            ready: kind == "found",
            problem: String::new(),
            info: String::new(),
            game_running: false,
            vault_files: 0,
            slots: [
                SaveSlot { number: 1, empty: true, level: 1, ..Default::default() },
                SaveSlot { number: 2, empty: true, level: 1, ..Default::default() },
                SaveSlot { number: 3, empty: true, level: 1, ..Default::default() },
            ],
        }
    }

    fn read_slots_from(&mut self, obj: Option<&Value>) {
        self.slots = [
            SaveSlot { number: 1, empty: true, level: 1, ..Default::default() },
            SaveSlot { number: 2, empty: true, level: 1, ..Default::default() },
            SaveSlot { number: 3, empty: true, level: 1, ..Default::default() },
        ];
        self.vault_files = obj
            .and_then(|o| o.get("vault_files"))
            .and_then(Value::as_i64)
            .unwrap_or(0) as i32;
        let Some(list) = obj.and_then(|o| o.get("slots")).and_then(Value::as_array) else {
            return;
        };
        for item in list {
            let n = item.get("slot").and_then(Value::as_i64).unwrap_or(0) as i32;
            if !(1..=3).contains(&n) {
                continue;
            }
            let slot = &mut self.slots[(n - 1) as usize];
            slot.number = n;
            slot.empty = item.get("empty").and_then(Value::as_bool).unwrap_or(true);
            slot.saved = item
                .get("saved")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            slot.saved_time = item.get("saved_time").and_then(Value::as_i64).unwrap_or(0);
            if let Some(st) = item.get("stats").filter(|s| s.is_object()) {
                slot.has_stats = true;
                slot.xp = st.get("xp").and_then(Value::as_i64).unwrap_or(0);
                slot.level = st.get("level").and_then(Value::as_i64).unwrap_or(1) as i32;
                slot.certifications = st
                    .get("certifications")
                    .and_then(Value::as_i64)
                    .unwrap_or(0) as i32;
                slot.work_orders = st
                    .get("work_orders")
                    .and_then(Value::as_i64)
                    .unwrap_or(0) as i32;
                slot.playtime = st
                    .get("playtime")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string();
                slot.run_in_progress = st
                    .get("run_in_progress")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
            }
        }
    }
}

#[derive(Debug, Clone)]
enum OverlayAction {
    Close,
    Refresh,
    Copy {
        from_side: usize,
        from_slot: i32,
        to_side: usize,
        to_slot: i32,
        replace_newer: bool,
    },
    Swap {
        side: usize,
        a: i32,
        b: i32,
        is_move: bool,
    },
    Undo(String),
    PickFolder,
    PickFile,
}

#[derive(Debug, Clone)]
struct OverlayBtn {
    text: String,
    primary: bool,
    danger: bool,
    action: OverlayAction,
}

#[derive(Debug, Clone)]
struct SavesOverlay {
    title: String,
    lines: Vec<String>,
    warn: bool,
    buttons: Vec<OverlayBtn>,
}

#[derive(Debug, Clone)]
enum PendingOp {
    Refresh,
    Scan { path: String },
    Copy {
        from_kind: String,
        from_slot: i32,
        to_kind: String,
        to_slot: i32,
        replace_newer: bool,
    },
    Swap {
        kind: String,
        a: i32,
        b: i32,
        is_move: bool,
    },
    Undo,
    Export {
        kind: String,
        slot: i32,
        zip_name: String,
    },
    Delete,
}

pub struct SavesViewState {
    pc_side: SaveSide,
    quest_side: SaveSide,
    venture_side: SaveSide,
    found_side: SaveSide,

    venture_mode: bool,
    found_mode: bool,
    found_dest: String, // "pc" | "headset" | "venture"
    found_path: String,
    found_name: String,
    found_is_folder: bool,

    backup_pc: bool,
    backup_hs: bool,
    backup_venture: bool,
    vault: bool,
    loaded: bool,
    venture_available: bool,
    venture_looked: String,

    sel: Option<(usize, usize)>, // (row 0|1, slot 0..3)
    press: Option<(usize, usize, Pos2)>,
    dragging: bool,

    hold_fill: f64,
    hold_held: bool,
    hold_target: Option<(usize, usize)>,
    hold_last: Option<Instant>,

    busy_text: Option<String>,
    pending_op: Option<PendingOp>,
    rx: Option<Receiver<HeadsetOutput>>,
    overlay: Option<SavesOverlay>,
}

impl Default for SavesViewState {
    fn default() -> Self {
        Self {
            pc_side: SaveSide::new("pc"),
            quest_side: SaveSide::new("headset"),
            venture_side: SaveSide::new("venture"),
            found_side: SaveSide::new("found"),
            venture_mode: false,
            found_mode: false,
            found_dest: "pc".into(),
            found_path: String::new(),
            found_name: String::new(),
            found_is_folder: false,
            backup_pc: false,
            backup_hs: false,
            backup_venture: false,
            vault: false,
            loaded: false,
            venture_available: false,
            venture_looked: String::new(),
            sel: None,
            press: None,
            dragging: false,
            hold_fill: 0.0,
            hold_held: false,
            hold_target: None,
            hold_last: None,
            busy_text: None,
            pending_op: None,
            rx: None,
            overlay: None,
        }
    }
}

impl SavesViewState {
    pub fn open(&mut self, env: &LaunchEnv, ctx: &egui::Context) {
        self.overlay = None;
        self.dragging = false;
        self.press = None;
        self.unselect();
        self.refresh(env, ctx);
    }

    fn unselect(&mut self) {
        self.sel = None;
        self.hold_held = false;
        self.hold_fill = 0.0;
        self.hold_target = None;
        self.hold_last = None;
    }

    fn side(&self, row: usize) -> &SaveSide {
        if row == 0 {
            if self.found_mode {
                match self.found_dest.as_str() {
                    "headset" => &self.quest_side,
                    "venture" => &self.venture_side,
                    _ => &self.pc_side,
                }
            } else {
                &self.pc_side
            }
        } else if self.found_mode {
            &self.found_side
        } else if self.venture_mode {
            &self.venture_side
        } else {
            &self.quest_side
        }
    }

    fn other_kind(&self) -> &'static str {
        if self.venture_mode || (self.found_mode && self.found_dest == "venture") {
            "venture"
        } else {
            "headset"
        }
    }

    fn is_busy(&self) -> bool {
        self.rx.is_some()
    }

    fn kind_name(kind: &str) -> &'static str {
        match kind {
            "pc" => "this PC",
            "headset" => "the headset",
            _ => "Venture",
        }
    }

    fn row_title(kind: &str, found_is_folder: bool) -> &'static str {
        match kind {
            "pc" => "This PC",
            "headset" => "Quest",
            "venture" => "Venture",
            _ if found_is_folder => "From a folder",
            _ => "From a file",
        }
    }

    fn side_name(&self, row: usize) -> String {
        let s = self.side(row);
        if s.kind == "found" {
            shorten(&self.found_name, 34)
        } else {
            Self::kind_name(s.kind).to_string()
        }
    }

    fn slot_name(&self, row: usize, num: i32) -> String {
        let s = self.side(row);
        if s.kind == "found" {
            format!("Slot {num} from {}", shorten(&self.found_name, 34))
        } else {
            format!("Slot {num} on {}", Self::kind_name(s.kind))
        }
    }

    fn run_cmd(
        &mut self,
        env: &LaunchEnv,
        ctx: &egui::Context,
        what: impl Into<String>,
        args: Vec<String>,
        op: PendingOp,
    ) {
        match spawn_headset_cmd(env, args, ctx) {
            Ok(rx) => {
                self.busy_text = Some(what.into());
                self.pending_op = Some(op);
                self.rx = Some(rx);
            }
            Err(e) => {
                self.show_overlay(
                    "Something went wrong",
                    vec![e],
                    true,
                    vec![OverlayBtn {
                        text: "Close".into(),
                        primary: true,
                        danger: false,
                        action: OverlayAction::Close,
                    }],
                );
            }
        }
    }

    pub fn refresh(&mut self, env: &LaunchEnv, ctx: &egui::Context) {
        self.unselect();
        let label = if self.loaded {
            "Refreshing..."
        } else {
            "Looking for saves..."
        };
        self.run_cmd(env, ctx, label, vec!["saves-json".into()], PendingOp::Refresh);
    }

    fn show_overlay(
        &mut self,
        title: impl Into<String>,
        lines: Vec<String>,
        warn: bool,
        buttons: Vec<OverlayBtn>,
    ) {
        self.overlay = Some(SavesOverlay {
            title: title.into(),
            lines,
            warn,
            buttons,
        });
    }

    fn poll(&mut self, env: &LaunchEnv, ctx: &egui::Context) {
        let out = match self.rx.as_ref().map(|rx| rx.try_recv()) {
            Some(Ok(o)) => o,
            Some(Err(std::sync::mpsc::TryRecvError::Empty)) => return,
            Some(Err(std::sync::mpsc::TryRecvError::Disconnected)) => {
                self.rx = None;
                self.busy_text = None;
                self.pending_op = None;
                return;
            }
            None => return,
        };
        self.rx = None;
        self.busy_text = None;
        let Some(op) = self.pending_op.take() else {
            return;
        };

        let text = if out.code != 0 && out.stdout.trim().is_empty() {
            out.stderr.clone()
        } else {
            out.stdout.clone()
        };

        match op {
            PendingOp::Refresh => self.handle_refresh(out.code, &text),
            PendingOp::Scan { path } => self.handle_scan(&path, out.code, &text),
            PendingOp::Copy {
                from_kind,
                from_slot,
                to_kind,
                to_slot,
                replace_newer,
            } => self.handle_copy(
                out.code,
                &text,
                &from_kind,
                from_slot,
                &to_kind,
                to_slot,
                replace_newer,
            ),
            PendingOp::Swap {
                kind,
                a,
                b,
                is_move,
            } => {
                if out.code == 0 {
                    let msg = if is_move {
                        format!(
                            "The save from slot {a} is now in slot {b} on {}.",
                            Self::kind_name(&kind)
                        )
                    } else {
                        format!(
                            "Slot {a} and slot {b} on {} have traded places.",
                            Self::kind_name(&kind)
                        )
                    };
                    self.show_overlay(
                        "Done",
                        vec![msg, "The old state is backed up on this PC.".into()],
                        false,
                        vec![OverlayBtn {
                            text: "OK".into(),
                            primary: true,
                            danger: false,
                            action: OverlayAction::Refresh,
                        }],
                    );
                } else {
                    self.not_done("Nothing was changed", &text);
                }
            }
            PendingOp::Undo => {
                if out.code == 0 {
                    self.show_overlay(
                        "Done",
                        tail_lines(&text, 2),
                        false,
                        vec![OverlayBtn {
                            text: "OK".into(),
                            primary: true,
                            danger: false,
                            action: OverlayAction::Refresh,
                        }],
                    );
                } else {
                    self.not_done("Nothing was changed", &text);
                }
            }
            PendingOp::Export {
                kind,
                slot,
                zip_name,
            } => {
                if out.code == 0 {
                    self.show_overlay(
                        "Done",
                        vec![format!(
                            "Slot {slot} from {} is saved in {zip_name}.",
                            Self::kind_name(&kind)
                        )],
                        false,
                        vec![OverlayBtn {
                            text: "OK".into(),
                            primary: true,
                            danger: false,
                            action: OverlayAction::Close,
                        }],
                    );
                } else {
                    self.not_done("Nothing was saved", &text);
                }
            }
            PendingOp::Delete => {
                if out.code == 0 {
                    self.refresh(env, ctx);
                } else {
                    self.not_done("Nothing was changed", &text);
                }
            }
        }
    }

    fn handle_refresh(&mut self, code: i32, text: &str) {
        self.loaded = true;
        let doc: Option<Value> = serde_json::from_str(text.trim()).ok();
        let Some(doc) = doc.filter(|_| code == 0) else {
            self.pc_side.ready = false;
            self.quest_side.ready = false;
            self.venture_side.ready = false;
            self.pc_side.problem = "The slots could not be read.".into();
            self.quest_side.problem = "The slots could not be read.".into();
            self.venture_side.problem = "The slots could not be read.".into();
            self.show_overlay(
                "Something went wrong",
                tail_lines(text, 8),
                true,
                vec![OverlayBtn {
                    text: "Close".into(),
                    primary: true,
                    danger: false,
                    action: OverlayAction::Close,
                }],
            );
            return;
        };

        let pc = doc.get("pc");
        self.pc_side.ready = true;
        self.pc_side.info = shorten(
            pc.and_then(|v| v.get("dest"))
                .and_then(Value::as_str)
                .unwrap_or(""),
            62,
        );
        self.pc_side.game_running = pc
            .and_then(|v| v.get("game_running"))
            .map(|v| !v.is_null())
            .unwrap_or(false);
        self.pc_side.read_slots_from(pc);

        let hs = doc.get("headset");
        let connected = hs
            .and_then(|v| v.get("connected"))
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let installed = hs
            .and_then(|v| v.get("installed"))
            .and_then(Value::as_bool)
            .unwrap_or(false);
        self.quest_side.ready = connected && installed;
        self.quest_side.game_running = hs
            .and_then(|v| v.get("game_running"))
            .and_then(Value::as_bool)
            .unwrap_or(false);
        if !connected {
            self.quest_side.problem = hs
                .and_then(|v| v.get("message"))
                .and_then(Value::as_str)
                .unwrap_or("No headset found.")
                .to_string();
            self.quest_side.info = "not connected".into();
            self.quest_side.read_slots_from(None);
        } else if !installed {
            self.quest_side.problem = "The game is not installed on this headset.".into();
            self.quest_side.info = hs
                .and_then(|v| v.get("model"))
                .and_then(Value::as_str)
                .unwrap_or("headset")
                .to_string();
            self.quest_side.read_slots_from(None);
        } else {
            let model = hs
                .and_then(|v| v.get("model"))
                .and_then(Value::as_str)
                .unwrap_or("headset");
            let build = hs
                .and_then(|v| v.get("build"))
                .and_then(Value::as_str)
                .unwrap_or("?");
            let supported = hs
                .and_then(|v| v.get("supported"))
                .and_then(Value::as_bool)
                .unwrap_or(false);
            self.quest_side.info = format!(
                "{model}, game build {build}{}",
                if supported { "" } else { ", unsupported" }
            );
            self.quest_side.read_slots_from(hs);
        }

        let b = doc.get("backups");
        self.backup_pc = b
            .and_then(|v| v.get("pc"))
            .and_then(Value::as_bool)
            .unwrap_or(false);
        self.backup_hs = b
            .and_then(|v| v.get("headset"))
            .and_then(Value::as_bool)
            .unwrap_or(false);
        self.backup_venture = b
            .and_then(|v| v.get("venture"))
            .and_then(Value::as_bool)
            .unwrap_or(false);

        let v = doc.get("venture");
        let target = v
            .and_then(|v| v.get("target"))
            .and_then(Value::as_str)
            .unwrap_or("");
        self.venture_available = !target.is_empty();
        self.venture_looked = v
            .and_then(|v| v.get("looked"))
            .and_then(Value::as_array)
            .and_then(|arr| arr.first())
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        self.venture_side.ready = self.venture_available;
        self.venture_side.problem = "Venture has no saves of the game.".into();
        self.venture_side.game_running = v
            .and_then(|v| v.get("running"))
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let vb = v
            .and_then(|v| v.get("build"))
            .and_then(Value::as_str)
            .unwrap_or("");
        self.venture_side.info = if vb.is_empty() {
            "Venture on this PC".into()
        } else {
            format!("Venture on this PC, game build {vb}")
        };
        let mut cards = serde_json::Map::new();
        if let Some(c) = v.and_then(|v| v.get("cards")) {
            cards.insert("slots".into(), c.clone());
        }
        cards.insert(
            "vault_files".into(),
            Value::from(
                v.and_then(|v| v.get("vault_files"))
                    .and_then(Value::as_i64)
                    .unwrap_or(0),
            ),
        );
        self.venture_side
            .read_slots_from(Some(&Value::Object(cards)));

        if !self.venture_available {
            self.venture_mode = false;
            if self.found_dest == "venture" {
                self.found_dest = "pc".into();
            }
        }
        self.unselect();
    }

    fn handle_scan(&mut self, path: &str, code: i32, text: &str) {
        let doc: Option<Value> = serde_json::from_str(text.trim()).ok();
        let Some(doc) = doc.filter(|_| code == 0) else {
            self.show_overlay(
                "Nothing to import",
                tail_lines(text, 6),
                true,
                vec![OverlayBtn {
                    text: "OK".into(),
                    primary: true,
                    danger: false,
                    action: OverlayAction::Close,
                }],
            );
            return;
        };
        let found = doc.get("found").and_then(Value::as_bool).unwrap_or(false);
        if !found {
            let reason = doc.get("reason").and_then(Value::as_str).unwrap_or("none");
            let msg = match reason {
                "missing" => "That folder or file is not there anymore.",
                "unreadable" => "That file could not be read. Pick a folder, a .zip file, or a .tar file.",
                "too_many" => "That holds too many files to search. Pick the backup itself or a folder closer to the saves.",
                "too_big" => "That holds files far larger than any save. Nothing was taken from it.",
                "damaged" => "The saves there are damaged and cannot be used. Pick another backup.",
                "other_game" => "The backups there are of another game. Pick a backup of this game.",
                "backups_none" => "The backup files there hold no saves of the game. Pick another folder or backup.",
                "backups_unreadable" => "The backup files there could not be read. Make a new backup, or pick another one.",
                "backups_untried" => "The newest backups there could not be used. To use an older one, pick its file.",
                _ => "No saves of the game were found there.",
            };
            self.show_overlay(
                "Nothing to import",
                vec![msg.into()],
                true,
                vec![OverlayBtn {
                    text: "OK".into(),
                    primary: true,
                    danger: false,
                    action: OverlayAction::Close,
                }],
            );
            return;
        }

        self.found_mode = true;
        self.found_path = path.to_string();
        self.found_is_folder = Path::new(path).is_dir();
        self.found_name = doc
            .get("source_name")
            .and_then(Value::as_str)
            .map(str::to_string)
            .unwrap_or_else(|| {
                Path::new(path)
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_else(|| path.to_string())
            });
        let made = doc.get("made").and_then(Value::as_str).unwrap_or("");
        self.found_side.info = if !made.is_empty() {
            format!("{}, made {made}", shorten(&self.found_name, 34))
        } else {
            shorten(&self.found_name, 52)
        };
        self.found_side.ready = true;
        self.found_side.read_slots_from(Some(&doc));
        self.unselect();
    }

    #[allow(clippy::too_many_arguments)]
    fn handle_copy(
        &mut self,
        code: i32,
        text: &str,
        from_kind: &str,
        from_slot: i32,
        to_kind: &str,
        to_slot: i32,
        replace_newer: bool,
    ) {
        if code == 0 {
            let choose = match to_kind {
                "headset" => format!("Put the headset on, start the game, and choose Slot {to_slot}."),
                "venture" => format!("Start the game in Venture and choose Slot {to_slot}."),
                _ => format!("Start the game and choose Slot {to_slot}."),
            };
            self.show_overlay(
                "Done",
                vec![
                    format!(
                        "Slot {from_slot} from {} is now in slot {to_slot} on {}.",
                        Self::kind_name(from_kind),
                        Self::kind_name(to_kind)
                    ),
                    "The old save is backed up on this PC.".into(),
                    choose,
                ],
                false,
                vec![OverlayBtn {
                    text: "OK".into(),
                    primary: true,
                    danger: false,
                    action: OverlayAction::Refresh,
                }],
            );
        } else if code == 10 && text.contains("NEWER") && !replace_newer {
            let mut lines = Vec::new();
            for ln in tail_lines(text, 40) {
                if ln.contains("NEWER")
                    || ln.starts_with("on ")
                    || ln.starts_with("from ")
                    || ln.starts_with("Going")
                {
                    lines.push(ln);
                }
            }
            let from_side = if from_kind == "found" { 1 } else { 0 };
            self.show_overlay(
                "Something you would replace is NEWER",
                lines,
                true,
                vec![
                    OverlayBtn {
                        text: "Keep the newer".into(),
                        primary: true,
                        danger: false,
                        action: OverlayAction::Refresh,
                    },
                    OverlayBtn {
                        text: "Replace with the older".into(),
                        primary: false,
                        danger: true,
                        action: OverlayAction::Copy {
                            from_side,
                            from_slot,
                            to_side: 1 - from_side,
                            to_slot,
                            replace_newer: true,
                        },
                    },
                ],
            );
        } else {
            self.not_done("Nothing was copied", text);
        }
    }

    fn not_done(&mut self, title: &str, text: &str) {
        self.show_overlay(
            title,
            tail_lines(text, 6),
            true,
            vec![OverlayBtn {
                text: "OK".into(),
                primary: true,
                danger: false,
                action: OverlayAction::Refresh,
            }],
        );
    }

    fn ask_copy(&mut self, from_row: usize, from_idx: usize, to_row: usize, to_idx: usize) {
        let from = self.side(from_row).slots[from_idx].clone();
        let to = self.side(to_row).slots[to_idx].clone();
        let newer = !to.empty && to.saved_time > from.saved_time + 2;
        let what = format!(
            "{}   >   {}",
            self.slot_name(from_row, from.number),
            self.slot_name(to_row, to.number)
        );
        let to_name = self.side_name(to_row);
        let vault_note = self.vault && self.side(from_row).vault_files > 0;
        self.unselect();
        if newer {
            self.show_overlay(
                "The save you would replace is NEWER",
                vec![
                    what,
                    String::new(),
                    format!("{to_name} has a save from {}.", to.saved),
                    format!("You are copying a save from {}.", from.saved),
                    String::new(),
                    "This replaces newer progress with older progress.".into(),
                    "The newer save is backed up first.".into(),
                ],
                true,
                vec![
                    OverlayBtn {
                        text: "Keep the newer save".into(),
                        primary: true,
                        danger: false,
                        action: OverlayAction::Close,
                    },
                    OverlayBtn {
                        text: "Replace it with the older one".into(),
                        primary: false,
                        danger: true,
                        action: OverlayAction::Copy {
                            from_side: from_row,
                            from_slot: from.number,
                            to_side: to_row,
                            to_slot: to.number,
                            replace_newer: true,
                        },
                    },
                ],
            );
        } else {
            let mut lines = vec![
                what,
                String::new(),
                format!("Saved {}", from.saved),
                if to.empty {
                    "The target slot is empty.".into()
                } else {
                    format!("It replaces the save from {}. That save is backed up first.", to.saved)
                },
            ];
            if vault_note {
                lines.push("The Vault is copied too.".into());
            }
            self.show_overlay(
                if to.empty {
                    "Copy this save?"
                } else {
                    "Overwrite this save?"
                },
                lines,
                false,
                vec![
                    OverlayBtn {
                        text: if to.empty { "Copy" } else { "Overwrite" }.into(),
                        primary: true,
                        danger: false,
                        action: OverlayAction::Copy {
                            from_side: from_row,
                            from_slot: from.number,
                            to_side: to_row,
                            to_slot: to.number,
                            replace_newer: false,
                        },
                    },
                    OverlayBtn {
                        text: "Cancel".into(),
                        primary: false,
                        danger: false,
                        action: OverlayAction::Close,
                    },
                ],
            );
        }
    }

    fn ask_swap(&mut self, row: usize, a_idx: usize, b_idx: usize) {
        let from = self.side(row).slots[a_idx].clone();
        let to = self.side(row).slots[b_idx].clone();
        self.unselect();
        if to.empty {
            self.show_overlay(
                "Move this save?",
                vec![
                    format!(
                        "{}   >   {}",
                        self.slot_name(row, from.number),
                        self.slot_name(row, to.number)
                    ),
                    String::new(),
                    format!("Saved {}", from.saved),
                    format!("The save moves to the empty slot {}.", to.number),
                ],
                false,
                vec![
                    OverlayBtn {
                        text: "Move".into(),
                        primary: true,
                        danger: false,
                        action: OverlayAction::Swap {
                            side: row,
                            a: from.number,
                            b: to.number,
                            is_move: true,
                        },
                    },
                    OverlayBtn {
                        text: "Cancel".into(),
                        primary: false,
                        danger: false,
                        action: OverlayAction::Close,
                    },
                ],
            );
        } else {
            self.show_overlay(
                "Swap these two saves?",
                vec![
                    format!(
                        "{}   <>   {}",
                        self.slot_name(row, from.number),
                        self.slot_name(row, to.number)
                    ),
                    String::new(),
                    format!("Slot {}, saved {}", from.number, from.saved),
                    format!("Slot {}, saved {}", to.number, to.saved),
                    "They trade places. Both are backed up first.".into(),
                ],
                false,
                vec![
                    OverlayBtn {
                        text: "Swap".into(),
                        primary: true,
                        danger: false,
                        action: OverlayAction::Swap {
                            side: row,
                            a: from.number,
                            b: to.number,
                            is_move: false,
                        },
                    },
                    OverlayBtn {
                        text: "Cancel".into(),
                        primary: false,
                        danger: false,
                        action: OverlayAction::Close,
                    },
                ],
            );
        }
    }

    fn execute_copy(
        &mut self,
        env: &LaunchEnv,
        ctx: &egui::Context,
        from_row: usize,
        from_slot: i32,
        to_row: usize,
        to_slot: i32,
        replace_newer: bool,
    ) {
        self.overlay = None;
        let fk = self.side(from_row).kind.to_string();
        let tk = self.side(to_row).kind.to_string();
        let mut args = Vec::new();
        if fk == "found" {
            args.extend([
                "place-found".into(),
                "--path".into(),
                self.found_path.clone(),
                "--from-slot".into(),
                from_slot.to_string(),
                "--to".into(),
                tk.clone(),
                "--to-slot".into(),
                to_slot.to_string(),
            ]);
        } else {
            let verb = if fk == "pc" {
                if tk == "headset" {
                    "export-saves"
                } else {
                    "export-venture"
                }
            } else if fk == "headset" {
                "import-saves"
            } else {
                "import-venture"
            };
            args.extend([
                verb.into(),
                "--from-slot".into(),
                from_slot.to_string(),
                "--to-slot".into(),
                to_slot.to_string(),
            ]);
            if fk == "headset" || tk == "headset" {
                args.push("--no-global".into());
            }
        }
        args.push("--yes".into());
        args.push(if self.vault { "--vault" } else { "--no-vault" }.into());
        if replace_newer {
            args.push("--replace-newer".into());
        }
        let what = format!("Copying slot {from_slot} to {}...", Self::kind_name(&tk));
        self.run_cmd(
            env,
            ctx,
            what,
            args,
            PendingOp::Copy {
                from_kind: fk,
                from_slot,
                to_kind: tk,
                to_slot,
                replace_newer,
            },
        );
    }

    fn ask_undo(&mut self, kind: &str) {
        let name = Self::kind_name(kind);
        self.show_overlay(
            "Put back the saves from before?",
            vec![
                format!("This undoes the last change on {name}."),
                "The current saves are backed up first.".into(),
            ],
            false,
            vec![
                OverlayBtn {
                    text: "Put back".into(),
                    primary: true,
                    danger: false,
                    action: OverlayAction::Undo(kind.to_string()),
                },
                OverlayBtn {
                    text: "Cancel".into(),
                    primary: false,
                    danger: false,
                    action: OverlayAction::Close,
                },
            ],
        );
    }

    fn toggle_venture(&mut self) {
        if self.found_mode {
            self.found_mode = false;
            self.unselect();
            return;
        }
        if !self.venture_mode && !self.venture_available {
            let mut lines = vec!["Venture is the Quest emulator for PC.".into()];
            if !self.venture_looked.is_empty() {
                lines.push(format!("No saves found in {}.", self.venture_looked));
            }
            lines.push("Play the game in Venture once, then press Refresh.".into());
            self.show_overlay(
                "No Venture saves found",
                lines,
                false,
                vec![OverlayBtn {
                    text: "OK".into(),
                    primary: true,
                    danger: false,
                    action: OverlayAction::Close,
                }],
            );
            return;
        }
        self.venture_mode = !self.venture_mode;
        self.unselect();
    }

    fn ask_pick_source(&mut self) {
        self.show_overlay(
            "Import saves",
            vec!["Pick a folder with saves, or a backup file.".into()],
            false,
            vec![
                OverlayBtn {
                    text: "Folder...".into(),
                    primary: true,
                    danger: false,
                    action: OverlayAction::PickFolder,
                },
                OverlayBtn {
                    text: "File...".into(),
                    primary: false,
                    danger: false,
                    action: OverlayAction::PickFile,
                },
                OverlayBtn {
                    text: "Cancel".into(),
                    primary: false,
                    danger: false,
                    action: OverlayAction::Close,
                },
            ],
        );
    }

    fn scan_path(&mut self, env: &LaunchEnv, ctx: &egui::Context, path: PathBuf) {
        self.overlay = None;
        let path_str = path.to_string_lossy().into_owned();
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| path_str.clone());
        self.run_cmd(
            env,
            ctx,
            format!("Looking for saves in {name}..."),
            vec!["found-json".into(), "--path".into(), path_str.clone()],
            PendingOp::Scan { path: path_str },
        );
    }

    fn export_selected(&mut self, env: &LaunchEnv, ctx: &egui::Context) {
        let Some((row, idx)) = self.sel else {
            return;
        };
        let side = self.side(row).clone();
        if !side.ready || side.kind == "found" || side.slots[idx].empty {
            return;
        }
        let s = &side.slots[idx];
        let tag = match side.kind {
            "pc" => "RETUBED",
            "headset" => "Quest",
            _ => "Venture",
        };
        let day = Local
            .timestamp_opt(s.saved_time.max(0), 0)
            .single()
            .map(|dt| dt.format("%Y-%m-%d").to_string())
            .unwrap_or_else(|| "save".into());
        let default_name = format!("{tag} slot {} {day}.zip", s.number);
        if let Some(dest) = FileDialog::new()
            .set_title("Export save")
            .add_filter("Zip files", &["zip"])
            .set_file_name(&default_name)
            .save_file()
        {
            let zip_name = dest
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            let mut args = vec![
                "export-slot".into(),
                "--side".into(),
                side.kind.into(),
                "--slot".into(),
                s.number.to_string(),
                "--zip".into(),
                dest.to_string_lossy().into_owned(),
            ];
            if self.vault {
                args.push("--vault".into());
            }
            self.unselect();
            self.run_cmd(
                env,
                ctx,
                format!("Saving slot {}...", s.number),
                args,
                PendingOp::Export {
                    kind: side.kind.into(),
                    slot: s.number,
                    zip_name,
                },
            );
        }
    }

    fn can_target(&self, row: usize) -> bool {
        if let Some((sr, _)) = self.sel {
            row != sr && self.side(row).ready && self.side(row).kind != "found" && !(self.found_mode && sr == 0)
        } else {
            false
        }
    }

    fn can_drag(&self, row: usize, idx: usize) -> bool {
        let s = self.side(row);
        s.ready && !s.slots[idx].empty && !(self.found_mode && row == 0)
    }

    fn can_drop(&self, row: usize) -> bool {
        self.side(row).ready && self.side(row).kind != "found"
    }

    /// Returns `true` when the user pressed Back.
    pub fn ui(&mut self, ui: &mut Ui, env: &LaunchEnv) -> bool {
        let ctx = ui.ctx().clone();
        self.poll(env, &ctx);

        // Keyboard shortcuts
        if !self.is_busy() {
            if ctx.input(|i| i.key_pressed(Key::Escape)) {
                if self.hold_held {
                    self.hold_held = false;
                } else if self.dragging || self.press.is_some() {
                    self.dragging = false;
                    self.press = None;
                } else if self.overlay.is_some() {
                    self.overlay = None;
                } else if self.sel.is_some() {
                    self.unselect();
                }
            }
            if ctx.input(|i| i.key_pressed(Key::F5)) && self.overlay.is_none() {
                self.refresh(env, &ctx);
            }
        }

        // Advance Hold-to-Delete timer
        if self.hold_held || self.hold_fill > 0.0 {
            let now = Instant::now();
            let dt = self
                .hold_last
                .map(|last| now.duration_since(last).as_secs_f64())
                .unwrap_or(0.016);
            self.hold_last = Some(now);
            self.hold_fill = HoldFill::step(self.hold_fill, self.hold_held, dt);
            if self.hold_held && HoldFill::complete(self.hold_fill) {
                self.hold_held = false;
                self.hold_fill = 0.0;
                if let Some((r, idx)) = self.hold_target.take() {
                    let kind = self.side(r).kind.to_string();
                    let slot = self.side(r).slots[idx].number;
                    self.unselect();
                    self.run_cmd(
                        &env,
                        &ctx,
                        format!("Deleting slot {slot} on {}...", Self::kind_name(&kind)),
                        vec![
                            "delete-slot".into(),
                            "--side".into(),
                            kind,
                            "--slot".into(),
                            slot.to_string(),
                            "--yes".into(),
                        ],
                        PendingOp::Delete,
                    );
                }
            } else if !self.hold_held && self.hold_fill <= 0.0 {
                self.hold_last = None;
            } else {
                ctx.request_repaint_after(Duration::from_millis(16));
            }
        }

        let full = ui.max_rect();
        let zoom = (full.width() / theme::SAVES_W)
            .min(full.height() / theme::SAVES_H)
            .min(1.0)
            .max(0.6);
        let origin = Pos2::new(
            full.center().x - theme::SAVES_W * zoom * 0.5,
            full.top(),
        );
        let pt = |x: f32, y: f32| Pos2::new(origin.x + x * zoom, origin.y + y * zoom);
        let rc = |x: f32, y: f32, w: f32, h: f32| Rect::from_min_size(pt(x, y), Vec2::new(w * zoom, h * zoom));

        const ROW_X: f32 = 32.0;
        const ROW_W: f32 = theme::SAVES_W - 2.0 * ROW_X;
        const GAP: f32 = 12.0;
        const CARD_W: f32 = (ROW_W - 2.0 * GAP) / 3.0;
        const CARD_H: f32 = CARD_H_SAVES;
        const PC_Y: f32 = 92.0;
        const HS_Y: f32 = PC_Y + CARD_H + 74.0;
        const FOOT_Y: f32 = HS_Y + CARD_H + 22.0;

        let card_rect = |row: usize, idx: usize| {
            let y = if row == 0 { PC_Y } else { HS_Y };
            rc(ROW_X + idx as f32 * (CARD_W + GAP), y, CARD_W, CARD_H)
        };

        let pointer_pos = ctx.input(|i| i.pointer.hover_pos());
        let pointer_down = ctx.input(|i| i.pointer.primary_down());
        let pointer_pressed = ctx.input(|i| i.pointer.primary_pressed());
        let pointer_released = ctx.input(|i| i.pointer.primary_released());
        let interactive = !self.is_busy() && self.overlay.is_none();

        let painter = ui.painter().clone();
        painter.rect_filled(full, CornerRadius::ZERO, theme::BG);
        // every control outside the cards: a press on one is not a press on a card
        let mut chrome: Vec<Rect> = Vec::new();

        // Header: back arrow and title, the source switch on the right
        let mut go_back = false;
        let back_rect = rc(ROW_X - 8.0, 16.0, 32.0, 32.0);
        chrome.push(back_rect);
        if paint_back(&painter, &ctx, back_rect, interactive, zoom) && interactive {
            go_back = true;
        }
        painter.text(
            pt(ROW_X + 30.0, 32.0),
            Align2::LEFT_CENTER,
            "Saves",
            theme::font_semibold(20.0 * zoom),
            theme::INK,
        );
        let current_source = if self.found_mode { 2 } else if self.venture_mode { 1 } else { 0 };
        let seg_w = [70.0, 80.0, 112.0];
        let seg_total: f32 = seg_w.iter().sum::<f32>() + 4.0;
        let seg_rect = rc(ROW_X + ROW_W - seg_total, 17.0, seg_total, 30.0);
        chrome.push(seg_rect);
        if let Some(i) = paint_segmented(
            &painter,
            &ctx,
            seg_rect,
            &["Quest", "Venture", "From a file…"],
            &seg_w,
            &[true, true, true],
            current_source,
            interactive,
            zoom,
            "saves_source",
        ) {
            match i {
                0 => {
                    if self.found_mode {
                        self.toggle_venture(); // leaves the found saves
                    }
                    if self.venture_mode {
                        self.toggle_venture();
                    }
                }
                1 => {
                    if self.found_mode {
                        self.toggle_venture();
                    }
                    if !self.venture_mode {
                        self.toggle_venture(); // says so when Venture has no saves
                    }
                }
                _ => self.ask_pick_source(),
            }
        }

        // Row headings: name on the left; on the right the row's state and an undo link
        let undo_for = |s: &Self, kind: &str| -> bool {
            match kind {
                "pc" => s.backup_pc,
                "headset" => s.backup_hs && s.quest_side.ready,
                "venture" => s.backup_venture && s.venture_side.ready,
                _ => false,
            }
        };
        for row in 0..2 {
            let kind = self.side(row).kind;
            let y = if row == 0 { PC_Y } else { HS_Y } - 16.0;
            painter.text(
                pt(ROW_X, y),
                Align2::LEFT_CENTER,
                Self::row_title(kind, self.found_is_folder),
                theme::font_semibold(14.0 * zoom),
                theme::INK,
            );
            let mut right = ROW_X + ROW_W;
            if row == 0 && self.found_mode {
                // where the found saves go
                let w = [64.0, 58.0, 66.0];
                let total: f32 = w.iter().sum::<f32>() + 4.0;
                let r = rc(right - total, y - 13.0, total, 26.0);
                chrome.push(r);
                let dests = ["pc", "headset", "venture"];
                let cur = dests.iter().position(|d| *d == self.found_dest).unwrap_or(0);
                if let Some(i) = paint_segmented(
                    &painter,
                    &ctx,
                    r,
                    &["This PC", "Quest", "Venture"],
                    &w,
                    &[true, true, self.venture_available],
                    cur,
                    interactive,
                    zoom,
                    "saves_dest",
                ) {
                    self.found_dest = dests[i].to_string();
                    self.unselect();
                }
                right -= total + 14.0;
            } else if !self.side(row).info.is_empty() {
                let info = &self.side(row).info;
                let n = info.chars().count();
                let info = if n > 44 {
                    format!("…{}", info.chars().skip(n - 43).collect::<String>())
                } else {
                    info.clone()
                };
                let g = painter.layout_no_wrap(info, theme::font_regular(12.0 * zoom), theme::DIM);
                let gw = g.size().x / zoom;
                painter.galley(pt(right - gw, y - g.size().y * 0.5 / zoom), g, theme::DIM);
                right -= gw + 14.0;
            }
            if kind != "found" {
                let ok = undo_for(self, kind);
                let g = painter.layout_no_wrap("Undo last change".into(), theme::font_regular(12.0 * zoom), theme::SOFT);
                let lw = g.size().x / zoom;
                let r = rc(right - lw, y - 9.0, lw, 18.0);
                chrome.push(r);
                if paint_link(&painter, &ctx, r, "Undo last change", interactive && ok, zoom) && interactive && ok {
                    self.ask_undo(kind);
                }
            }
        }

        // Footer controls (drawn further down): Refresh, the Vault switch, Export and Hold to delete
        let refresh_r = rc(ROW_X, FOOT_Y, 84.0, 32.0);
        let vault_r = rc(ROW_X + 98.0, FOOT_Y, 150.0, 32.0);
        let del_r = rc(ROW_X + ROW_W - 132.0, FOOT_Y, 132.0, 32.0);
        let exp_r = rc(ROW_X + ROW_W - 132.0 - 8.0 - 84.0, FOOT_Y, 84.0, 32.0);
        chrome.extend([refresh_r, vault_r, del_r, exp_r]);
        let sel_actionable = self
            .sel
            .map(|(sr, si)| {
                interactive
                    && !self.dragging
                    && self.side(sr).ready
                    && self.side(sr).kind != "found"
                    && !self.side(sr).slots[si].empty
            })
            .unwrap_or(false);

        // Export / Hold to delete act on the selected card
        let mut clicked_export = false;
        let mut card_btn_hit = false;
        if let Some((sr, si)) = self.sel {
            if sel_actionable {
                if let Some(p) = pointer_pos {
                    if pointer_pressed && exp_r.contains(p) {
                        clicked_export = true;
                        card_btn_hit = true;
                    } else if pointer_pressed && del_r.contains(p) {
                        self.hold_held = true;
                        self.hold_target = Some((sr, si));
                        self.hold_last = Some(Instant::now());
                        card_btn_hit = true;
                    } else if self.hold_held && (!pointer_down || !del_r.contains(p)) {
                        self.hold_held = false;
                    }
                } else if self.hold_held {
                    self.hold_held = false;
                }
            }
        }

        if clicked_export {
            self.export_selected(env, &ctx);
        }

        let toolbar_hit = pointer_pos
            .map(|p| chrome.iter().any(|r| r.contains(p)))
            .unwrap_or(false);

        // Handle card press / drag / release
        if interactive && !card_btn_hit && !toolbar_hit {
            let hit_card = pointer_pos.and_then(|p| {
                for r in 0..2 {
                    for i in 0..3 {
                        if card_rect(r, i).contains(p) {
                            return Some((r, i));
                        }
                    }
                }
                None
            });
            if pointer_pressed {
                if let Some((r, i)) = hit_card {
                    if self.can_drag(r, i) {
                        if let Some(p) = pointer_pos {
                            self.press = Some((r, i, p));
                        }
                    }
                }
            }
            if let (Some((pr, pi, start_p)), Some(cur_p)) = (self.press, pointer_pos) {
                if !self.dragging && ((cur_p.x - start_p.x).abs() > 6.0 || (cur_p.y - start_p.y).abs() > 6.0) {
                    self.dragging = true;
                    self.unselect();
                }
                if self.dragging && pointer_down {
                    let _ = (pr, pi);
                }
            }
            if pointer_released {
                if self.dragging {
                    let from = self.press.map(|(r, i, _)| (r, i));
                    self.dragging = false;
                    self.press = None;
                    if let (Some((fr, fi)), Some((tr, ti))) = (from, hit_card) {
                        if self.can_drop(tr) && !(fr == tr && fi == ti) {
                            if fr == tr {
                                self.ask_swap(fr, fi, ti);
                            } else {
                                self.ask_copy(fr, fi, tr, ti);
                            }
                        }
                    }
                } else {
                    self.press = None;
                    if let Some((r, i)) = hit_card {
                        if self.side(r).ready {
                            if let Some((sr, si)) = self.sel {
                                if self.can_target(r) {
                                    self.ask_copy(sr, si, r, i);
                                } else if sr == r && si == i {
                                    self.unselect();
                                } else if !self.side(r).slots[i].empty {
                                    self.sel = Some((r, i));
                                }
                            } else if !self.side(r).slots[i].empty {
                                self.sel = Some((r, i));
                            }
                        }
                    } else if pointer_pos.map(|p| p.y < pt(0.0, HS_Y + CARD_H + 10.0).y && p.y > pt(0.0, 56.0).y).unwrap_or(false) {
                        self.unselect();
                    }
                }
            }
        }

        // Draw cards (selected card last so its glow sits on top)
        for row in 0..2 {
            for idx in 0..3 {
                if self.sel == Some((row, idx)) {
                    continue;
                }
                self.draw_card(&painter, &ctx, card_rect(row, idx), row, idx, pointer_pos, zoom);
            }
        }
        if let Some((sr, si)) = self.sel {
            self.draw_card(&painter, &ctx, card_rect(sr, si), sr, si, pointer_pos, zoom);
        }

        // Middle hint / amber warning
        let mid_rect = rc(ROW_X, PC_Y + CARD_H + 6.0, ROW_W, HS_Y - 32.0 - (PC_Y + CARD_H + 6.0));
        let mut warn_msg: Option<String> = None;
        if self.loaded {
            for row in 0..2 {
                let s = self.side(row);
                if s.kind == "headset" && !s.ready {
                    warn_msg = Some(format!(
                        "{} Connect the Quest by USB, allow USB debugging, and press Refresh.",
                        s.problem
                    ));
                    break;
                } else if s.kind == "venture" && !s.ready {
                    warn_msg = Some("The game was not found in Venture. Start it there once, then press Refresh.".into());
                    break;
                }
            }
            if warn_msg.is_none() {
                for row in 0..2 {
                    if self.side(row).game_running {
                        warn_msg = Some(match self.side(row).kind {
                            "pc" => "The game is running on this PC. Quit it before changing saves.",
                            "headset" => "The game is open on the headset. Quit it before changing its saves.",
                            _ => "Venture is running the game. Quit it before changing its saves.",
                        }.into());
                        break;
                    }
                }
            }
        }
        let hint = if !self.loaded {
            String::new()
        } else if self.found_mode && self.dragging {
            "Drop it on a slot above to put it there.".into()
        } else if self.found_mode && self.sel.map(|(r, _)| r == 1).unwrap_or(false) {
            let si = self.sel.unwrap().1;
            format!(
                "Click a slot on {} to copy slot {} there.",
                self.side_name(0),
                self.side(1).slots[si].number
            )
        } else if self.found_mode {
            "Drag a found save onto a slot above to put it there.".into()
        } else if self.dragging {
            "Drop it on the other device to copy it, or on the same device to swap.".into()
        } else if let Some((sr, si)) = self.sel {
            format!(
                "Click a slot on {} to copy slot {} there.",
                self.side_name(1 - sr),
                si + 1
            )
        } else {
            "Drag a save to the other device to copy it, or within a device to swap.".into()
        };
        let (mid_text, mid_color, mid_font) = if let (Some(w), false) = (warn_msg, self.dragging) {
            (w, theme::AMBER, theme::font_semibold(12.5 * zoom))
        } else {
            (hint, theme::DIM, theme::font_regular(12.5 * zoom))
        };
        let mid_galley = painter.layout(mid_text, mid_font, mid_color, mid_rect.width());
        painter.galley(
            Pos2::new(
                mid_rect.center().x - mid_galley.size().x * 0.5,
                mid_rect.center().y - mid_galley.size().y * 0.5,
            ),
            mid_galley,
            mid_color,
        );

        // Footer
        let foot_line = rc(ROW_X, FOOT_Y - 10.0, ROW_W, 0.0);
        painter.line_segment([foot_line.left_top(), foot_line.right_top()], Stroke::new(1.0, theme::LINE));
        if paint_btn(&painter, &ctx, refresh_r, "Refresh", false, false, interactive, false, zoom) && interactive {
            self.refresh(env, &ctx);
        }
        if paint_check(&painter, &ctx, vault_r, self.vault, "Copy the Vault too", interactive, zoom) && interactive {
            self.vault = !self.vault;
        }
        paint_btn(&painter, &ctx, exp_r, "Export", false, false, sel_actionable, false, zoom);
        if sel_actionable {
            draw_hold_delete(&painter, &ctx, del_r, self.hold_fill, self.hold_held, zoom);
        } else {
            paint_btn(&painter, &ctx, del_r, "Hold to delete", false, false, false, false, zoom);
        }
        painter.text(
            pt(ROW_X, FOOT_Y + 48.0),
            Align2::LEFT_CENTER,
            "Replaced, moved, or deleted saves are backed up on this PC first.",
            theme::font_regular(11.5 * zoom),
            theme::FAINT,
        );

        // Floating dragged card pill
        if self.dragging {
            if let (Some((pr, pi, _)), Some(pos)) = (self.press, pointer_pos) {
                let tag_r = Rect::from_center_size(pos, Vec2::new(128.0, 52.0) * zoom);
                painter.rect_filled(tag_r, CornerRadius::same((10.0 * zoom) as u8), Color32::from_rgba_unmultiplied(72, 72, 72, 235));
                painter.rect_stroke(tag_r, CornerRadius::same((10.0 * zoom) as u8), Stroke::new(1.6 * zoom, theme::INK), StrokeKind::Inside);
                painter.text(
                    Pos2::new(tag_r.center().x, tag_r.top() + 16.0 * zoom),
                    Align2::CENTER_CENTER,
                    format!("Slot {}", pi + 1),
                    theme::font_bold(17.0 * zoom),
                    theme::INK,
                );
                let sub = match self.side(pr).kind {
                    "pc" => "this PC",
                    "headset" => "Quest",
                    "venture" => "Venture",
                    _ => "found",
                };
                painter.text(
                    Pos2::new(tag_r.center().x, tag_r.top() + 36.0 * zoom),
                    Align2::CENTER_CENTER,
                    sub,
                    theme::font_regular(11.0 * zoom),
                    theme::DIM,
                );
            }
        }

        // Busy veil / modal overlay
        if let Some(ref btext) = self.busy_text {
            painter.rect_filled(full, CornerRadius::ZERO, Color32::from_rgba_unmultiplied(30, 30, 30, 140));
            let box_r = Rect::from_center_size(pt(theme::SAVES_W * 0.5, theme::SAVES_H * 0.5), Vec2::new(460.0, 80.0) * zoom);
            painter.rect_filled(box_r, CornerRadius::same((10.0 * zoom) as u8), theme::CARD_FILL);
            painter.rect_stroke(box_r, CornerRadius::same((10.0 * zoom) as u8), Stroke::new(1.6 * zoom, theme::EDGE), StrokeKind::Inside);
            painter.text(box_r.center(), Align2::CENTER_CENTER, btext, theme::font_bold(15.0 * zoom), theme::INK);
            ctx.request_repaint_after(Duration::from_millis(80));
        } else if let Some(ov) = self.overlay.clone() {
            painter.rect_filled(full, CornerRadius::ZERO, Color32::from_rgba_unmultiplied(30, 30, 30, 170));
            let body = ov.lines.join("\n");
            let w = 540.0 * zoom;
            let body_galley = painter.layout(body, theme::font_regular(13.0 * zoom), Color32::from_rgb(215, 215, 215), w - 48.0 * zoom);
            let h = body_galley.size().y + 148.0 * zoom;
            let box_r = Rect::from_center_size(pt(theme::SAVES_W * 0.5, theme::SAVES_H * 0.5), Vec2::new(w, h));
            painter.rect_filled(box_r, CornerRadius::same((12.0 * zoom) as u8), theme::CARD_FILL);
            painter.rect_stroke(
                box_r,
                CornerRadius::same((12.0 * zoom) as u8),
                Stroke::new(if ov.warn { 2.2 } else { 1.6 } * zoom, if ov.warn { theme::AMBER } else { theme::LINE_OVER }),
                StrokeKind::Inside,
            );
            painter.text(
                Pos2::new(box_r.center().x, box_r.top() + 36.0 * zoom),
                Align2::CENTER_CENTER,
                &ov.title,
                theme::font_bold(21.0 * zoom),
                if ov.warn { theme::AMBER } else { theme::INK },
            );
            painter.galley(
                Pos2::new(box_r.center().x - body_galley.size().x * 0.5, box_r.top() + 66.0 * zoom),
                body_galley,
                Color32::from_rgb(215, 215, 215),
            );
            let mut total_w = -14.0 * zoom;
            let widths: Vec<f32> = ov
                .buttons
                .iter()
                .map(|b| (b.text.len() as f32 * 8.2 + 40.0).max(110.0) * zoom)
                .collect();
            for bw in &widths {
                total_w += bw + 14.0 * zoom;
            }
            let mut bx = box_r.center().x - total_w * 0.5;
            let mut chosen: Option<OverlayAction> = None;
            for (b, bw) in ov.buttons.iter().zip(widths.iter()) {
                let br = Rect::from_min_size(Pos2::new(bx, box_r.bottom() - 56.0 * zoom), Vec2::new(*bw, 36.0 * zoom));
                if paint_btn(&painter, &ctx, br, &b.text, b.primary, false, true, b.danger, zoom) {
                    chosen = Some(b.action.clone());
                }
                bx += *bw + 14.0 * zoom;
            }
            if let Some(act) = chosen {
                match act {
                    OverlayAction::Close => self.overlay = None,
                    OverlayAction::Refresh => {
                        self.overlay = None;
                        self.refresh(env, &ctx);
                    }
                    OverlayAction::Copy {
                        from_side,
                        from_slot,
                        to_side,
                        to_slot,
                        replace_newer,
                    } => self.execute_copy(env, &ctx, from_side, from_slot, to_side, to_slot, replace_newer),
                    OverlayAction::Swap { side, a, b, is_move } => {
                        self.overlay = None;
                        let kind = self.side(side).kind.to_string();
                        self.run_cmd(
                            env,
                            &ctx,
                            format!(
                                "{} slot {a} to slot {b} on {}...",
                                if is_move { "Moving" } else { "Swapping" },
                                Self::kind_name(&kind)
                            ),
                            vec![
                                "swap-saves".into(),
                                "--side".into(),
                                kind.clone(),
                                "--a".into(),
                                a.to_string(),
                                "--b".into(),
                                b.to_string(),
                                "--yes".into(),
                            ],
                            PendingOp::Swap {
                                kind,
                                a,
                                b,
                                is_move,
                            },
                        );
                    }
                    OverlayAction::Undo(kind) => {
                        self.overlay = None;
                        let verb = match kind.as_str() {
                            "pc" => "import-saves",
                            "headset" => "export-saves",
                            _ => "export-venture",
                        };
                        self.run_cmd(
                            env,
                            &ctx,
                            format!("Putting the saves back on {}...", Self::kind_name(&kind)),
                            vec![verb.into(), "--restore".into(), "--yes".into()],
                            PendingOp::Undo,
                        );
                    }
                    OverlayAction::PickFolder => {
                        if let Some(dir) = FileDialog::new()
                            .set_title("Pick the folder that holds the saves")
                            .pick_folder()
                        {
                            self.scan_path(env, &ctx, dir);
                        }
                    }
                    OverlayAction::PickFile => {
                        if let Some(file) = FileDialog::new()
                            .set_title("Pick a backup file")
                            .add_filter("Backups", &["zip", "tar", "gz", "tgz"])
                            .pick_file()
                        {
                            self.scan_path(env, &ctx, file);
                        }
                    }
                }
            }
        }

        go_back
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_card(
        &self,
        painter: &egui::Painter,
        ctx: &egui::Context,
        r: Rect,
        row: usize,
        idx: usize,
        pointer: Option<Pos2>,
        zoom: f32,
    ) {
        let side = self.side(row);
        let slot = &side.slots[idx];
        let ready = side.ready;
        let over = pointer.map(|p| r.contains(p)).unwrap_or(false) && self.overlay.is_none() && !self.is_busy() && ready;
        let selected = self.sel == Some((row, idx));
        let target = self.can_target(row);
        let lifted = self.dragging && self.press.map(|(pr, pi, _)| pr == row && pi == idx).unwrap_or(false);

        let drop_word = if over && self.dragging && self.can_drop(row) {
            self.press.and_then(|(pr, pi, _)| {
                if pr == row && pi == idx {
                    None
                } else if pr == row {
                    Some(if slot.empty { "Move here" } else { "Swap" })
                } else {
                    Some(if slot.empty { "Copy here" } else { "Overwrite" })
                }
            })
        } else {
            None
        };
        let target_word = if drop_word.is_none() && target && ready && over {
            Some(if slot.empty { "Copy here" } else { "Overwrite" })
        } else {
            None
        };

        let card_id = egui::Id::new(("save_card", row, idx));
        let hover = ctx.animate_bool_with_time(
            card_id.with("hover"),
            over && !self.dragging && (target || !slot.empty),
            theme::motion(0.14),
        );
        let glow = ctx.animate_value_with_time(
            card_id,
            if !ready {
                0.0
            } else if selected && drop_word.is_none() {
                1.0
            } else if drop_word.is_some() || target_word.is_some() {
                0.55
            } else {
                0.0
            },
            theme::motion(0.2),
        );

        let rad_f = 8.0 * zoom;
        let rad = CornerRadius::same(rad_f as u8);
        let fill = if !ready || slot.empty {
            theme::CARD_OFF
        } else {
            theme::mix(theme::CARD_FILL, Color32::from_rgb(0x3A, 0x3A, 0x3A), hover)
        };
        painter.rect_filled(r, rad, fill);
        if ready && slot.empty && glow <= 0.0 {
            // an empty slot: a dashed edge
            let d = r.shrink(0.75 * zoom);
            let stroke = Stroke::new(1.0 * zoom, theme::mix(theme::EDGE_DIM, theme::EDGE, hover));
            let (dash, gap) = (5.0 * zoom, 4.0 * zoom);
            let k = rad_f;
            for seg in [
                [Pos2::new(d.left() + k, d.top()), Pos2::new(d.right() - k, d.top())],
                [Pos2::new(d.left() + k, d.bottom()), Pos2::new(d.right() - k, d.bottom())],
                [Pos2::new(d.left(), d.top() + k), Pos2::new(d.left(), d.bottom() - k)],
                [Pos2::new(d.right(), d.top() + k), Pos2::new(d.right(), d.bottom() - k)],
            ] {
                painter.extend(egui::Shape::dashed_line(&seg, stroke, dash, gap));
            }
        } else {
            let edge = if !ready {
                theme::EDGE_DIM
            } else {
                theme::mix(Color32::from_rgb(0x4E, 0x4E, 0x4E), theme::LINE_OVER, hover)
            };
            painter.rect_stroke(r, rad, Stroke::new(1.0 * zoom, edge), StrokeKind::Inside);
        }
        theme::slot_glow(painter, ctx, r, rad_f, glow);

        let ink = if !ready || lifted { theme::FAINT } else { theme::INK };
        let x = r.left() + 14.0 * zoom;
        let top = r.top() + 20.0 * zoom;
        painter.text(
            Pos2::new(x, top),
            Align2::LEFT_CENTER,
            format!("Slot {}", idx + 1),
            theme::font_semibold(15.0 * zoom),
            if !ready || slot.empty || lifted { theme::DIM } else { ink },
        );

        if let Some(word) = drop_word.or(target_word) {
            let n = self.press.map(|(_, pi, _)| pi + 1).or(self.sel.map(|(_, si)| si + 1));
            let text = match (word, n) {
                ("Copy here", Some(n)) => format!("Copy slot {n} here"),
                ("Move here", Some(n)) => format!("Move slot {n} here"),
                _ => word.to_string(),
            };
            painter.text(
                Pos2::new(r.center().x, r.center().y + 10.0 * zoom),
                Align2::CENTER_CENTER,
                text,
                theme::font_semibold(13.0 * zoom),
                theme::INK,
            );
            return;
        }

        if !ready {
            return;
        }
        if slot.empty || !slot.has_stats {
            painter.text(
                Pos2::new(r.center().x, r.center().y + 10.0 * zoom),
                Align2::CENTER_CENTER,
                if slot.empty { "Empty" } else { "New game" },
                theme::font_regular(12.5 * zoom),
                theme::FAINT,
            );
            return;
        }
        if !slot.saved.is_empty() {
            painter.text(
                Pos2::new(r.right() - 14.0 * zoom, top),
                Align2::RIGHT_CENTER,
                &slot.saved,
                theme::font_regular(11.5 * zoom),
                theme::DIM,
            );
        }
        let soft = if lifted { theme::FAINT } else { theme::SOFT };
        let dim = if lifted { theme::FAINT } else { theme::DIM };
        let lines: [(String, egui::FontId, Color32); 4] = [
            (
                format!("Level {} · {} XP", slot.level, format_thousands(slot.xp)),
                theme::font_regular(13.0 * zoom),
                ink,
            ),
            (
                format!("{} certifications", slot.certifications),
                theme::font_regular(12.0 * zoom),
                soft,
            ),
            (
                format!("{} work orders", slot.work_orders),
                theme::font_regular(12.0 * zoom),
                soft,
            ),
            (
                if slot.run_in_progress {
                    format!("{} played · Facility run in progress", slot.playtime)
                } else {
                    format!("{} played", slot.playtime)
                },
                theme::font_regular(12.0 * zoom),
                dim,
            ),
        ];
        let max_w = r.width() - 28.0 * zoom;
        for (i, (text, font, color)) in lines.into_iter().enumerate() {
            let y = r.top() + (48.0 + 18.0 * i as f32) * zoom;
            painter
                .with_clip_rect(Rect::from_min_max(Pos2::new(x, r.top()), Pos2::new(x + max_w, r.bottom())))
                .text(Pos2::new(x, y), Align2::LEFT_CENTER, text, font, color);
        }
    }
}

/// A painted back arrow (the Saves page is laid out by hand, at its own zoom).
fn paint_back(painter: &egui::Painter, ctx: &egui::Context, r: Rect, enabled: bool, zoom: f32) -> bool {
    let hovered = enabled && ctx.input(|i| i.pointer.hover_pos().map(|p| r.contains(p)).unwrap_or(false));
    let clicked = hovered && ctx.input(|i| i.pointer.primary_clicked());
    if hovered {
        painter.rect_filled(r, CornerRadius::same((5.0 * zoom) as u8), Color32::from_rgb(0x35, 0x35, 0x35));
        ctx.set_cursor_icon(CursorIcon::PointingHand);
    }
    let c = r.center();
    let s = 5.0 * zoom;
    painter.add(egui::Shape::line(
        vec![Pos2::new(c.x + s * 0.5, c.y - s), Pos2::new(c.x - s * 0.5, c.y), Pos2::new(c.x + s * 0.5, c.y + s)],
        Stroke::new(1.7 * zoom, if hovered { theme::INK } else { theme::SOFT }),
    ));
    clicked
}

/// A painted segmented switch. Returns the index clicked when it is not the current one.
#[allow(clippy::too_many_arguments)]
fn paint_segmented(
    painter: &egui::Painter,
    ctx: &egui::Context,
    r: Rect,
    labels: &[&str],
    widths: &[f32],
    allowed: &[bool],
    current: usize,
    enabled: bool,
    zoom: f32,
    id: &str,
) -> Option<usize> {
    painter.rect_filled(r, CornerRadius::same((6.0 * zoom) as u8), theme::LIST_BG);
    let mut starts = Vec::new();
    let mut x = r.left() + 2.0 * zoom;
    for w in widths {
        starts.push(x);
        x += w * zoom;
    }
    let cur = current.min(labels.len() - 1);
    let ix = ctx.animate_value_with_time(egui::Id::new((id, "x")), starts[cur], theme::motion(0.18));
    let iw = ctx.animate_value_with_time(egui::Id::new((id, "w")), widths[cur] * zoom, theme::motion(0.18));
    painter.rect_filled(
        Rect::from_min_size(Pos2::new(ix, r.top() + 2.0 * zoom), Vec2::new(iw, r.height() - 4.0 * zoom)),
        CornerRadius::same((4.0 * zoom) as u8),
        theme::PANEL,
    );
    let hover = ctx.input(|i| i.pointer.hover_pos());
    let pressed = ctx.input(|i| i.pointer.primary_clicked());
    let mut clicked = None;
    for (i, l) in labels.iter().enumerate() {
        let cell = Rect::from_min_size(Pos2::new(starts[i], r.top()), Vec2::new(widths[i] * zoom, r.height()));
        let ok = enabled && allowed[i];
        let hovered = ok && hover.map(|p| cell.contains(p)).unwrap_or(false);
        let on = i == cur;
        let color = if !ok {
            theme::FAINT
        } else if on {
            theme::INK
        } else if hovered {
            theme::SOFT
        } else {
            theme::DIM
        };
        let font = if on { theme::font_semibold(12.0 * zoom) } else { theme::font_regular(12.0 * zoom) };
        painter.text(cell.center(), Align2::CENTER_CENTER, *l, font, color);
        if hovered {
            ctx.set_cursor_icon(CursorIcon::PointingHand);
            if pressed && !on {
                clicked = Some(i);
            }
        }
    }
    clicked
}

/// A painted text link; underlined on hover.
fn paint_link(painter: &egui::Painter, ctx: &egui::Context, r: Rect, text: &str, enabled: bool, zoom: f32) -> bool {
    let hovered = enabled && ctx.input(|i| i.pointer.hover_pos().map(|p| r.contains(p)).unwrap_or(false));
    let color = if !enabled { theme::FAINT } else if hovered { theme::INK } else { theme::SOFT };
    let g = painter.layout_no_wrap(text.to_string(), theme::font_regular(12.0 * zoom), color);
    let pos = Pos2::new(r.left(), r.center().y - g.size().y * 0.5);
    let w = g.size().x;
    let h = g.size().y;
    painter.galley(pos, g, color);
    if hovered {
        painter.line_segment(
            [Pos2::new(pos.x, pos.y + h), Pos2::new(pos.x + w, pos.y + h)],
            Stroke::new(1.0, color),
        );
        ctx.set_cursor_icon(CursorIcon::PointingHand);
    }
    hovered && ctx.input(|i| i.pointer.primary_clicked())
}

/// A painted checkbox with its label; the whole rect is the hit area.
fn paint_check(painter: &egui::Painter, ctx: &egui::Context, r: Rect, on: bool, label: &str, enabled: bool, zoom: f32) -> bool {
    let hovered = enabled && ctx.input(|i| i.pointer.hover_pos().map(|p| r.contains(p)).unwrap_or(false));
    let s = 16.0 * zoom;
    let b = Rect::from_min_size(Pos2::new(r.left(), r.center().y - s * 0.5), Vec2::splat(s));
    let cr = CornerRadius::same((3.0 * zoom) as u8);
    if on {
        painter.rect_filled(b, cr, if enabled { theme::ACCENT } else { theme::FAINT });
        theme::draw_checkmark(painter, b, theme::BG, 2.0 * zoom);
    } else {
        painter.rect_stroke(
            b,
            cr,
            Stroke::new(1.5 * zoom, if hovered { theme::SOFT } else { Color32::from_rgb(0x8A, 0x8A, 0x8A) }),
            StrokeKind::Inside,
        );
    }
    painter.text(
        Pos2::new(b.right() + 8.0 * zoom, r.center().y),
        Align2::LEFT_CENTER,
        label,
        theme::font_regular(13.0 * zoom),
        if enabled { theme::SOFT } else { theme::FAINT },
    );
    if hovered {
        ctx.set_cursor_icon(CursorIcon::PointingHand);
    }
    hovered && ctx.input(|i| i.pointer.primary_clicked())
}

#[allow(clippy::too_many_arguments)]
fn paint_btn(
    painter: &egui::Painter,
    ctx: &egui::Context,
    r: Rect,
    text: &str,
    primary: bool,
    active: bool,
    enabled: bool,
    danger: bool,
    zoom: f32,
) -> bool {
    let hovered = enabled && ctx.input(|i| i.pointer.hover_pos().map(|p| r.contains(p)).unwrap_or(false));
    let clicked = enabled && hovered && ctx.input(|i| i.pointer.primary_clicked());
    let fill = if !enabled {
        Color32::from_rgb(50, 50, 50)
    } else if primary {
        if hovered { Color32::WHITE } else { theme::ACCENT }
    } else if hovered {
        Color32::from_rgb(76, 76, 76)
    } else {
        theme::CARD_RAISED
    };
    let edge = if !enabled {
        Color32::from_rgb(72, 72, 72)
    } else if danger {
        theme::DANGER
    } else if active {
        theme::INK
    } else {
        fill
    };
    let ink = if !enabled {
        theme::FAINT
    } else if primary {
        theme::ON_ACCENT
    } else if danger {
        theme::DANGER
    } else {
        theme::INK
    };
    let rad = CornerRadius::same((6.0 * zoom) as u8);
    let r = if hovered && ctx.input(|i| i.pointer.primary_down()) { r.shrink(1.0) } else { r };
    painter.rect_filled(r, rad, fill);
    if edge != fill {
        painter.rect_stroke(r, rad, Stroke::new(1.4 * zoom, edge), StrokeKind::Inside);
    }
    painter.text(r.center(), Align2::CENTER_CENTER, text, theme::font_semibold(13.0 * zoom), ink);
    if hovered {
        ctx.set_cursor_icon(CursorIcon::PointingHand);
    }
    clicked
}

fn draw_hold_delete(
    painter: &egui::Painter,
    ctx: &egui::Context,
    r: Rect,
    fill_frac: f64,
    held: bool,
    zoom: f32,
) {
    let hovered = ctx.input(|i| i.pointer.hover_pos().map(|p| r.contains(p)).unwrap_or(false));
    let rad = CornerRadius::same((6.0 * zoom) as u8);
    let bg = if held || hovered {
        Color32::from_rgb(76, 76, 76)
    } else {
        theme::CARD_RAISED
    };
    painter.rect_filled(r, rad, bg);
    let edge_x = r.left() + r.width() * fill_frac.clamp(0.0, 1.0) as f32;
    if fill_frac > 0.0 {
        let filled_r = Rect::from_min_max(r.min, Pos2::new(edge_x, r.max.y));
        painter.with_clip_rect(filled_r).rect_filled(r, rad, theme::DANGER);
    }
    painter.rect_stroke(r, rad, Stroke::new(1.4 * zoom, theme::DANGER), StrokeKind::Inside);
    // Split label clip: red over unfilled, black over filled.
    let unfilled_r = Rect::from_min_max(Pos2::new(edge_x, r.min.y), r.max);
    painter
        .with_clip_rect(unfilled_r)
        .text(r.center(), Align2::CENTER_CENTER, "Hold to delete", theme::font_semibold(13.0 * zoom), theme::DANGER);
    if fill_frac > 0.0 {
        let filled_r = Rect::from_min_max(r.min, Pos2::new(edge_x, r.max.y));
        painter
            .with_clip_rect(filled_r)
            .text(r.center(), Align2::CENTER_CENTER, "Hold to delete", theme::font_semibold(13.0 * zoom), theme::BLACK_INK);
    }
    if hovered {
        ctx.set_cursor_icon(CursorIcon::PointingHand);
    }
}


const CARD_H_SAVES: f32 = 124.0;

fn tail_lines(text: &str, max: usize) -> Vec<String> {
    let mut lines: Vec<String> = text
        .replace('\r', "")
        .split('\n')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .collect();
    if lines.len() > max {
        lines.drain(..lines.len() - max);
    }
    lines
}

fn shorten(s: &str, max: usize) -> String {
    let chars: Vec<char> = s.chars().collect();
    if chars.len() <= max || max < 16 {
        s.to_string()
    } else {
        let head: String = chars[..12].iter().collect();
        let tail: String = chars[chars.len() - (max - 15)..].iter().collect();
        format!("{head}...{tail}")
    }
}

fn format_thousands(n: i64) -> String {
    let s = n.abs().to_string();
    let mut out = String::new();
    for (i, ch) in s.chars().rev().enumerate() {
        if i > 0 && i % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    if n < 0 {
        out.push('-');
    }
    out.chars().rev().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hold_fill_fills_and_drains() {
        assert!((HoldFill::step(0.0, true, 2.5) - 0.5).abs() < 1e-6);
        assert!(HoldFill::complete(HoldFill::step(0.5, true, 2.5)));
        assert!(!HoldFill::complete(HoldFill::step(0.0, true, 4.9)));
        assert_eq!(HoldFill::step(1.0, false, 1.0), 0.0);
        assert_eq!(HoldFill::step(0.5, true, f64::NAN), 0.5);
    }

    #[test]
    fn format_thousands_works() {
        assert_eq!(format_thousands(0), "0");
        assert_eq!(format_thousands(999), "999");
        assert_eq!(format_thousands(1234567), "1,234,567");
    }
}
