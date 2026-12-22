use crate::backend::{ModItem, ModSettingsData, ModsSummary, PluginSettingEntry};
use crate::theme;
use eframe::egui::{
    self, Align, Color32, CornerRadius, CursorIcon, Frame, Key, Layout, Margin, Pos2, Rect,
    ScrollArea, Sense, Stroke, StrokeKind, Ui, Vec2,
};
use rfd::FileDialog;
use std::collections::{BTreeMap, HashSet};
use std::path::PathBuf;

pub enum ModsAction {
    SwitchMaster(bool),
    ToggleConsole(bool),
    ToggleMod { id: String, on: bool },
    MoveMod { id: String, dir: &'static str },
    ToggleOption { id: String, option: String, on: bool },
    InstallFiles(Vec<PathBuf>),
    RequestUninstall(String),
    OpenFolder,
    OpenSettings(String),
    UpdateMod(String),
    UpdateAll,
    UndoUpdate(String),
    Back,
    SaveSettings { id: String, changes: Vec<(String, String)> },
    CancelSettings,
}

#[derive(Default)]
pub struct ModsViewState {
    pub summary: ModsSummary,
    pub items: Vec<ModItem>,
    pub selected_id: Option<String>,
    pub show_notes: bool,
    pub busy: bool,
    pub status_line: String,
    pub status_tooltip: String,
    pub updates_stamp: String,
}

impl ModsViewState {
    pub fn apply_response(&mut self, summary: Option<ModsSummary>, items: Option<Vec<ModItem>>, select: Option<&str>) {
        if let Some(s) = summary {
            self.summary = s;
        }
        if let Some(list) = items {
            let keep = select
                .map(str::to_string)
                .or_else(|| self.selected_id.clone());
            self.items = list;
            if let Some(id) = keep {
                if self.items.iter().any(|it| it.id == id) {
                    self.selected_id = Some(id);
                } else {
                    self.selected_id = None;
                }
            }
        }
    }

    pub fn current(&self) -> Option<&ModItem> {
        let id = self.selected_id.as_deref()?;
        self.items.iter().find(|i| i.id == id)
    }

    pub fn find(&self, id: &str) -> Option<&ModItem> {
        self.items.iter().find(|i| i.id == id)
    }

    pub fn say(&mut self, text: &str, summary: Option<String>) {
        let lines: Vec<&str> = text
            .split('\n')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .collect();
        if let Some(sum) = summary {
            self.status_line = sum;
            self.status_tooltip = lines.join("\n");
        } else if lines.is_empty() {
            self.status_line.clear();
            self.status_tooltip.clear();
        } else if lines.len() == 1 {
            self.status_line = lines[0].to_string();
            self.status_tooltip.clear();
        } else {
            self.status_line = format!("{} Point here for {} more.", lines[0], lines.len() - 1);
            self.status_tooltip = lines.join("\n");
        }
    }

    pub fn updates_ready(&self) -> usize {
        let mut groups = HashSet::new();
        for m in &self.items {
            if let Some(ref u) = m.update {
                if u.can_update && u.problem.is_empty() {
                    let g = if m.group.is_empty() { &m.id } else { &m.group };
                    groups.insert(g.as_str());
                }
            }
        }
        groups.len()
    }
}

const ROW_H: f32 = 36.0;

pub fn render_mods(ui: &mut Ui, state: &mut ModsViewState) -> Option<ModsAction> {
    let mut action: Option<ModsAction> = None;
    let enabled = !state.busy;
    let updates_ready = state.updates_ready();

    // Header row: Mods  [Update all]          [Console window]  [Mods on]
    ui.horizontal(|ui| {
        ui.add_space(-8.0);
        ui.spacing_mut().item_spacing.x = 6.0;
        if theme::back_button(ui).clicked() && enabled {
            action = Some(ModsAction::Back);
        }
        ui.label(
            egui::RichText::new("Mods")
                .font(theme::font_semibold(20.0))
                .color(theme::INK),
        );
        if updates_ready > 1 {
            ui.add_space(6.0);
            if theme::small_button(ui, "Update all", enabled, false)
                .on_hover_text("Install every mod update.")
                .clicked()
            {
                action = Some(ModsAction::UpdateAll);
            }
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let mut master = state.summary.on;
            if theme::switch(ui, &mut master, enabled).changed() {
                action = Some(ModsAction::SwitchMaster(master));
            }
            ui.label(egui::RichText::new("Mods on").font(theme::font_regular(13.0)).color(theme::SOFT));
            if state.summary.on {
                if let Some(con_val) = state.summary.console {
                    ui.add_space(10.0);
                    let mut con = con_val;
                    if theme::retubed_checkbox(ui, &mut con, "Console window", enabled, theme::SOFT)
                        .on_hover_text("Shows the BepInEx log in its own window while the game runs.")
                        .changed()
                    {
                        action = Some(ModsAction::ToggleConsole(con));
                    }
                }
            }
        });
    });

    ui.add_space(10.0);

    // Keyboard shortcuts when list is active
    if enabled && !ui.ctx().egui_wants_keyboard_input() {
        if let Some(cur) = state.current().cloned() {
            if ui.ctx().input(|i| i.key_pressed(Key::Space)) {
                action = Some(ModsAction::ToggleMod {
                    id: cur.id,
                    on: !cur.enabled,
                });
            } else if ui.ctx().input(|i| (i.modifiers.ctrl || i.modifiers.alt) && i.key_pressed(Key::ArrowUp)) && cur.can_up {
                action = Some(ModsAction::MoveMod {
                    id: cur.id,
                    dir: "up",
                });
            } else if ui.ctx().input(|i| (i.modifiers.ctrl || i.modifiers.alt) && i.key_pressed(Key::ArrowDown)) && cur.can_down {
                action = Some(ModsAction::MoveMod {
                    id: cur.id,
                    dir: "down",
                });
            } else if ui.ctx().input(|i| i.key_pressed(Key::Delete)) {
                action = Some(ModsAction::RequestUninstall(cur.id));
            }
        }
    }

    // Framed list box (#222222, 6 rows visible)
    let list_h = ROW_H * 6.0 + 2.0;
    Frame::new()
        .fill(theme::LIST_BG)
        .stroke(Stroke::new(1.0, theme::EDGE_DIM))
        .corner_radius(CornerRadius::same(6))
        .inner_margin(Margin::same(1))
        .show(ui, |ui| {
            ui.set_min_height(list_h);
            ui.set_width(ui.available_width());
            if state.items.is_empty() {
                ui.allocate_ui_with_layout(
                    Vec2::new(ui.available_width(), list_h),
                    Layout::centered_and_justified(egui::Direction::TopDown),
                    |ui| {
                        ui.label(
                            egui::RichText::new(
                                "No mods installed. Press Install... or drop BepInEx plugins and Quest mods here.\n\nMods are unsupported. Turn mods off and check again before you report a problem.",
                            )
                            .font(theme::font_regular(12.5))
                            .color(theme::DIM),
                        );
                    },
                );
            } else {
                ScrollArea::vertical()
                    .id_salt("mods_list_scroll")
                    .max_height(list_h)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        let items_snapshot = state.items.clone();
                        for it in &items_snapshot {
                            let selected = state.selected_id.as_deref() == Some(it.id.as_str());
                            let (row_rect, row_resp) = ui.allocate_exact_size(
                                Vec2::new(ui.available_width(), ROW_H),
                                if enabled { Sense::click() } else { Sense::hover() },
                            );
                            let painter = ui.painter();
                            let bg = if selected {
                                theme::ROW_SEL
                            } else if row_resp.hovered() && enabled {
                                Color32::from_rgb(0x2D, 0x2D, 0x2D)
                            } else {
                                theme::LIST_BG
                            };
                            let h = theme::hover_t(ui, &row_resp);
                            let bg = if selected {
                                bg
                            } else {
                                theme::mix(theme::LIST_BG, Color32::from_rgb(0x30, 0x30, 0x30), h)
                            };
                            let painter = ui.painter();
                            painter.rect_filled(row_rect.shrink(1.0), CornerRadius::same(4), bg);

                            // Checkbox
                            let box_sz = 16.0;
                            let bx = row_rect.left() + 12.0;
                            let by = row_rect.center().y - box_sz * 0.5;
                            let box_rect = Rect::from_min_size(Pos2::new(bx, by), Vec2::splat(box_sz));
                            theme::draw_checkbox(ui, box_rect, it.enabled, enabled, false, row_resp.id);
                            let painter = ui.painter();

                            // Kind pill tag on right
                            let kind_lbl = if it.kind == "quest" { "Quest" } else { "BepInEx" };
                            let tag_g = painter.layout_no_wrap(
                                kind_lbl.to_string(),
                                theme::font_regular(10.0),
                                theme::DIM,
                            );
                            let tag_w = tag_g.size().x;
                            let tag_rect = Rect::from_min_size(
                                Pos2::new(row_rect.right() - 14.0 - tag_w, row_rect.center().y - 8.0),
                                Vec2::new(tag_w, 16.0),
                            );
                            painter.galley(
                                Pos2::new(
                                    tag_rect.center().x - tag_g.size().x * 0.5,
                                    tag_rect.center().y - tag_g.size().y * 0.5,
                                ),
                                tag_g,
                                theme::DIM,
                            );

                            // Short state or update state
                            let (state_text, state_color) = if !it.state.is_empty() {
                                (
                                    it.state.as_str(),
                                    if it.has_problem() { theme::AMBER } else { theme::DIM },
                                )
                            } else if let Some(ref u) = it.update {
                                (
                                    u.state.as_str(),
                                    if !u.problem.is_empty() { theme::DIM } else { theme::SOFT },
                                )
                            } else {
                                ("", theme::DIM)
                            };
                            let mut right_limit = tag_rect.left() - 10.0;
                            if !state_text.is_empty() {
                                let sg = painter.layout_no_wrap(
                                    state_text.to_string(),
                                    theme::font_regular(11.0),
                                    state_color,
                                );
                                let sw = sg.size().x.min(180.0);
                                let sx = right_limit - sw;
                                painter
                                    .with_clip_rect(Rect::from_min_max(
                                        Pos2::new(sx, row_rect.top()),
                                        Pos2::new(right_limit, row_rect.bottom()),
                                    ))
                                    .galley(
                                        Pos2::new(sx, row_rect.center().y - sg.size().y * 0.5),
                                        sg,
                                        state_color,
                                    );
                                right_limit = sx - 10.0;
                            }

                            // Name + version
                            let x_start = row_rect.left() + 40.0;
                            let ver_str = if it.version.is_empty() {
                                "-".to_string()
                            } else {
                                format!("v{}", it.version)
                            };
                            let vg = painter.layout_no_wrap(ver_str, theme::font_regular(11.0), theme::DIM);
                            let name_color = if it.enabled { theme::INK } else { theme::DIM };
                            let ng = painter.layout_no_wrap(
                                it.name.clone(),
                                theme::font_regular(13.0),
                                name_color,
                            );
                            let max_nw = (right_limit - x_start - vg.size().x - 6.0).max(40.0);
                            let nw = ng.size().x.min(max_nw);
                            painter
                                .with_clip_rect(Rect::from_min_max(
                                    Pos2::new(x_start, row_rect.top()),
                                    Pos2::new(x_start + nw, row_rect.bottom()),
                                ))
                                .galley(
                                    Pos2::new(x_start, row_rect.center().y - ng.size().y * 0.5),
                                    ng,
                                    name_color,
                                );
                            let vx = x_start + nw + 5.0;
                            if vx < right_limit {
                                painter
                                    .with_clip_rect(Rect::from_min_max(
                                        Pos2::new(vx, row_rect.top()),
                                        Pos2::new(right_limit, row_rect.bottom()),
                                    ))
                                    .galley(
                                        Pos2::new(vx, row_rect.center().y - vg.size().y * 0.5),
                                        vg,
                                        theme::DIM,
                                    );
                            }

                            if row_resp.clicked() && enabled {
                                let click_x = row_resp
                                    .interact_pointer_pos()
                                    .map(|p| p.x - row_rect.left())
                                    .unwrap_or(999.0);
                                if click_x < 30.0 {
                                    action = Some(ModsAction::ToggleMod {
                                        id: it.id.clone(),
                                        on: !it.enabled,
                                    });
                                } else {
                                    if state.selected_id.as_deref() != Some(it.id.as_str()) {
                                        state.show_notes = false;
                                    }
                                    state.selected_id = Some(it.id.clone());
                                }
                            }
                            if enabled && row_resp.hovered() {
                                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                            }
                        }
                    });
            }
        });

    ui.add_space(6.0);

    // Detail header + contextual small buttons
    let quest_count = state.items.iter().filter(|i| i.kind == "quest").count();
    let cur_opt = state.current().cloned();
    ui.horizontal(|ui| {
        if let Some(ref cur) = cur_opt {
            if !cur.author.is_empty() {
                ui.label(
                    egui::RichText::new(format!("by {}", cur.author))
                        .font(theme::font_regular(11.5))
                        .color(theme::DIM),
                );
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let is_quest_order = cur.kind == "quest" && quest_count > 1;
                if is_quest_order {
                    if theme::small_button(ui, "Down", enabled && cur.can_down, false)
                        .on_hover_text("Change the load order. Ctrl+Up and Ctrl+Down work too.")
                        .clicked()
                    {
                        action = Some(ModsAction::MoveMod {
                            id: cur.id.clone(),
                            dir: "down",
                        });
                    }
                    if theme::small_button(ui, "Up", enabled && cur.can_up, false)
                        .on_hover_text("Change the load order. Ctrl+Up and Ctrl+Down work too.")
                        .clicked()
                    {
                        action = Some(ModsAction::MoveMod {
                            id: cur.id.clone(),
                            dir: "up",
                        });
                    }
                }
                if cur.kind == "bepinex" && cur.mod_type == "plugin" {
                    if theme::small_button(ui, "Settings", enabled, false)
                        .on_hover_text("Change this mod's settings.")
                        .clicked()
                    {
                        action = Some(ModsAction::OpenSettings(cur.id.clone()));
                    }
                }
                if let Some(ref u) = cur.update {
                    if u.can_update && !u.version.is_empty() {
                        if theme::small_button(ui, "Update", enabled, false)
                            .on_hover_text(format!("Install version {}. Undo update puts this version back.", u.version))
                            .clicked()
                        {
                            action = Some(ModsAction::UpdateMod(cur.id.clone()));
                        }
                    } else if !u.undo.is_empty() {
                        if theme::small_button(ui, "Undo update", enabled, false)
                            .on_hover_text(format!("Put version {} back.", u.undo))
                            .clicked()
                        {
                            action = Some(ModsAction::UndoUpdate(cur.id.clone()));
                        }
                    }
                    if !u.version.is_empty() {
                        if theme::small_button(ui, "Notes", enabled, state.show_notes)
                            .on_hover_text(format!("What is new in version {}.", u.version))
                            .clicked()
                        {
                            state.show_notes = !state.show_notes;
                        }
                    }
                }
            });
        } else {
            ui.set_min_height(25.0);
        }
    });

    // Order rule + scrollable details
    let is_quest_multi = cur_opt
        .as_ref()
        .map(|c| c.kind == "quest" && quest_count > 1)
        .unwrap_or(false);
    if is_quest_multi {
        ui.label(
            egui::RichText::new(
                "When two Quest mods change the same thing, the lower one in the list wins. When both add something new with the same name, the upper one keeps it.",
            )
            .font(theme::font_regular(11.0))
            .color(theme::DIM),
        );
    }

    let detail_h = if is_quest_multi { 62.0 } else { 88.0 };
    ScrollArea::vertical()
        .id_salt("mods_detail_scroll")
        .max_height(detail_h)
        .min_scrolled_height(detail_h)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            if let Some(ref cur) = cur_opt {
                if state.show_notes {
                    if let Some(ref u) = cur.update {
                        ui.label(
                            egui::RichText::new(format!("What is new in {}", u.version))
                                .font(theme::font_semibold(12.0))
                                .color(theme::INK),
                        );
                        ui.label(
                            egui::RichText::new(if u.notes.is_empty() {
                                "Its release has no notes."
                            } else {
                                &u.notes
                            })
                            .font(theme::font_regular(12.0))
                            .color(if u.notes.is_empty() { theme::DIM } else { theme::SOFT }),
                        );
                    }
                } else {
                    let mut wrote = false;
                    let kind_text = if cur.kind == "quest" && cur.mod_type == "hdog" {
                        "Prebuilt Quest module"
                    } else if cur.mod_type == "patcher" {
                        "BepInEx patcher"
                    } else if cur.mod_type == "library" {
                        "Library for other plugins"
                    } else {
                        ""
                    };
                    if !kind_text.is_empty() {
                        ui.label(egui::RichText::new(kind_text).size(11.5).color(theme::DIM));
                        wrote = true;
                    }
                    for p in &cur.problems {
                        ui.label(egui::RichText::new(p).size(12.0).color(theme::AMBER));
                        wrote = true;
                    }
                    if !cur.note.is_empty() {
                        ui.label(egui::RichText::new(&cur.note).size(12.0).color(theme::INK));
                        wrote = true;
                    }
                    if let Some(ref u) = cur.update {
                        if !u.note.is_empty() {
                            let c = if !u.problem.is_empty() { theme::AMBER } else { theme::INK };
                            ui.label(egui::RichText::new(&u.note).size(12.0).color(c));
                            wrote = true;
                        }
                    }
                    for c in &cur.conflicts {
                        ui.label(egui::RichText::new(c).size(12.0).color(theme::INK));
                        wrote = true;
                    }
                    for w in &cur.warnings {
                        ui.label(egui::RichText::new(w).size(12.0).color(theme::INK));
                        wrote = true;
                    }
                    if !cur.description.is_empty() {
                        ui.label(egui::RichText::new(&cur.description).size(12.0).color(theme::SOFT));
                    } else if !wrote {
                        ui.label(egui::RichText::new("No description.").size(12.0).color(theme::DIM));
                    }
                    if !cur.used_by_text.is_empty() {
                        ui.label(egui::RichText::new(&cur.used_by_text).size(12.0).color(theme::SOFT));
                    }
                    if !cur.shares.is_empty() {
                        ui.label(
                            egui::RichText::new(format!(
                                "Shares a file with {}. They are turned on, off, and uninstalled together.",
                                cur.shares_text()
                            ))
                            .size(12.0)
                            .color(theme::SOFT),
                        );
                    }
                }
            }
        });

    // Quest mod options
    if let Some(ref cur) = cur_opt {
        if !cur.options.is_empty() {
            ui.horizontal_wrapped(|ui| {
                for opt in &cur.options {
                    let mut val = opt.on;
                    let col = if !opt.why.is_empty() {
                        theme::AMBER
                    } else {
                        theme::SOFT
                    };
                    let tip = format!(
                        "{}{}{}",
                        opt.description,
                        if !opt.description.is_empty() && !opt.why.is_empty() {
                            " "
                        } else {
                            ""
                        },
                        opt.why
                    );
                    let resp = theme::retubed_checkbox(ui, &mut val, &opt.name, enabled && opt.available, col);
                    if !tip.trim().is_empty() {
                        let _ = resp.clone().on_hover_text(tip.trim());
                    }
                    if resp.changed() {
                        action = Some(ModsAction::ToggleOption {
                            id: cur.id.clone(),
                            option: opt.id.clone(),
                            on: val,
                        });
                    }
                }
            });
        }
    }

    ui.add_space(6.0);

    // Bottom buttons
    ui.horizontal(|ui| {
        ui.add_enabled_ui(enabled, |ui| {
            if theme::retubed_button(ui, "Install...", true, 92.0).clicked() {
                if let Some(files) = FileDialog::new()
                    .set_title("Install mods")
                    .add_filter("Mods", &["dll", "zip", "h3mod", "hdog"])
                    .add_filter("All files", &["*"])
                    .pick_files()
                {
                    action = Some(ModsAction::InstallFiles(files));
                }
            }
            let can_un = state.current().is_some();
            ui.add_enabled_ui(can_un, |ui| {
                if theme::retubed_button(ui, "Uninstall", false, 88.0).clicked() {
                    if let Some(cur) = state.current() {
                        action = Some(ModsAction::RequestUninstall(cur.id.clone()));
                    }
                }
            });
            if theme::retubed_button(ui, "Open mods folder", false, 120.0).clicked() {
                action = Some(ModsAction::OpenFolder);
            }

        });
    });

    ui.add_space(4.0);
    let resp = ui.label(
        egui::RichText::new(&state.status_line)
            .font(theme::font_regular(11.5))
            .color(theme::DIM),
    );
    if !state.status_tooltip.is_empty() {
        resp.on_hover_text(&state.status_tooltip);
    }

    action
}

// --------------------------------------------------------------------------- Plugin Settings View

pub struct ModSettingsState {
    pub data: ModSettingsData,
    pub values: BTreeMap<String, String>,
    pub initial: BTreeMap<String, String>,
    pub busy: bool,
    pub status: String,
    pub status_problem: bool,
}

impl ModSettingsState {
    pub fn from_data(data: ModSettingsData) -> Self {
        let mut values = BTreeMap::new();
        for e in &data.entries {
            values.insert(e.key_ref.clone(), e.value.clone());
        }
        let initial = values.clone();
        let status = data.note.clone();
        Self {
            data,
            values,
            initial,
            busy: false,
            status,
            status_problem: false,
        }
    }

    pub fn changed_pairs(&self) -> Vec<(String, String)> {
        self.data
            .entries
            .iter()
            .filter(|e| !e.readonly)
            .filter_map(|e| {
                let cur = self.values.get(&e.key_ref)?;
                let init = self.initial.get(&e.key_ref)?;
                if cur != init {
                    Some((e.key_ref.clone(), cur.clone()))
                } else {
                    None
                }
            })
            .collect()
    }

    pub fn apply_defaults(&mut self) {
        for e in &self.data.entries {
            if !e.readonly {
                if let Some(ref def) = e.default {
                    self.values.insert(e.key_ref.clone(), def.clone());
                }
            }
        }
    }
}

pub fn number_ok(kind: &str, value: &str, low: &str, high: &str) -> bool {
    let s = value.trim();
    if kind == "int" && s.parse::<i64>().is_err() {
        return false;
    }
    let Ok(v) = s.parse::<f64>() else {
        return false;
    };
    if !v.is_finite() {
        return false;
    }
    if let Ok(lo) = low.parse::<f64>() {
        if v < lo {
            return false;
        }
    }
    if let Ok(hi) = high.parse::<f64>() {
        if v > hi {
            return false;
        }
    }
    true
}

pub fn render_mod_settings(ui: &mut Ui, st: &mut ModSettingsState) -> Option<ModsAction> {
    let mut action = None;
    let enabled = !st.busy;

    ui.label(
        egui::RichText::new("Settings")
            .font(theme::font_semibold(26.0))
            .color(theme::INK),
    );
    let sub = if st.data.version.is_empty() {
        st.data.name.clone()
    } else {
        format!("{}  v{}", st.data.name, st.data.version)
    };
    let sub_r = ui.label(
        egui::RichText::new(sub)
            .font(theme::font_regular(12.0))
            .color(theme::DIM),
    );
    if !st.data.file.is_empty() {
        sub_r.on_hover_text(&st.data.file);
    }

    ui.add_space(8.0);

    let frame_h = 270.0;
    Frame::new()
        .fill(theme::LIST_BG)
        .stroke(Stroke::new(1.0, theme::EDGE))
        .inner_margin(Margin::same(10))
        .show(ui, |ui| {
            ui.set_min_height(frame_h - 20.0);
            ui.set_width(ui.available_width());
            if st.data.entries.is_empty() {
                ui.allocate_ui_with_layout(
                    Vec2::new(ui.available_width(), frame_h - 20.0),
                    Layout::centered_and_justified(egui::Direction::TopDown),
                    |ui| {
                        ui.label(
                            egui::RichText::new(&st.data.message)
                                .font(theme::font_regular(12.5))
                                .color(theme::DIM),
                        );
                    },
                );
            } else {
                ScrollArea::vertical()
                    .id_salt("mod_settings_scroll")
                    .max_height(frame_h - 20.0)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let entries = st.data.entries.clone();
                        let mut last_section: Option<&str> = None;
                        for entry in &entries {
                            if last_section != Some(entry.section.as_str()) {
                                if last_section.is_some() {
                                    ui.add_space(8.0);
                                }
                                last_section = Some(entry.section.as_str());
                                if !entry.section.is_empty() {
                                    ui.label(
                                        egui::RichText::new(&entry.section)
                                            .font(theme::font_semibold(12.0))
                                            .color(theme::DIM),
                                    );
                                    ui.add_space(2.0);
                                }
                            }
                            render_setting_row(ui, entry, &mut st.values, enabled);
                            if !entry.description.is_empty() {
                                ui.label(
                                    egui::RichText::new(&entry.description)
                                        .font(theme::font_regular(11.0))
                                        .color(theme::DIM),
                                );
                            }
                            ui.add_space(8.0);
                        }
                        if !st.data.more.is_empty() {
                            ui.label(
                                egui::RichText::new(&st.data.more)
                                    .font(theme::font_regular(11.0))
                                    .color(theme::DIM),
                            );
                        }
                    });
            }
        });

    ui.add_space(10.0);

    ui.horizontal(|ui| {
        if !st.data.entries.is_empty() {
            ui.add_enabled_ui(enabled && st.data.can_save, |ui| {
                if theme::retubed_button(ui, "Save", true, 88.0).clicked() {
                    action = Some(ModsAction::SaveSettings {
                        id: st.data.id.clone(),
                        changes: st.changed_pairs(),
                    });
                }
            });
            ui.add_enabled_ui(enabled, |ui| {
                if theme::retubed_button(ui, "Cancel", false, 88.0).clicked() {
                    action = Some(ModsAction::CancelSettings);
                }
            });
            let has_defaults = st
                .data
                .entries
                .iter()
                .any(|e| e.default.is_some() && !e.readonly);
            ui.add_enabled_ui(enabled && st.data.can_save && has_defaults, |ui| {
                if theme::retubed_button(ui, "Defaults", false, 92.0)
                    .on_hover_text("Set every value to its default. Nothing is saved until you press Save.")
                    .clicked()
                {
                    st.apply_defaults();
                }
            });
        } else {
            ui.add_enabled_ui(enabled, |ui| {
                if theme::retubed_button(ui, "Back", false, 88.0).clicked() {
                    action = Some(ModsAction::CancelSettings);
                }
            });
        }
    });

    ui.add_space(4.0);
    ui.label(
        egui::RichText::new(&st.status)
            .font(theme::font_regular(11.5))
            .color(if st.status_problem {
                theme::AMBER
            } else {
                theme::DIM
            }),
    );

    action
}

fn render_setting_row(
    ui: &mut Ui,
    entry: &PluginSettingEntry,
    values: &mut BTreeMap<String, String>,
    enabled: bool,
) {
    let val = values
        .entry(entry.key_ref.clone())
        .or_insert_with(|| entry.value.clone());
    let editable = enabled && !entry.readonly;
    let lbl_color = if entry.readonly { theme::DIM } else { theme::INK };

    ui.horizontal(|ui| {
        let lbl_resp = ui.allocate_ui_with_layout(
            Vec2::new(172.0, 24.0),
            Layout::left_to_right(Align::Center),
            |ui| {
                ui.label(
                    egui::RichText::new(&entry.key)
                        .font(theme::font_regular(12.5))
                        .color(lbl_color),
                );
            },
        );
        if let Some(ref def) = entry.default {
            let tip = if def.is_empty() {
                "Default: empty".to_string()
            } else {
                format!("Default: {def}")
            };
            let _ = lbl_resp.response.on_hover_text(tip);
        }

        let ed_w = (ui.available_width() - 4.0).max(120.0);
        if entry.kind == "bool" {
            let mut b = val.eq_ignore_ascii_case("true");
            if theme::retubed_checkbox(ui, &mut b, "", editable, theme::INK).changed() {
                *val = if b { "true" } else { "false" }.to_string();
            }
        } else if entry.kind == "choice" && !entry.choices.is_empty() {
            ui.add_enabled_ui(editable, |ui| {
                egui::ComboBox::from_id_salt(&entry.key_ref)
                    .width(ed_w)
                    .selected_text(val.as_str())
                    .show_ui(ui, |ui| {
                        for c in &entry.choices {
                            ui.selectable_value(val, c.clone(), c);
                        }
                    });
            });
        } else if entry.kind == "folder" {
            let text_w = if editable { (ed_w - 78.0).max(80.0) } else { ed_w };
            ui.add_enabled(
                editable,
                egui::TextEdit::singleline(val).desired_width(text_w),
            );
            if editable && theme::small_button(ui, "Browse...", true, false).clicked() {
                if let Some(dir) = FileDialog::new()
                    .set_title(format!("Choose the folder for {}.", entry.key))
                    .pick_folder()
                {
                    *val = dir.to_string_lossy().into_owned();
                }
            }
        } else {
            let is_num = entry.kind == "int" || entry.kind == "number";
            let ok = !is_num || number_ok(&entry.kind, val, &entry.low, &entry.high);
            let text_col = if entry.readonly {
                theme::DIM
            } else if ok {
                theme::INK
            } else {
                theme::AMBER
            };
            ui.add_enabled(
                editable,
                egui::TextEdit::singleline(val)
                    .desired_width(ed_w)
                    .text_color(text_col),
            );
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn number_validation_matches_mods_view() {
        assert!(number_ok("int", "42", "0", "100"));
        assert!(!number_ok("int", "3.5", "0", "100"));
        assert!(!number_ok("int", "101", "0", "100"));
        assert!(number_ok("number", "0.75", "0", "1"));
        assert!(!number_ok("number", "-0.1", "0", "1"));
        assert!(!number_ok("number", "NaN", "", ""));
    }
}
