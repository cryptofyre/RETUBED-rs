use eframe::egui::{
    self, Align2, Color32, CornerRadius, CursorIcon, FontData, FontDefinitions, FontFamily, FontId,
    Pos2, Response, Sense, Shadow, Stroke, StrokeKind, Ui, Vec2,
};
use std::path::PathBuf;
use std::sync::Arc;

// Exact RETUBED dark monochrome palette matching Retubed.cs / SavesView.cs / ModsView.cs.
pub const BG: Color32 = Color32::from_rgb(0x2B, 0x2B, 0x2B);
pub const PANEL: Color32 = Color32::from_rgb(0x3C, 0x3C, 0x3C);
pub const PANEL_HOVER: Color32 = Color32::from_rgb(0x4C, 0x4C, 0x4C);
pub const PANEL_DOWN: Color32 = Color32::from_rgb(0x32, 0x32, 0x32);
pub const CARD_FILL: Color32 = Color32::from_rgb(0x36, 0x36, 0x36);
pub const CARD_OFF: Color32 = Color32::from_rgb(0x2F, 0x2F, 0x2F);
pub const CARD_RAISED: Color32 = Color32::from_rgb(0x3E, 0x3E, 0x3E);
pub const LIST_BG: Color32 = Color32::from_rgb(0x22, 0x22, 0x22);
pub const ROW_SEL: Color32 = Color32::from_rgb(0x3E, 0x3E, 0x3E);
pub const EDGE: Color32 = Color32::from_rgb(0x62, 0x62, 0x62);
pub const EDGE_DIM: Color32 = Color32::from_rgb(0x46, 0x46, 0x46);
pub const LINE_OVER: Color32 = Color32::from_rgb(0xA0, 0xA0, 0xA0);
pub const INK: Color32 = Color32::from_rgb(0xEC, 0xEC, 0xEC);
pub const SOFT: Color32 = Color32::from_rgb(0xCE, 0xCE, 0xCE);
pub const DIM: Color32 = Color32::from_rgb(0x96, 0x96, 0x96);
pub const DIM_DISABLED: Color32 = Color32::from_rgb(0x5C, 0x5C, 0x5C);
pub const FAINT: Color32 = Color32::from_rgb(0x69, 0x69, 0x69);
pub const ACCENT: Color32 = Color32::from_rgb(0xE4, 0xE4, 0xE4);
pub const ACCENT_HOVER: Color32 = Color32::WHITE;
pub const ON_ACCENT: Color32 = Color32::from_rgb(0x1E, 0x1E, 0x1E);
pub const PROGRESS_FILL: Color32 = Color32::from_rgb(0xD6, 0xD6, 0xD6);
pub const DANGER: Color32 = Color32::from_rgb(0xEB, 0x64, 0x64);
pub const AMBER: Color32 = Color32::from_rgb(0xF0, 0xB4, 0x46);
pub const BLACK_INK: Color32 = Color32::from_rgb(0x14, 0x14, 0x14);

pub const MAIN_W: f32 = 560.0;
pub const MAIN_H: f32 = 448.0;
pub const LOG_H: f32 = 190.0;
pub const MODS_W: f32 = 560.0;
pub const MODS_H: f32 = 500.0;
pub const SAVES_W: f32 = 640.0;
pub const SAVES_H: f32 = 508.0;
pub const CUSTOM_W: f32 = 660.0;
pub const CUSTOM_H: f32 = 560.0;
pub const SETTINGS_W: f32 = 640.0;
pub const SETTINGS_H: f32 = 560.0;
pub const MARGIN_X: f32 = 32.0;

pub fn font_regular(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}

pub fn font_semibold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("semibold".into()))
}

pub fn font_bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("bold".into()))
}

pub fn font_mono(size: f32) -> FontId {
    FontId::new(size, FontFamily::Monospace)
}

/// Build the RETUBED flat dark monochrome `egui::Visuals`.
pub fn visuals() -> egui::Visuals {
    let mut v = egui::Visuals::dark();
    v.override_text_color = Some(INK);
    v.weak_text_color = Some(DIM);
    v.hyperlink_color = SOFT;
    v.panel_fill = BG;
    v.window_fill = CARD_FILL;
    v.window_stroke = Stroke::new(1.0, EDGE);
    v.window_corner_radius = CornerRadius::same(2);
    v.window_shadow = Shadow::NONE;
    v.popup_shadow = Shadow::NONE;
    v.faint_bg_color = PANEL;
    v.extreme_bg_color = LIST_BG;
    v.text_edit_bg_color = Some(LIST_BG);
    v.warn_fg_color = AMBER;
    v.error_fg_color = DANGER;
    v.selection.bg_fill = Color32::from_rgb(0x4E, 0x4E, 0x4E);
    v.selection.stroke = Stroke::new(1.0, INK);

    let r = CornerRadius::ZERO;

    v.widgets.noninteractive.bg_fill = BG;
    v.widgets.noninteractive.weak_bg_fill = BG;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, EDGE);
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, INK);
    v.widgets.noninteractive.corner_radius = r;

    v.widgets.inactive.bg_fill = PANEL;
    v.widgets.inactive.weak_bg_fill = PANEL;
    v.widgets.inactive.bg_stroke = Stroke::new(1.0, EDGE);
    v.widgets.inactive.fg_stroke = Stroke::new(1.0, INK);
    v.widgets.inactive.corner_radius = r;
    v.widgets.inactive.expansion = 0.0;

    v.widgets.hovered.bg_fill = PANEL_HOVER;
    v.widgets.hovered.weak_bg_fill = PANEL_HOVER;
    v.widgets.hovered.bg_stroke = Stroke::new(1.0, SOFT);
    v.widgets.hovered.fg_stroke = Stroke::new(1.0, ACCENT_HOVER);
    v.widgets.hovered.corner_radius = r;
    v.widgets.hovered.expansion = 0.0;

    v.widgets.active.bg_fill = PANEL_DOWN;
    v.widgets.active.weak_bg_fill = PANEL_DOWN;
    v.widgets.active.bg_stroke = Stroke::new(1.0, ACCENT);
    v.widgets.active.fg_stroke = Stroke::new(1.0, ACCENT_HOVER);
    v.widgets.active.corner_radius = r;
    v.widgets.active.expansion = 0.0;

    v.widgets.open.bg_fill = PANEL;
    v.widgets.open.weak_bg_fill = PANEL;
    v.widgets.open.bg_stroke = Stroke::new(1.0, SOFT);
    v.widgets.open.fg_stroke = Stroke::new(1.0, INK);
    v.widgets.open.corner_radius = r;

    v
}

fn load_windows_font(filename: &str) -> Option<Vec<u8>> {
    let windir = std::env::var_os("WINDIR")?;
    let path = PathBuf::from(windir).join("Fonts").join(filename);
    std::fs::read(path).ok()
}

/// Register native Segoe UI / Consolas fonts when present, always guaranteeing
/// `"semibold"` and `"bold"` families exist on all platforms.
pub fn install_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    let default_prop = fonts
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();

    let mut prop_family = Vec::new();
    let mut semi_family = Vec::new();
    let mut bold_family = Vec::new();

    if let Some(bytes) = load_windows_font("segoeui.ttf") {
        fonts
            .font_data
            .insert("segoe_ui".into(), Arc::new(FontData::from_owned(bytes)));
        prop_family.push("segoe_ui".into());
    }
    if let Some(bytes) = load_windows_font("seguisb.ttf") {
        fonts
            .font_data
            .insert("segoe_ui_sb".into(), Arc::new(FontData::from_owned(bytes)));
        semi_family.push("segoe_ui_sb".into());
    }
    if let Some(bytes) = load_windows_font("segoeuib.ttf") {
        fonts
            .font_data
            .insert("segoe_ui_b".into(), Arc::new(FontData::from_owned(bytes)));
        bold_family.push("segoe_ui_b".into());
    }
    if let Some(bytes) = load_windows_font("consola.ttf") {
        fonts
            .font_data
            .insert("consolas".into(), Arc::new(FontData::from_owned(bytes)));
        if let Some(mono) = fonts.families.get_mut(&FontFamily::Monospace) {
            mono.insert(0, "consolas".into());
        }
    }

    for f in &default_prop {
        prop_family.push(f.clone());
    }
    if semi_family.is_empty() {
        semi_family.extend(prop_family.iter().cloned());
    } else {
        semi_family.extend(prop_family.iter().cloned());
    }
    if bold_family.is_empty() {
        bold_family.extend(semi_family.iter().cloned());
    } else {
        bold_family.extend(semi_family.iter().cloned());
    }

    fonts
        .families
        .insert(FontFamily::Proportional, prop_family);
    fonts
        .families
        .insert(FontFamily::Name("semibold".into()), semi_family);
    fonts
        .families
        .insert(FontFamily::Name("bold".into()), bold_family);

    ctx.set_fonts(fonts);
}

/// Apply the RETUBED theme and typography to an `egui::Context`.
pub fn apply(ctx: &egui::Context) {
    install_fonts(ctx);
    ctx.set_visuals(visuals());
    let mut style = (*ctx.global_style()).clone();
    style.spacing.item_spacing = egui::vec2(8.0, 6.0);
    style.spacing.button_padding = egui::vec2(12.0, 6.0);
    style.spacing.interact_size = egui::vec2(38.0, 26.0);
    style.spacing.scroll.bar_width = 8.0;
    ctx.set_global_style(style);
}

/// Rounded 38 px launcher button. The fill eases between its rest and hover shades and the
/// button sinks by a pixel while pressed.
pub fn retubed_button(ui: &mut Ui, text: &str, primary: bool, min_width: f32) -> Response {
    let font = font_semibold(13.5);
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_string(), font.clone(), INK);
    let width = (galley.size().x + 36.0).max(min_width);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 38.0), Sense::click());
    let enabled = ui.is_enabled();
    let hover = hover_t(ui, &resp);
    let down = resp.is_pointer_button_down_on() && enabled;
    let rect = if down { rect.shrink(1.0) } else { rect };

    let (fill, text_color) = if !enabled {
        (Color32::from_rgb(0x33, 0x33, 0x33), FAINT)
    } else if primary {
        (mix(ACCENT, ACCENT_HOVER, hover), ON_ACCENT)
    } else {
        (mix(PANEL, PANEL_HOVER, hover), INK)
    };
    ui.painter().rect_filled(rect, CornerRadius::same(RADIUS), fill);
    ui.painter()
        .text(rect.center(), Align2::CENTER_CENTER, text, font, text_color);
    if enabled && resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    resp
}

/// Compact 28 px rounded button for rows and toolbars.
pub fn small_button(ui: &mut Ui, text: &str, enabled: bool, active: bool) -> Response {
    small_button_colored(ui, text, enabled, active, INK)
}

/// `small_button` with its own text colour (Uninstall, Delete).
pub fn small_button_colored(ui: &mut Ui, text: &str, enabled: bool, active: bool, color: Color32) -> Response {
    let font = font_semibold(12.0);
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_string(), font.clone(), INK);
    let width = (galley.size().x + 24.0).max(48.0);
    let (rect, resp) = ui.allocate_exact_size(
        Vec2::new(width, 28.0),
        if enabled { Sense::click() } else { Sense::hover() },
    );
    let hover = if enabled { hover_t(ui, &resp) } else { 0.0 };
    let rect = if enabled && resp.is_pointer_button_down_on() { rect.shrink(1.0) } else { rect };
    let fill = if !enabled {
        Color32::from_rgb(0x33, 0x33, 0x33)
    } else {
        mix(if active { PANEL_HOVER } else { PANEL }, PANEL_HOVER, hover)
    };
    ui.painter().rect_filled(rect, CornerRadius::same(RADIUS), fill);
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        text,
        font,
        if enabled { color } else { FAINT },
    );
    if enabled && resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    resp
}

/// Borderless hover-underline link matching `Retubed.cs` footer and Options links.
pub fn link_button(ui: &mut Ui, text: &str, size: f32, color: Color32, enabled: bool) -> Response {
    let font = font_regular(size);
    let galley = ui.painter().layout_no_wrap(
        text.to_string(),
        font.clone(),
        if enabled { color } else { DIM_DISABLED },
    );
    let pad = Vec2::new(0.0, 2.0);
    let (rect, resp) = ui.allocate_exact_size(
        galley.size() + pad * 2.0,
        if enabled { Sense::click() } else { Sense::hover() },
    );
    let draw_color = if !enabled {
        DIM_DISABLED
    } else if resp.is_pointer_button_down_on() || resp.hovered() {
        INK
    } else {
        color
    };
    let text_pos = Pos2::new(rect.left(), rect.center().y - galley.size().y * 0.5);
    ui.painter().galley(text_pos, galley.clone(), draw_color);
    if enabled && resp.hovered() {
        let y = rect.bottom() - 1.5;
        ui.painter().line_segment(
            [Pos2::new(rect.left(), y), Pos2::new(rect.right(), y)],
            Stroke::new(1.0, draw_color),
        );
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    resp
}

/// Flat 14×14 dark checkbox with crisp checkmark matching `Retubed.cs`.
pub fn retubed_checkbox(
    ui: &mut Ui,
    checked: &mut bool,
    label: &str,
    enabled: bool,
    label_color: Color32,
) -> Response {
    let font = font_regular(13.0);
    let box_sz = 16.0;
    let gap = if label.is_empty() { 0.0 } else { 8.0 };
    let galley = ui.painter().layout_no_wrap(
        label.to_string(),
        font,
        if enabled { label_color } else { FAINT },
    );
    let w = box_sz + gap + galley.size().x;
    let h = box_sz.max(galley.size().y).max(20.0);
    let (rect, mut resp) = ui.allocate_exact_size(
        Vec2::new(w, h),
        if enabled { Sense::click() } else { Sense::hover() },
    );
    if enabled && resp.clicked() {
        *checked = !*checked;
        resp.mark_changed();
    }

    let box_rect = egui::Rect::from_min_size(
        Pos2::new(rect.left(), rect.center().y - box_sz * 0.5),
        Vec2::splat(box_sz),
    );
    draw_checkbox(ui, box_rect, *checked, enabled, resp.hovered(), resp.id);
    if !label.is_empty() {
        let tpos = Pos2::new(
            box_rect.right() + gap,
            rect.center().y - galley.size().y * 0.5,
        );
        ui.painter()
            .galley(tpos, galley, if enabled { label_color } else { FAINT });
    }
    if enabled && resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    resp
}

pub fn draw_checkmark(painter: &egui::Painter, rect: egui::Rect, color: Color32, width: f32) {
    let p1 = Pos2::new(rect.left() + rect.width() * 0.22, rect.top() + rect.height() * 0.52);
    let p2 = Pos2::new(rect.left() + rect.width() * 0.42, rect.top() + rect.height() * 0.74);
    let p3 = Pos2::new(rect.left() + rect.width() * 0.80, rect.top() + rect.height() * 0.28);
    let stroke = Stroke::new(width, color);
    painter.line_segment([p1, p2], stroke);
    painter.line_segment([p2, p3], stroke);
}

/// Thin 6 px progress bar matching `Retubed.cs` `Bar` control.
pub fn thin_progress_bar(ui: &mut Ui, fraction: Option<f32>, elapsed_secs: f64) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 6.0), Sense::hover());
    ui.painter().rect_filled(rect, CornerRadius::ZERO, PANEL);
    match fraction {
        Some(f) => {
            let clamped = f.clamp(0.0, 1.0);
            if clamped > 0.0 {
                let mut fill = rect;
                fill.max.x = rect.min.x + rect.width() * clamped;
                ui.painter()
                    .rect_filled(fill, CornerRadius::ZERO, PROGRESS_FILL);
            }
        }
        None => {
            let w = rect.width() * 0.20;
            let travel = rect.width() + w;
            let phase = ((elapsed_secs * 180.0) as f32) % travel - w;
            let start_x = (rect.min.x + phase).max(rect.min.x);
            let end_x = (rect.min.x + phase + w).min(rect.max.x);
            if end_x > start_x {
                let fill = egui::Rect::from_min_max(
                    Pos2::new(start_x, rect.min.y),
                    Pos2::new(end_x, rect.max.y),
                );
                ui.painter()
                    .rect_filled(fill, CornerRadius::ZERO, PROGRESS_FILL);
            }
        }
    }
}

// ------------------------------------------------------------------------------------------------
// Motion and the newer widgets of the launcher refresh. Everything here is painted by hand so the
// look matches the design canvas: rounded 5 px corners, fills that ease on hover, a segmented build
// bar, and the cyan-to-violet edge the game draws around a highlighted inventory slot.

pub const RADIUS: u8 = 5;
pub const LINE: Color32 = Color32::from_rgb(0x38, 0x38, 0x38);
pub const ROW_HOVER: Color32 = Color32::from_rgb(0x32, 0x32, 0x32);
pub const OK_GREEN: Color32 = Color32::from_rgb(0x9F, 0xCF, 0x9F);
pub const STAGE_BLUE: Color32 = Color32::from_rgb(0x8F, 0xB0, 0xD6);
pub const DANGER_SOFT: Color32 = Color32::from_rgb(0xF2, 0xA0, 0xA0);
const GLOW_CYAN: Color32 = Color32::from_rgb(0x3F, 0xD4, 0xFF);
const GLOW_WHITE: Color32 = Color32::from_rgb(0xE9, 0xF6, 0xFF);
const GLOW_VIOLET: Color32 = Color32::from_rgb(0xD4, 0x6B, 0xFF);

/// Windows' "Animation effects" setting (Settings > Accessibility > Visual effects). Off means the
/// person asked for less motion: every animation below then jumps to its end.
pub fn reduce_motion() -> bool {
    static CACHE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *CACHE.get_or_init(|| {
        #[cfg(windows)]
        unsafe {
            use windows_sys::Win32::UI::WindowsAndMessaging::{
                SystemParametersInfoW, SPI_GETCLIENTAREAANIMATION,
            };
            let mut on: i32 = 1;
            if SystemParametersInfoW(
                SPI_GETCLIENTAREAANIMATION,
                0,
                &mut on as *mut i32 as *mut core::ffi::c_void,
                0,
            ) != 0
            {
                return on == 0;
            }
        }
        false
    })
}

/// Seconds for an animation, or 0 when motion is reduced.
pub fn motion(secs: f32) -> f32 {
    if reduce_motion() { 0.0 } else { secs }
}

pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgba_unmultiplied(l(a.r(), b.r()), l(a.g(), b.g()), l(a.b(), b.b()), l(a.a(), b.a()))
}

fn with_alpha(c: Color32, a: f32) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), (a.clamp(0.0, 1.0) * 255.0) as u8)
}

/// 0..1, easing toward 1 while the pointer is over `resp`.
pub fn hover_t(ui: &Ui, resp: &Response) -> f32 {
    ui.ctx().animate_bool_with_time_and_easing(
        resp.id.with("hover"),
        resp.hovered() && ui.is_enabled(),
        motion(0.14),
        egui::emath::easing::cubic_out,
    )
}

/// Seconds since the app started, for looping motion (shimmer, spinner, glow).
pub fn now(ui: &Ui) -> f32 {
    if reduce_motion() { 0.0 } else { ui.ctx().input(|i| i.time) as f32 }
}

/// 0..1 over `secs`, counted from the first frame `id` was drawn after a frame it was not. A
/// drawer, menu or checkmark calls this every frame it is shown, and it starts over each time it
/// comes back. (egui's own animate_bool starts at the end value for an id it has not seen.)
pub fn appear_t(ctx: &egui::Context, id: egui::Id, secs: f32) -> f32 {
    let frame = ctx.cumulative_frame_nr();
    let now_s = ctx.input(|i| i.time);
    let key = id.with("appear");
    let prev: Option<(u64, f64)> = ctx.data(|d| d.get_temp(key));
    let start = match prev {
        Some((last, start)) if last + 1 >= frame => start,
        _ => now_s,
    };
    ctx.data_mut(|d| d.insert_temp(key, (frame, start)));
    if secs <= 0.0 {
        return 1.0;
    }
    let p = (((now_s - start) / secs as f64) as f32).clamp(0.0, 1.0);
    if p < 1.0 {
        ctx.request_repaint();
    }
    p
}

/// `page_enter` without the lift, for pages laid out by hand.
pub fn page_fade(ui: &mut Ui, key: &str) {
    let t = egui::emath::easing::cubic_out(appear_t(ui.ctx(), egui::Id::new(("page_fade", key)), motion(0.26)));
    if t < 1.0 {
        ui.multiply_opacity(t);
    }
}

/// Fade and lift the content that follows for 260 ms after `key` changes (a page change). Keyed on
/// the page, not on its contents, so a page that updates every frame does not fade again.
pub fn page_enter(ui: &mut Ui, key: &str) {
    let e = egui::emath::easing::cubic_out(appear_t(ui.ctx(), egui::Id::new(("page_enter", key)), motion(0.26)));
    if e < 1.0 {
        ui.multiply_opacity(e);
        ui.add_space(6.0 * (1.0 - e));
    }
}

/// A large row button: title, a quieter line under it, and a chevron that slides right on hover.
pub fn option_row(ui: &mut Ui, title: &str, sub: &str) -> Response {
    let h_row = if sub.is_empty() { 40.0 } else { 48.0 };
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), h_row), Sense::click());
    let enabled = ui.is_enabled();
    let h = hover_t(ui, &resp);
    let rect = if enabled && resp.is_pointer_button_down_on() { rect.shrink(1.0) } else { rect };
    let p = ui.painter();
    p.rect_filled(rect, CornerRadius::same(6), mix(Color32::from_rgb(0x31, 0x31, 0x31), Color32::from_rgb(0x37, 0x37, 0x37), h));
    p.rect_stroke(rect, CornerRadius::same(6), Stroke::new(1.0, mix(EDGE_DIM, Color32::from_rgb(0x6A, 0x6A, 0x6A), h)), StrokeKind::Inside);
    let x = rect.left() + 16.0;
    let ink = if enabled { INK } else { FAINT };
    if sub.is_empty() {
        p.text(Pos2::new(x, rect.center().y), Align2::LEFT_CENTER, title, font_semibold(14.0), ink);
    } else {
        p.text(Pos2::new(x, rect.center().y - 7.5), Align2::LEFT_CENTER, title, font_semibold(14.0), ink);
        p.text(Pos2::new(x, rect.center().y + 9.5), Align2::LEFT_CENTER, sub, font_regular(12.0), if enabled { DIM } else { FAINT });
    }
    let cx = rect.right() - 20.0 + 3.0 * h;
    let c = mix(Color32::from_rgb(0x8A, 0x8A, 0x8A), INK, h);
    chevron(p, Pos2::new(cx, rect.center().y), 4.5, c, false);
    if enabled && resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    resp
}

/// A small chevron: pointing right, or down when `down`.
pub fn chevron(p: &egui::Painter, c: Pos2, s: f32, color: Color32, down: bool) {
    let pts = if down {
        vec![Pos2::new(c.x - s, c.y - s * 0.5), Pos2::new(c.x, c.y + s * 0.5), Pos2::new(c.x + s, c.y - s * 0.5)]
    } else {
        vec![Pos2::new(c.x - s * 0.5, c.y - s), Pos2::new(c.x + s * 0.5, c.y), Pos2::new(c.x - s * 0.5, c.y + s)]
    };
    p.add(egui::Shape::line(pts, Stroke::new(1.6, color)));
}

/// A back arrow button (32 px) for the header of a sub-page.
pub fn back_button(ui: &mut Ui) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(32.0), Sense::click());
    let h = hover_t(ui, &resp);
    let p = ui.painter();
    if h > 0.0 {
        p.rect_filled(rect, CornerRadius::same(RADIUS), with_alpha(Color32::from_rgb(0x35, 0x35, 0x35), h));
    }
    let c = rect.center();
    p.add(egui::Shape::line(
        vec![Pos2::new(c.x + 2.5, c.y - 5.0), Pos2::new(c.x - 2.5, c.y), Pos2::new(c.x + 2.5, c.y + 5.0)],
        Stroke::new(1.7, mix(SOFT, INK, h)),
    ));
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    resp.on_hover_text("Back")
}

/// Header of a sub-page: back arrow and title. Returns true when Back was pressed.
pub fn page_header(ui: &mut Ui, title: &str) -> bool {
    let mut back = false;
    ui.horizontal(|ui| {
        ui.add_space(-8.0);
        ui.spacing_mut().item_spacing.x = 6.0;
        back = back_button(ui).clicked();
        ui.label(egui::RichText::new(title).font(font_semibold(20.0)).color(INK));
    });
    back
}

/// An on/off switch whose knob slides. Returns a response that is `changed()` on a flip.
pub fn switch(ui: &mut Ui, on: &mut bool, enabled: bool) -> Response {
    let (rect, mut resp) = ui.allocate_exact_size(Vec2::new(34.0, 20.0), if enabled { Sense::click() } else { Sense::hover() });
    if enabled && resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    let t = ui.ctx().animate_bool_with_time_and_easing(resp.id, *on, motion(0.18), egui::emath::easing::cubic_out);
    let p = ui.painter();
    let track = if enabled { mix(Color32::from_rgb(0x4A, 0x4A, 0x4A), ACCENT, t) } else { Color32::from_rgb(0x38, 0x38, 0x38) };
    p.rect_filled(rect, CornerRadius::same(10), track);
    let knob_x = rect.left() + 10.0 + 14.0 * t;
    let knob = if enabled { mix(Color32::from_rgb(0xBD, 0xBD, 0xBD), BG, t) } else { FAINT };
    p.circle_filled(Pos2::new(knob_x, rect.center().y), 7.0, knob);
    if enabled && resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    resp
}

/// A full-width row of a settings list: label on the left, then `right` draws its control.
pub fn list_row(ui: &mut Ui, label: &str, meta: &str, right: impl FnOnce(&mut Ui)) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 38.0), Sense::hover());
    let p = ui.painter();
    p.line_segment([rect.left_bottom(), rect.right_bottom()], Stroke::new(1.0, LINE));
    let g = p.layout_no_wrap(label.to_string(), font_regular(13.0), INK);
    let gw = g.size().x;
    p.galley(Pos2::new(rect.left(), rect.center().y - g.size().y * 0.5), g, INK);
    if !meta.is_empty() {
        p.text(Pos2::new(rect.left() + gw + 6.0, rect.center().y), Align2::LEFT_CENTER, meta, font_regular(13.0), DIM);
    }
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(rect)
            .layout(egui::Layout::right_to_left(egui::Align::Center)),
    );
    right(&mut child);
}

/// The small grey heading over a settings list, with optional text and a link at its right.
pub fn list_heading(ui: &mut Ui, label: &str, meta: &str, link: Option<&str>) -> bool {
    let mut clicked = false;
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new(label).font(font_regular(12.0)).color(DIM));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            if let Some(l) = link {
                clicked = link_button(ui, l, 12.0, SOFT, true).clicked();
            }
            if !meta.is_empty() {
                ui.label(egui::RichText::new(meta).font(font_regular(12.0)).color(DIM));
            }
        });
    });
    let (r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
    ui.painter().line_segment([r.left_center(), r.right_center()], Stroke::new(1.0, LINE));
    clicked
}

/// A segmented switch (Quest / Venture / From a file...). Returns the index clicked, if any.
pub fn segmented(ui: &mut Ui, id: &str, labels: &[&str], current: usize) -> Option<usize> {
    let font = font_regular(12.0);
    let widths: Vec<f32> = labels
        .iter()
        .map(|l| ui.painter().layout_no_wrap(l.to_string(), font_semibold(12.0), INK).size().x + 24.0)
        .collect();
    let total: f32 = widths.iter().sum::<f32>() + 4.0;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(total, 30.0), Sense::hover());
    ui.painter().rect_filled(rect, CornerRadius::same(6), LIST_BG);
    // the light block slides to the current choice
    let mut x0 = rect.left() + 2.0;
    let mut starts = Vec::new();
    for w in &widths {
        starts.push(x0);
        x0 += w;
    }
    let ix = ui.ctx().animate_value_with_time(egui::Id::new(id).with("seg_x"), starts[current.min(starts.len() - 1)], motion(0.18));
    let iw = ui.ctx().animate_value_with_time(egui::Id::new(id).with("seg_w"), widths[current.min(widths.len() - 1)], motion(0.18));
    ui.painter().rect_filled(
        egui::Rect::from_min_size(Pos2::new(ix, rect.top() + 2.0), Vec2::new(iw, 26.0)),
        CornerRadius::same(4),
        PANEL,
    );
    let mut clicked = None;
    for (i, l) in labels.iter().enumerate() {
        let r = egui::Rect::from_min_size(Pos2::new(starts[i], rect.top() + 2.0), Vec2::new(widths[i], 26.0));
        let resp = ui.interact(r, egui::Id::new(id).with(i), Sense::click());
        let on = i == current;
        let c = if on { INK } else if resp.hovered() { SOFT } else { DIM };
        ui.painter().text(r.center(), Align2::CENTER_CENTER, *l, if on { font_semibold(12.0) } else { font.clone() }, c);
        if resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        if resp.clicked() && !on {
            clicked = Some(i);
        }
    }
    clicked
}

/// Compact segmented switch (26 px tall) for settings rows. Returns the index clicked, if any.
pub fn segmented_compact(
    ui: &mut Ui,
    id: &str,
    labels: &[&str],
    current: usize,
    enabled: bool,
) -> Option<usize> {
    if labels.is_empty() {
        return None;
    }
    let font = font_regular(11.5);
    let font_sel = font_semibold(11.5);
    let widths: Vec<f32> = labels
        .iter()
        .map(|l| ui.painter().layout_no_wrap(l.to_string(), font_sel.clone(), INK).size().x + 14.0)
        .collect();
    let total: f32 = widths.iter().sum::<f32>() + 4.0;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(total, 26.0), Sense::hover());
    let bg = if enabled { LIST_BG } else { Color32::from_rgb(0x28, 0x28, 0x28) };
    ui.painter().rect_filled(rect, CornerRadius::same(5), bg);

    let mut x0 = rect.left() + 2.0;
    let mut starts = Vec::with_capacity(widths.len());
    for w in &widths {
        starts.push(x0);
        x0 += w;
    }
    let cur = current.min(starts.len() - 1);
    let ix = ui.ctx().animate_value_with_time(
        egui::Id::new(id).with("seg_x"),
        starts[cur],
        motion(0.16),
    );
    let iw = ui.ctx().animate_value_with_time(
        egui::Id::new(id).with("seg_w"),
        widths[cur],
        motion(0.16),
    );
    ui.painter().rect_filled(
        egui::Rect::from_min_size(Pos2::new(ix, rect.top() + 2.0), Vec2::new(iw, 22.0)),
        CornerRadius::same(4),
        if enabled { PANEL } else { Color32::from_rgb(0x32, 0x32, 0x32) },
    );

    let mut clicked = None;
    for (i, l) in labels.iter().enumerate() {
        let r = egui::Rect::from_min_size(
            Pos2::new(starts[i], rect.top() + 2.0),
            Vec2::new(widths[i], 22.0),
        );
        let sense = if enabled { Sense::click() } else { Sense::hover() };
        let resp = ui.interact(r, egui::Id::new(id).with(i), sense);
        let on = i == cur;
        let c = if !enabled {
            FAINT
        } else if on {
            INK
        } else if resp.hovered() {
            SOFT
        } else {
            DIM
        };
        ui.painter().text(
            r.center(),
            Align2::CENTER_CENTER,
            *l,
            if on { font_sel.clone() } else { font.clone() },
            c,
        );
        if enabled && resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        if enabled && resp.clicked() && !on {
            clicked = Some(i);
        }
    }
    clicked
}

/// Compact `[ − ] value [ + ]` stepper control (26 px tall). Returns -1, 0, or +1.
pub fn stepper(
    ui: &mut Ui,
    id: &str,
    value_label: &str,
    min_value_w: f32,
    can_dec: bool,
    can_inc: bool,
    enabled: bool,
) -> i32 {
    let font_val = font_semibold(11.5);
    let font_btn = font_semibold(13.0);
    let measured_w = ui
        .painter()
        .layout_no_wrap(value_label.to_string(), font_val.clone(), INK)
        .size()
        .x
        + 16.0;
    let val_w = measured_w.max(min_value_w);
    let btn_w = 24.0;
    let total_w = btn_w * 2.0 + val_w + 4.0;

    let (rect, _) = ui.allocate_exact_size(Vec2::new(total_w, 26.0), Sense::hover());
    let bg = if enabled { LIST_BG } else { Color32::from_rgb(0x28, 0x28, 0x28) };
    ui.painter().rect_filled(rect, CornerRadius::same(5), bg);

    let dec_rect = egui::Rect::from_min_size(Pos2::new(rect.left() + 2.0, rect.top() + 2.0), Vec2::new(btn_w, 22.0));
    let val_rect = egui::Rect::from_min_size(Pos2::new(dec_rect.right(), rect.top() + 2.0), Vec2::new(val_w, 22.0));
    let inc_rect = egui::Rect::from_min_size(Pos2::new(val_rect.right(), rect.top() + 2.0), Vec2::new(btn_w, 22.0));

    let dec_on = enabled && can_dec;
    let inc_on = enabled && can_inc;
    let dec_resp = ui.interact(
        dec_rect,
        egui::Id::new(id).with("dec"),
        if dec_on { Sense::click() } else { Sense::hover() },
    );
    let inc_resp = ui.interact(
        inc_rect,
        egui::Id::new(id).with("inc"),
        if inc_on { Sense::click() } else { Sense::hover() },
    );

    let dec_h = if dec_on { hover_t(ui, &dec_resp) } else { 0.0 };
    let inc_h = if inc_on { hover_t(ui, &inc_resp) } else { 0.0 };

    ui.painter().rect_filled(
        dec_rect,
        CornerRadius::same(4),
        if dec_on { mix(PANEL, PANEL_HOVER, dec_h) } else { Color32::from_rgb(0x2E, 0x2E, 0x2E) },
    );
    ui.painter().rect_filled(
        inc_rect,
        CornerRadius::same(4),
        if inc_on { mix(PANEL, PANEL_HOVER, inc_h) } else { Color32::from_rgb(0x2E, 0x2E, 0x2E) },
    );

    ui.painter().text(
        dec_rect.center(),
        Align2::CENTER_CENTER,
        "−",
        font_btn.clone(),
        if dec_on { INK } else { FAINT },
    );
    ui.painter().text(
        val_rect.center(),
        Align2::CENTER_CENTER,
        value_label,
        font_val,
        if enabled { INK } else { FAINT },
    );
    ui.painter().text(
        inc_rect.center(),
        Align2::CENTER_CENTER,
        "+",
        font_btn,
        if inc_on { INK } else { FAINT },
    );

    if (dec_on && dec_resp.hovered()) || (inc_on && inc_resp.hovered()) {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }

    if dec_on && dec_resp.clicked() {
        -1
    } else if inc_on && inc_resp.clicked() {
        1
    } else {
        0
    }
}

/// The Play button: a wide light button with a menu arrow joined to its right.
/// Returns (play clicked, arrow clicked, arrow rect).
pub fn split_play_button(ui: &mut Ui, label: &str, menu_open: bool) -> (bool, bool, egui::Rect) {
    let w = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, 46.0), Sense::hover());
    let main = egui::Rect::from_min_max(rect.min, Pos2::new(rect.right() - 47.0, rect.bottom()));
    let arrow = egui::Rect::from_min_max(Pos2::new(rect.right() - 46.0, rect.top()), rect.max);
    let mr = ui.interact(main, ui.id().with("play_main"), Sense::click());
    let ar = ui.interact(arrow, ui.id().with("play_arrow"), Sense::click());
    let hm = hover_t(ui, &mr);
    let ha = hover_t(ui, &ar);
    let p = ui.painter();
    let main_r = if mr.is_pointer_button_down_on() { main.shrink(1.0) } else { main };
    p.rect_filled(main_r, CornerRadius { nw: 6, sw: 6, ne: 0, se: 0 }, mix(ACCENT, ACCENT_HOVER, hm));
    p.rect_filled(arrow, CornerRadius { nw: 0, sw: 0, ne: 6, se: 6 }, mix(ACCENT, ACCENT_HOVER, ha.max(if menu_open { 1.0 } else { 0.0 })));
    // play triangle and label, centred together
    let g = p.layout_no_wrap(label.to_string(), font_semibold(15.0), ON_ACCENT);
    let total = 12.0 + 10.0 + g.size().x;
    let x = main.center().x - total * 0.5;
    let cy = main.center().y;
    p.add(egui::Shape::convex_polygon(
        vec![Pos2::new(x, cy - 6.5), Pos2::new(x + 11.0, cy), Pos2::new(x, cy + 6.5)],
        ON_ACCENT,
        Stroke::NONE,
    ));
    p.galley(Pos2::new(x + 22.0, cy - g.size().y * 0.5), g, ON_ACCENT);
    // the arrow turns over while the menu is open
    let turn = ui.ctx().animate_bool_with_time(ui.id().with("play_turn"), menu_open, motion(0.16));
    let c = arrow.center();
    let s = 4.5;
    let dy = s * 0.5 * (1.0 - 2.0 * turn);
    p.add(egui::Shape::line(
        vec![Pos2::new(c.x - s, c.y - dy), Pos2::new(c.x, c.y + dy), Pos2::new(c.x + s, c.y - dy)],
        Stroke::new(1.7, ON_ACCENT),
    ));
    if mr.hovered() || ar.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    (mr.clicked(), ar.clicked(), arrow)
}

/// A spinner: a faint ring with a bright quarter that turns.
pub fn spinner(ui: &mut Ui, size: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    let p = ui.painter();
    let c = rect.center();
    let r = size * 0.5 - 1.5;
    p.circle_stroke(c, r, Stroke::new(2.0, Color32::from_rgb(0x4A, 0x4A, 0x4A)));
    let a0 = now(ui) * std::f32::consts::TAU / 0.9;
    let pts: Vec<Pos2> = (0..=12)
        .map(|i| {
            let a = a0 + i as f32 / 12.0 * std::f32::consts::FRAC_PI_2;
            Pos2::new(c.x + r * a.cos(), c.y + r * a.sin())
        })
        .collect();
    p.add(egui::Shape::line(pts, Stroke::new(2.0, INK)));
    if !reduce_motion() {
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(16));
    }
}

/// A checkmark that draws itself in over 420 ms the first time `id` is shown.
pub fn drawn_check(ui: &mut Ui, id: egui::Id, size: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    let t = egui::emath::easing::cubic_in_out(appear_t(ui.ctx(), id, motion(0.42)));
    let a = Pos2::new(rect.left() + size * 0.19, rect.top() + size * 0.53);
    let b = Pos2::new(rect.left() + size * 0.39, rect.top() + size * 0.72);
    let c = Pos2::new(rect.left() + size * 0.81, rect.top() + size * 0.28);
    let l1 = a.distance(b);
    let l2 = b.distance(c);
    let d = t * (l1 + l2);
    let stroke = Stroke::new(2.2, INK);
    let p = ui.painter();
    if d <= l1 {
        p.line_segment([a, a + (b - a) * (d / l1)], stroke);
    } else {
        p.add(egui::Shape::line(vec![a, b, b + (c - b) * ((d - l1) / l2)], stroke));
    }
}

/// The build bar: one segment per stage, each as wide as that stage takes. Segments fill in order
/// from the overall fraction; the one being worked on carries a sweeping highlight.
pub fn stage_bar(ui: &mut Ui, frac: Option<f32>, weights: &[f64], stage: Option<usize>) -> Option<usize> {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 8.0), Sense::hover());
    let p = ui.painter();
    let Some(frac) = frac else {
        // no fraction yet: one track with the highlight running along it
        p.rect_filled(rect, CornerRadius::same(2), PANEL);
        shimmer(ui, rect);
        return None;
    };
    let frac = ui.ctx().animate_value_with_time(ui.id().with("stage_frac"), frac.clamp(0.0, 1.0), motion(0.25));
    let total: f64 = weights.iter().sum::<f64>().max(1e-6);
    let gap = 2.0;
    let min_w = 6.0;
    let n = weights.len() as f32;
    let free = rect.width() - gap * (n - 1.0) - min_w * n;
    let mut x = rect.left();
    let mut acc = 0.0f64;
    let mut current = None;
    for (i, w) in weights.iter().enumerate() {
        let sw = min_w + free * (*w / total) as f32;
        let seg = egui::Rect::from_min_size(Pos2::new(x, rect.top()), Vec2::new(sw, rect.height()));
        let lo = (acc / total) as f32;
        let hi = ((acc + w) / total) as f32;
        // the stage named in the progress line wins over the fraction, so bar and label agree
        let f = match stage {
            Some(cur) if i < cur => 1.0,
            Some(cur) if i > cur => 0.0,
            _ => ((frac - lo) / (hi - lo).max(1e-6)).clamp(0.0, 1.0),
        };
        let p = ui.painter();
        p.rect_filled(seg, CornerRadius::same(2), PANEL);
        if f > 0.0 {
            let mut fill = seg;
            fill.max.x = seg.min.x + seg.width() * f;
            p.rect_filled(fill, CornerRadius::same(2), if f >= 1.0 { PROGRESS_FILL } else { INK });
        }
        let is_current = match stage {
            Some(cur) => cur == i,
            None => frac < 1.0 && frac >= lo && frac < hi,
        };
        if is_current {
            current = Some(i);
            shimmer(ui, seg);
        }
        x += sw + gap;
        acc += w;
    }
    current
}

/// A soft light band sweeping across `rect` every 1.4 s.
pub fn shimmer(ui: &mut Ui, rect: egui::Rect) {
    if reduce_motion() {
        return;
    }
    let t = (now(ui) / 1.4).fract();
    let band = 60.0;
    let cx = rect.left() - band + (rect.width() + band * 2.0) * t;
    let p = ui.painter().with_clip_rect(rect);
    let mut mesh = egui::Mesh::default();
    let cols = [Color32::TRANSPARENT, with_alpha(Color32::WHITE, 0.35), Color32::TRANSPARENT];
    for (i, c) in cols.iter().enumerate() {
        let x = cx - band * 0.5 + band * 0.5 * i as f32;
        mesh.colored_vertex(Pos2::new(x, rect.top()), *c);
        mesh.colored_vertex(Pos2::new(x, rect.bottom()), *c);
        if i < 2 {
            let k = 2 * i as u32;
            mesh.add_triangle(k, k + 1, k + 2);
            mesh.add_triangle(k + 1, k + 2, k + 3);
        }
    }
    p.add(egui::Shape::mesh(mesh));
    ui.ctx().request_repaint_after(std::time::Duration::from_millis(16));
}

/// Points around a rounded rectangle, clockwise from the top-left corner's end.
fn rounded_outline(rect: egui::Rect, r: f32, per_corner: usize) -> Vec<Pos2> {
    use std::f32::consts::{FRAC_PI_2, PI};
    let corners = [
        (Pos2::new(rect.right() - r, rect.top() + r), -FRAC_PI_2),
        (Pos2::new(rect.right() - r, rect.bottom() - r), 0.0),
        (Pos2::new(rect.left() + r, rect.bottom() - r), FRAC_PI_2),
        (Pos2::new(rect.left() + r, rect.top() + r), PI),
    ];
    let mut pts = Vec::new();
    for (c, a0) in corners {
        for i in 0..=per_corner {
            let a = a0 + FRAC_PI_2 * i as f32 / per_corner as f32;
            pts.push(Pos2::new(c.x + r * a.cos(), c.y + r * a.sin()));
        }
    }
    pts
}

fn glow_color(u: f32) -> Color32 {
    // cyan -> white -> violet -> cyan around the loop
    let u = u.rem_euclid(1.0);
    if u < 0.35 {
        mix(GLOW_CYAN, GLOW_WHITE, u / 0.35)
    } else if u < 0.65 {
        mix(GLOW_WHITE, GLOW_VIOLET, (u - 0.35) / 0.30)
    } else {
        mix(GLOW_VIOLET, GLOW_CYAN, (u - 0.65) / 0.35)
    }
}

/// The highlighted-slot edge: a 1.5 px gradient line around `rect` that slowly travels around it,
/// with a soft violet and cyan glow outside. `strength` 0..1 fades it in and out (a drop target
/// uses a weaker one).
pub fn slot_glow(p: &egui::Painter, ctx: &egui::Context, rect: egui::Rect, radius: f32, strength: f32) {
    if strength <= 0.0 {
        return;
    }
    let pts = rounded_outline(rect.shrink(0.75), radius, 8);
    let n = pts.len();
    // perimeter positions, so the colours spread evenly
    let mut len = vec![0.0f32; n + 1];
    for i in 0..n {
        len[i + 1] = len[i] + pts[i].distance(pts[(i + 1) % n]);
    }
    let total = len[n].max(1.0);
    let t = if reduce_motion() { 0.0 } else { ctx.input(|i| i.time) as f32 };
    let shift = t / 3.2;
    // outer glow: a few widening, fading rings
    for (k, (grow, alpha)) in [(2.0, 0.22), (4.0, 0.12), (7.0, 0.06)].iter().enumerate() {
        let ring = rounded_outline(rect.expand(*grow), radius + grow, 8);
        let col = if k % 2 == 0 { GLOW_VIOLET } else { GLOW_CYAN };
        p.add(egui::Shape::closed_line(ring, Stroke::new(2.0, with_alpha(col, alpha * strength))));
    }
    // the gradient edge, one short segment per step
    for i in 0..n {
        let u = len[i] / total - shift;
        let c = glow_color(u);
        p.line_segment([pts[i], pts[(i + 1) % n]], Stroke::new(2.0, with_alpha(c, strength)));
    }
    if !reduce_motion() {
        ctx.request_repaint_after(std::time::Duration::from_millis(33));
    }
}

/// The checkbox square, rounded, light when ticked.
pub fn draw_checkbox(ui: &Ui, box_rect: egui::Rect, checked: bool, enabled: bool, hovered: bool, id: egui::Id) {
    let t = ui.ctx().animate_bool_with_time(id.with("tick"), checked, motion(0.12));
    let p = ui.painter();
    let cr = CornerRadius::same(3);
    if !enabled {
        p.rect_stroke(box_rect, cr, Stroke::new(1.5, EDGE_DIM), StrokeKind::Inside);
        if checked {
            draw_checkmark(p, box_rect, FAINT, 1.8);
        }
        return;
    }
    let border = if hovered { SOFT } else { Color32::from_rgb(0x8A, 0x8A, 0x8A) };
    p.rect_stroke(box_rect, cr, Stroke::new(1.5, mix(border, ACCENT, t)), StrokeKind::Inside);
    if t > 0.0 {
        p.rect_filled(box_rect.shrink(8.0 * (1.0 - t)), cr, ACCENT);
        if t > 0.5 {
            draw_checkmark(p, box_rect, BG, 2.0);
        }
    }
}
