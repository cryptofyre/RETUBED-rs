#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod backend;
mod icon;
mod mods_view;
mod recomp_settings;
mod saves_view;
mod settings_view;
mod state;
mod theme;

use eframe::egui;
use std::sync::Arc;

fn main() -> eframe::Result<()> {
    let env = backend::LaunchEnv::discover();
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("RETUBED")
        .with_inner_size([theme::MAIN_W, theme::MAIN_H])
        .with_min_inner_size([520.0, 360.0])
        .with_drag_and_drop(true);
    if let Some(app_icon) = icon::load_app_icon() {
        viewport = viewport.with_icon(Arc::new(app_icon));
    }

    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    eframe::run_native(
        "RETUBED",
        options,
        Box::new(move |cc| Ok(Box::new(app::RetubedApp::new(cc, env)))),
    )
}
