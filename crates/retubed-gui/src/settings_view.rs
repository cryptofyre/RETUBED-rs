use crate::backend::{open_path, LaunchEnv};
use crate::recomp_settings::{
    index_of_f32, index_of_i32, GpuRisk, RecompSettingsDoc, ADDITIONAL_LIGHT_LABELS,
    ADDITIONAL_LIGHT_OPTIONS, ANISOTROPIC_LABELS, BARREL_MAX, BARREL_MIN, CAMERA_SHAKE_LABELS,
    COLOR_LUT_LABELS, CONTACT_COMPLIANCE_LABELS, EYE_LABELS, FINGER_TRACKING_LABELS, FOVEATION_LABELS, FOV_MAX, FOV_MIN,
    FRAME_CAP_LABELS, FRAME_CAP_OPTIONS, HAPTIC_GAIN_MAX, HAPTIC_GAIN_MIN, HAPTIC_GAIN_STEP,
    HAPTIC_RENDER_MODE_LABELS, HAPTIC_UPDATE_MODE_LABELS, HDR_LABELS, JOB_WORKER_LABELS,
    JOB_WORKER_OPTIONS, LENS_LABELS, LOD_LABELS,
    LOD_SCALES, MESH_LOD_LABELS, MESH_LOD_THRESHOLDS, MIRROR_EYE_LABELS, MOTION_BLUR_LABELS,
    MSAA_LABELS, MSAA_OPTIONS, MUZZLE_LIGHTING_LABELS, PHYSICS_QUALITY_LABELS,
    PHYSICS_RATE_CAP_LABELS, PHYSICS_RATE_CAP_OPTIONS, PROP_CARRY_LABELS, RENDER_SCALES,
    RENDER_SCALE_LABELS, SMOOTHNESS_MAX, SMOOTHNESS_MIN, SPECTATOR_MSAA_LABELS,
    SPECTATOR_MSAA_OPTIONS, SPECTATOR_RESOLUTION_LABELS, SPECTATOR_RESOLUTION_OPTIONS,
    TEXTURE_QUALITY_LABELS, WEAPON_VFX_LABELS, WINDOW_MODE_LABELS,
};
use crate::theme;
use eframe::egui::{
    self, Align, Color32, CornerRadius, Frame, Layout, Margin, RichText, ScrollArea, Stroke, Ui,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsTab {
    Graphics,
    Display,
    Haptics,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsAction {
    None,
    Back,
    PlaySafeGraphics,
}

pub struct SettingsViewState {
    pub doc: RecompSettingsDoc,
    pub tab: SettingsTab,
    pub status: String,
    pub status_kind: StatusKind,
    pub confirm_reset_all: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatusKind {
    Neutral,
    Saved,
    Error,
}

impl Default for SettingsViewState {
    fn default() -> Self {
        Self {
            doc: RecompSettingsDoc::default(),
            tab: SettingsTab::Graphics,
            status: String::new(),
            status_kind: StatusKind::Neutral,
            confirm_reset_all: false,
        }
    }
}

impl SettingsViewState {
    pub fn open(&mut self, env: &LaunchEnv) {
        self.confirm_reset_all = false;
        self.reload(env);
    }

    pub fn reload(&mut self, env: &LaunchEnv) {
        self.doc = RecompSettingsDoc::load(env);
        if let Some(ref err) = self.doc.corrupt_error {
            self.status = err.clone();
            self.status_kind = StatusKind::Error;
        } else if self.doc.exists {
            self.status = "Loaded recomp_settings.json.".into();
            self.status_kind = StatusKind::Neutral;
        } else {
            self.status = "Using default settings (file will be created on change).".into();
            self.status_kind = StatusKind::Neutral;
        }
    }

    fn save_after_change(&mut self) {
        match self.doc.save() {
            Ok(()) => {
                self.status = "Saved — applies next launch.".into();
                self.status_kind = StatusKind::Saved;
            }
            Err(e) => {
                self.status = e;
                self.status_kind = StatusKind::Error;
            }
        }
    }

    pub fn ui(&mut self, ui: &mut Ui, env: &LaunchEnv, game_built: bool) -> SettingsAction {
        let mut action = SettingsAction::None;

        // Top header bar
        ui.horizontal(|ui| {
            ui.add_space(-8.0);
            ui.spacing_mut().item_spacing.x = 6.0;
            if theme::back_button(ui).clicked() {
                action = SettingsAction::Back;
            }
            ui.label(
                RichText::new("Game Settings")
                    .font(theme::font_semibold(20.0))
                    .color(theme::INK),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 12.0;
                if theme::small_button(ui, "Reload", true, false).clicked() {
                    self.confirm_reset_all = false;
                    self.reload(env);
                }
                if theme::link_button(ui, "Open folder", 12.0, theme::DIM, true).clicked() {
                    let target = if self.doc.dir.is_dir() {
                        self.doc.dir.clone()
                    } else if let Some(parent) = self.doc.dir.parent().filter(|p| p.is_dir()) {
                        parent.to_path_buf()
                    } else {
                        let _ = std::fs::create_dir_all(&self.doc.dir);
                        self.doc.dir.clone()
                    };
                    open_path(&target);
                }
            });
        });
        ui.label(
            RichText::new(
                "Edits recomp_settings.json only — your saves and Vault are never touched. Changes apply on next launch.",
            )
            .font(theme::font_regular(12.0))
            .color(theme::DIM),
        );
        ui.add_space(8.0);

        // Warning / recovery banner
        if let Some(banner_act) = self.render_warning_banner(ui, game_built) {
            action = banner_act;
        }

        // Tab bar
        let tab_idx = match self.tab {
            SettingsTab::Graphics => 0,
            SettingsTab::Display => 1,
            SettingsTab::Haptics => 2,
        };
        if let Some(next) = theme::segmented(
            ui,
            "recomp_settings_tab",
            &["Graphics", "Display & Spectator", "Haptics & Physics"],
            tab_idx,
        ) {
            self.confirm_reset_all = false;
            self.tab = match next {
                0 => SettingsTab::Graphics,
                1 => SettingsTab::Display,
                _ => SettingsTab::Haptics,
            };
        }
        ui.add_space(8.0);

        // Scrollable body leaving room for bottom action bar
        let footer_h = 44.0;
        let body_h = (ui.available_height() - footer_h).max(160.0);
        let mut changed = false;

        ScrollArea::vertical()
            .id_salt("recomp_settings_scroll")
            .max_height(body_h)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.set_width(ui.available_width() - 6.0);
                match self.tab {
                    SettingsTab::Graphics => changed |= self.render_graphics_tab(ui),
                    SettingsTab::Display => changed |= self.render_display_tab(ui),
                    SettingsTab::Haptics => changed |= self.render_haptics_tab(ui),
                }
                ui.add_space(8.0);
            });

        if changed {
            self.confirm_reset_all = false;
            self.save_after_change();
        }

        // Bottom action bar
        ui.add_space(4.0);
        let (sep, _) = ui.allocate_exact_size(egui::Vec2::new(ui.available_width(), 1.0), egui::Sense::hover());
        ui.painter().line_segment(
            [sep.left_center(), sep.right_center()],
            Stroke::new(1.0, theme::LINE),
        );
        ui.add_space(8.0);

        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            let can_reset_gfx =
                !self.doc.settings.graphics_are_default() || self.doc.corrupt_error.is_some();
            if theme::small_button(ui, "Reset graphics", can_reset_gfx, false)
                .on_hover_text("Restore Quest graphics defaults. Your saves, Vault, and other settings are not touched.")
                .clicked()
            {
                self.confirm_reset_all = false;
                match self.doc.reset_graphics_and_save() {
                    Ok(()) => {
                        self.status =
                            "Graphics reset to Quest defaults — your saves were not touched.".into();
                        self.status_kind = StatusKind::Saved;
                    }
                    Err(e) => {
                        self.status = e;
                        self.status_kind = StatusKind::Error;
                    }
                }
            }

            if self.confirm_reset_all {
                if theme::small_button_colored(
                    ui,
                    "Confirm reset all",
                    true,
                    false,
                    theme::DANGER_SOFT,
                )
                .clicked()
                {
                    self.confirm_reset_all = false;
                    match self.doc.reset_all_and_save() {
                        Ok(()) => {
                            self.status =
                                "All RETUBED settings reset — your saves were not touched.".into();
                            self.status_kind = StatusKind::Saved;
                        }
                        Err(e) => {
                            self.status = e;
                            self.status_kind = StatusKind::Error;
                        }
                    }
                }
                if theme::small_button(ui, "Cancel", true, false).clicked() {
                    self.confirm_reset_all = false;
                }
            } else if theme::small_button_colored(
                ui,
                "Reset all settings",
                true,
                false,
                theme::DANGER_SOFT,
            )
            .on_hover_text("Reset recomp_settings.json to defaults. Your saves and Vault are never touched.")
            .clicked()
            {
                self.confirm_reset_all = true;
            }

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let col = match self.status_kind {
                    StatusKind::Neutral => theme::DIM,
                    StatusKind::Saved => theme::OK_GREEN,
                    StatusKind::Error => theme::DANGER_SOFT,
                };
                ui.add(
                    egui::Label::new(
                        RichText::new(&self.status)
                            .font(theme::font_regular(11.5))
                            .color(col),
                    )
                    .truncate(),
                )
                .on_hover_text(self.doc.path.display().to_string());
            });
        });

        action
    }

    fn render_warning_banner(&mut self, ui: &mut Ui, game_built: bool) -> Option<SettingsAction> {
        let pending_crash = self.doc.has_pending_boot_crash();
        let (severe, msg) = if let Some(ref err) = self.doc.corrupt_error {
            (
                true,
                format!("{err} Reset graphics to recover without touching your saves."),
            )
        } else if pending_crash {
            (
                true,
                "The previous start did not finish cleanly with custom graphics settings. Reset graphics or launch in Safe Graphics mode — your saves are safe.".to_string(),
            )
        } else {
            match self.doc.settings.gpu_risk() {
                GpuRisk::Extreme(m) => (true, m),
                GpuRisk::High(m) => (false, m),
                GpuRisk::Normal => return None,
            }
        };

        let stroke_col = if severe { theme::DANGER } else { theme::AMBER };
        let fill_col = if severe {
            Color32::from_rgb(0x3A, 0x2B, 0x2B)
        } else {
            Color32::from_rgb(0x38, 0x33, 0x28)
        };
        let mut out = None;

        Frame::new()
            .fill(fill_col)
            .stroke(Stroke::new(1.0, stroke_col))
            .corner_radius(CornerRadius::same(6))
            .inner_margin(Margin::symmetric(12, 8))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(
                    RichText::new(&msg)
                        .font(theme::font_regular(12.0))
                        .color(if severe {
                            theme::DANGER_SOFT
                        } else {
                            theme::AMBER
                        }),
                );
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    if theme::small_button(ui, "Reset graphics", true, false).clicked() {
                        self.confirm_reset_all = false;
                        match self.doc.reset_safe_recovery_and_save() {
                            Ok(()) => {
                                self.status =
                                    "Safe Quest defaults & Borderless restored — your saves were not touched."
                                        .into();
                                self.status_kind = StatusKind::Saved;
                            }
                            Err(e) => {
                                self.status = e;
                                self.status_kind = StatusKind::Error;
                            }
                        }
                    }
                    if game_built
                        && theme::small_button(ui, "Play (Safe Graphics)", true, false).clicked()
                    {
                        out = Some(SettingsAction::PlaySafeGraphics);
                    }
                });
            });
        ui.add_space(8.0);
        out
    }

    fn render_graphics_tab(&mut self, ui: &mut Ui) -> bool {
        let mut changed = false;
        let s = &mut self.doc.settings;

        theme::list_heading(ui, "Core Quality", "", None);
        theme::list_row(ui, "Render Scale", "", |ui| {
            let idx = index_of_f32(RENDER_SCALES, s.render_scale, 1);
            let step = theme::stepper(
                ui,
                "gs_render_scale",
                RENDER_SCALE_LABELS[idx],
                96.0,
                idx > 0,
                idx + 1 < RENDER_SCALES.len(),
                true,
            );
            if step != 0 {
                let next = (idx as i32 + step).clamp(0, (RENDER_SCALES.len() - 1) as i32) as usize;
                s.render_scale = RENDER_SCALES[next];
                changed = true;
            }
        });
        theme::list_row(ui, "Anti-Aliasing", "", |ui| {
            let idx = index_of_i32(MSAA_OPTIONS, s.msaa, 1);
            if let Some(next) =
                theme::segmented_compact(ui, "gs_msaa", MSAA_LABELS, idx, true)
            {
                s.msaa = MSAA_OPTIONS[next];
                changed = true;
            }
        });
        theme::list_row(ui, "Texture Quality", "world textures", |ui| {
            let idx = (s.texture_quality as usize).min(TEXTURE_QUALITY_LABELS.len() - 1);
            if let Some(next) =
                theme::segmented_compact(ui, "gs_tex_qual", TEXTURE_QUALITY_LABELS, idx, true)
                    .or(None)
            {
                s.texture_quality = next as i32;
                changed = true;
            }
        });
        theme::list_row(ui, "LOD Distance", "", |ui| {
            let idx = index_of_f32(LOD_SCALES, s.lod_bias_scale, 0);
            let step = theme::stepper(
                ui,
                "gs_lod",
                LOD_LABELS[idx],
                88.0,
                idx > 0,
                idx + 1 < LOD_SCALES.len(),
                true,
            );
            if step != 0 {
                let next = (idx as i32 + step).clamp(0, (LOD_SCALES.len() - 1) as i32) as usize;
                s.lod_bias_scale = LOD_SCALES[next];
                changed = true;
            }
        });
        theme::list_row(ui, "Anisotropic Filtering", "", |ui| {
            let idx = (s.anisotropic as usize).min(1);
            if let Some(next) =
                theme::segmented_compact(ui, "gs_aniso", ANISOTROPIC_LABELS, idx, true)
            {
                s.anisotropic = next as i32;
                changed = true;
            }
        });
        theme::list_row(ui, "Foveated Rendering", "", |ui| {
            let idx = (s.foveation as usize).min(FOVEATION_LABELS.len() - 1);
            if let Some(next) =
                theme::segmented_compact(ui, "gs_foveation", FOVEATION_LABELS, idx, true)
            {
                s.foveation = next as i32;
                changed = true;
            }
        });
        theme::list_row(ui, "Foveation Follows Eyes", "", |ui| {
            let enabled = s.foveation > 0;
            if theme::switch(ui, &mut s.foveation_eye_tracking, enabled).changed() {
                changed = true;
            }
        });

        ui.add_space(12.0);
        theme::list_heading(ui, "Advanced PCVR", "", None);
        theme::list_row(ui, "HDR Precision", "", |ui| {
            let idx = usize::from(s.hdr_64_bit);
            if let Some(next) = theme::segmented_compact(ui, "gs_hdr", HDR_LABELS, idx, true) {
                s.hdr_64_bit = next == 1;
                changed = true;
            }
        });
        theme::list_row(ui, "Color LUT", "", |ui| {
            let idx = usize::from(s.color_lut_64);
            if let Some(next) =
                theme::segmented_compact(ui, "gs_lut", COLOR_LUT_LABELS, idx, true)
            {
                s.color_lut_64 = next == 1;
                changed = true;
            }
        });
        theme::list_row(ui, "Mesh Detail", "", |ui| {
            let idx = index_of_f32(MESH_LOD_THRESHOLDS, s.mesh_lod_threshold, 0);
            if let Some(next) =
                theme::segmented_compact(ui, "gs_mesh_lod", MESH_LOD_LABELS, idx, true)
            {
                s.mesh_lod_threshold = MESH_LOD_THRESHOLDS[next];
                changed = true;
            }
        });
        theme::list_row(ui, "Per-Object Lights", "", |ui| {
            let idx = index_of_i32(ADDITIONAL_LIGHT_OPTIONS, s.max_additional_lights, 0);
            if let Some(next) =
                theme::segmented_compact(ui, "gs_lights", ADDITIONAL_LIGHT_LABELS, idx, true)
            {
                s.max_additional_lights = ADDITIONAL_LIGHT_OPTIONS[next];
                changed = true;
            }
        });
        theme::list_row(ui, "Soft Particles", "", |ui| {
            if theme::switch(ui, &mut s.soft_particles, true).changed() {
                changed = true;
            }
        });
        theme::list_row(ui, "RT Reflections", "", |ui| {
            if theme::switch(ui, &mut s.realtime_reflection_probes, true).changed() {
                changed = true;
            }
        });
        theme::list_row(ui, "Weapon VFX", "", |ui| {
            let idx = (s.weapon_vfx_mode as usize).min(WEAPON_VFX_LABELS.len() - 1);
            if let Some(next) =
                theme::segmented_compact(ui, "gs_wpn_vfx", WEAPON_VFX_LABELS, idx, true)
            {
                s.weapon_vfx_mode = next as i32;
                changed = true;
            }
        });
        theme::list_row(ui, "Muzzle Light", "", |ui| {
            let idx = (s.muzzle_lighting_mode as usize).min(MUZZLE_LIGHTING_LABELS.len() - 1);
            if let Some(next) =
                theme::segmented_compact(ui, "gs_muzzle_light", MUZZLE_LIGHTING_LABELS, idx, true)
            {
                s.muzzle_lighting_mode = next as i32;
                changed = true;
            }
        });

        changed
    }

    fn render_display_tab(&mut self, ui: &mut Ui) -> bool {
        let mut changed = false;
        let s = &mut self.doc.settings;

        theme::list_heading(ui, "Desktop Window", "", None);
        theme::list_row(ui, "Window Mode", "", |ui| {
            let idx = (s.window_mode as usize).min(WINDOW_MODE_LABELS.len() - 1);
            if let Some(next) =
                theme::segmented_compact(ui, "gs_win_mode", WINDOW_MODE_LABELS, idx, true)
            {
                s.window_mode = next as i32;
                changed = true;
            }
        });
        theme::list_row(ui, "Mirror Eye", "", |ui| {
            let idx = match s.mirror_eye {
                0 => 1,
                1 => 2,
                _ => 0,
            };
            if let Some(next) =
                theme::segmented_compact(ui, "gs_mirror_eye", MIRROR_EYE_LABELS, idx, true)
            {
                s.mirror_eye = match next {
                    1 => 0,
                    2 => 1,
                    _ => -1,
                };
                changed = true;
            }
        });
        theme::list_row(ui, "VSync", "", |ui| {
            if theme::switch(ui, &mut s.vsync, true).changed() {
                changed = true;
            }
        });

        ui.add_space(12.0);
        theme::list_heading(ui, "Spectator Camera", "", None);
        theme::list_row(ui, "Spectator Camera", "", |ui| {
            if theme::switch(ui, &mut s.spectator, true).changed() {
                changed = true;
            }
        });

        let spec = s.spectator;
        theme::list_row(ui, "Render Resolution", "", |ui| {
            let idx = index_of_i32(SPECTATOR_RESOLUTION_OPTIONS, s.spectator_resolution, 1);
            let step = theme::stepper(
                ui,
                "gs_spec_res",
                SPECTATOR_RESOLUTION_LABELS[idx],
                72.0,
                idx > 0,
                idx + 1 < SPECTATOR_RESOLUTION_OPTIONS.len(),
                spec,
            );
            if step != 0 {
                let next = (idx as i32 + step)
                    .clamp(0, (SPECTATOR_RESOLUTION_OPTIONS.len() - 1) as i32)
                    as usize;
                s.spectator_resolution = SPECTATOR_RESOLUTION_OPTIONS[next];
                changed = true;
            }
        });
        theme::list_row(ui, "Spectator AA", "", |ui| {
            let idx = index_of_i32(SPECTATOR_MSAA_OPTIONS, s.spectator_msaa, 0);
            if let Some(next) =
                theme::segmented_compact(ui, "gs_spec_msaa", SPECTATOR_MSAA_LABELS, idx, spec)
            {
                s.spectator_msaa = SPECTATOR_MSAA_OPTIONS[next];
                changed = true;
            }
        });
        theme::list_row(ui, "Frame Cap", "", |ui| {
            let idx = index_of_i32(FRAME_CAP_OPTIONS, s.spectator_frame_cap, 1);
            let step = theme::stepper(
                ui,
                "gs_frame_cap",
                FRAME_CAP_LABELS[idx],
                82.0,
                idx > 0,
                idx + 1 < FRAME_CAP_OPTIONS.len(),
                spec,
            );
            if step != 0 {
                let next =
                    (idx as i32 + step).clamp(0, (FRAME_CAP_OPTIONS.len() - 1) as i32) as usize;
                s.spectator_frame_cap = FRAME_CAP_OPTIONS[next];
                changed = true;
            }
        });
        theme::list_row(ui, "Eye", "", |ui| {
            let idx = (s.eye as usize).min(EYE_LABELS.len() - 1);
            if let Some(next) = theme::segmented_compact(ui, "gs_eye", EYE_LABELS, idx, spec) {
                s.eye = next as i32;
                changed = true;
            }
        });
        theme::list_row(ui, "Lens", "", |ui| {
            let idx = (s.lens as usize).min(LENS_LABELS.len() - 1);
            if let Some(next) = theme::segmented_compact(ui, "gs_lens", LENS_LABELS, idx, spec) {
                s.lens = next as i32;
                changed = true;
            }
        });
        theme::list_row(ui, "Smoothness", "", |ui| {
            let lbl = format!("{:.0}", s.smoothness);
            let step = theme::stepper(
                ui,
                "gs_smoothness",
                &lbl,
                56.0,
                s.smoothness > SMOOTHNESS_MIN,
                s.smoothness < SMOOTHNESS_MAX,
                spec,
            );
            if step != 0 {
                s.smoothness = (s.smoothness + step as f32 * 5.0).clamp(SMOOTHNESS_MIN, SMOOTHNESS_MAX);
                changed = true;
            }
        });
        theme::list_row(ui, "FOV", "", |ui| {
            let lbl = format!("{:.0}°", s.fov);
            let step = theme::stepper(
                ui,
                "gs_fov",
                &lbl,
                56.0,
                s.fov > FOV_MIN,
                s.fov < FOV_MAX,
                spec,
            );
            if step != 0 {
                s.fov = (s.fov + step as f32 * 5.0).clamp(FOV_MIN, FOV_MAX);
                changed = true;
            }
        });
        theme::list_row(ui, "Barrel Strength", "", |ui| {
            let enabled = spec && s.lens == 1;
            let lbl = format!("{:.0}", s.barrel_strength);
            let step = theme::stepper(
                ui,
                "gs_barrel",
                &lbl,
                56.0,
                s.barrel_strength > BARREL_MIN,
                s.barrel_strength < BARREL_MAX,
                enabled,
            );
            if step != 0 {
                s.barrel_strength =
                    (s.barrel_strength + step as f32 * 5.0).clamp(BARREL_MIN, BARREL_MAX);
                changed = true;
            }
        });
        theme::list_row(ui, "Motion Blur", "", |ui| {
            let idx = (s.motion_blur_level as usize).min(MOTION_BLUR_LABELS.len() - 1);
            if let Some(next) =
                theme::segmented_compact(ui, "gs_mb", MOTION_BLUR_LABELS, idx, spec)
            {
                s.motion_blur_level = next as i32;
                changed = true;
            }
        });
        theme::list_row(ui, "Camera Shake", "", |ui| {
            let idx = (s.camera_shake_level as usize).min(CAMERA_SHAKE_LABELS.len() - 1);
            if let Some(next) =
                theme::segmented_compact(ui, "gs_shake", CAMERA_SHAKE_LABELS, idx, spec)
            {
                s.camera_shake_level = next as i32;
                changed = true;
            }
        });
        theme::list_row(ui, "Bloom", "", |ui| {
            if theme::switch(ui, &mut s.bloom, spec).changed() {
                changed = true;
            }
        });
        theme::list_row(ui, "Chromatic Aberration", "", |ui| {
            if theme::switch(ui, &mut s.chromatic_aberration, spec).changed() {
                changed = true;
            }
        });
        theme::list_row(ui, "Film Grain", "", |ui| {
            if theme::switch(ui, &mut s.film_grain, spec).changed() {
                changed = true;
            }
        });
        theme::list_row(ui, "Depth of Field", "", |ui| {
            if theme::switch(ui, &mut s.depth_of_field, spec).changed() {
                changed = true;
            }
        });
        theme::list_row(ui, "Screen Effects", "", |ui| {
            if theme::switch(ui, &mut s.screen_effects, spec).changed() {
                changed = true;
            }
        });

        changed
    }

    fn render_haptics_tab(&mut self, ui: &mut Ui) -> bool {
        let mut changed = false;
        let s = &mut self.doc.settings;

        theme::list_heading(ui, "Haptics & Input", "", None);
        theme::list_row(ui, "Weapon Haptics", "", |ui| {
            if theme::switch(ui, &mut s.mechanical_haptics, true).changed() {
                changed = true;
            }
        });
        theme::list_row(ui, "Trigger Clicks", "", |ui| {
            if theme::switch(ui, &mut s.trigger_clicks, true).changed() {
                changed = true;
            }
        });
        theme::list_row(ui, "Haptic Strength", "", |ui| {
            let lbl = format!("{:.0}%", s.haptic_gain);
            let step = theme::stepper(
                ui,
                "gs_haptic_gain",
                &lbl,
                64.0,
                s.haptic_gain > HAPTIC_GAIN_MIN,
                s.haptic_gain < HAPTIC_GAIN_MAX,
                true,
            );
            if step != 0 {
                s.haptic_gain = (s.haptic_gain + step as f32 * HAPTIC_GAIN_STEP)
                    .clamp(HAPTIC_GAIN_MIN, HAPTIC_GAIN_MAX);
                changed = true;
            }
        });
        theme::list_row(ui, "Haptic Mode", "", |ui| {
            let idx = (s.haptic_render_mode as usize).min(HAPTIC_RENDER_MODE_LABELS.len() - 1);
            if let Some(next) =
                theme::segmented_compact(ui, "gs_haptic_mode", HAPTIC_RENDER_MODE_LABELS, idx, true)
            {
                s.haptic_render_mode = next as i32;
                changed = true;
            }
        });
        theme::list_row(ui, "Haptic Rate", "", |ui| {
            let idx = (s.haptic_update_mode as usize).min(HAPTIC_UPDATE_MODE_LABELS.len() - 1);
            if let Some(next) =
                theme::segmented_compact(ui, "gs_haptic_rate", HAPTIC_UPDATE_MODE_LABELS, idx, true)
            {
                s.haptic_update_mode = next as i32;
                changed = true;
            }
        });
        theme::list_row(ui, "Finger Tracking", "", |ui| {
            let idx = (s.finger_tracking as usize).min(FINGER_TRACKING_LABELS.len() - 1);
            if let Some(next) =
                theme::segmented_compact(ui, "gs_fingers", FINGER_TRACKING_LABELS, idx, true)
            {
                s.finger_tracking = next as i32;
                changed = true;
            }
        });

        ui.add_space(12.0);
        theme::list_heading(ui, "Physics", "", None);
        theme::list_row(ui, "Physics Rate", "", |ui| {
            let idx = index_of_i32(PHYSICS_RATE_CAP_OPTIONS, s.physics_rate_cap, 0);
            if let Some(next) =
                theme::segmented_compact(ui, "gs_phys_rate", PHYSICS_RATE_CAP_LABELS, idx, true)
            {
                s.physics_rate_cap = PHYSICS_RATE_CAP_OPTIONS[next];
                changed = true;
            }
        });
        theme::list_row(ui, "Physics Quality", "", |ui| {
            let idx = (s.physics_solver_quality as usize).min(PHYSICS_QUALITY_LABELS.len() - 1);
            if let Some(next) =
                theme::segmented_compact(ui, "gs_phys_qual", PHYSICS_QUALITY_LABELS, idx, true)
            {
                s.physics_solver_quality = next as i32;
                changed = true;
            }
        });
        theme::list_row(ui, "Prop Carry", "", |ui| {
            let idx = (s.prop_carry_mode as usize).min(PROP_CARRY_LABELS.len() - 1);
            if let Some(next) =
                theme::segmented_compact(ui, "gs_prop_carry", PROP_CARRY_LABELS, idx, true)
            {
                s.prop_carry_mode = next as i32;
                changed = true;
            }
        });
        theme::list_row(ui, "Contact Handling", "", |ui| {
            let idx = (s.contact_compliance_mode as usize).min(CONTACT_COMPLIANCE_LABELS.len() - 1);
            if let Some(next) = theme::segmented_compact(
                ui,
                "gs_contact_comp",
                CONTACT_COMPLIANCE_LABELS,
                idx,
                true,
            ) {
                s.contact_compliance_mode = next as i32;
                changed = true;
            }
        });

        ui.add_space(12.0);
        theme::list_heading(ui, "Performance & Loading", "", None);
        theme::list_row(ui, "Fast Loading", "", |ui| {
            if theme::switch(ui, &mut s.fast_loading, true).changed() {
                changed = true;
            }
        });
        theme::list_row(ui, "Job Workers", "", |ui| {
            let idx = index_of_i32(JOB_WORKER_OPTIONS, s.job_worker_count, 0);
            if let Some(next) =
                theme::segmented_compact(ui, "gs_job_workers", JOB_WORKER_LABELS, idx, true)
            {
                s.job_worker_count = JOB_WORKER_OPTIONS[next];
                changed = true;
            }
        });

        changed
    }
}
