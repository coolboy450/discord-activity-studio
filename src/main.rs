// Release builds are GUI-only (no console window).
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use discord_activity_studio::app::{StartupOptions, StudioApp};
use discord_activity_studio::autostart::MINIMIZED_FLAG;
use discord_activity_studio::config_store::ConfigStore;
use discord_activity_studio::{icon, logging, paths};
use eframe::egui;

fn main() -> eframe::Result {
    let log_file = logging::init(&paths::log_dir());
    log::info!(
        "Discord Activity Studio {} starting (log: {:?})",
        env!("CARGO_PKG_VERSION"),
        log_file
    );

    let opts = StartupOptions {
        start_hidden: std::env::args().any(|a| a == MINIMIZED_FLAG),
    };
    let store = ConfigStore::in_dir(&paths::config_dir());
    log::info!("config: {}", store.path().display());

    let icon_size = 64;
    let viewport = egui::ViewportBuilder::default()
        .with_title("Discord Activity Studio")
        .with_inner_size([1240.0, 780.0])
        .with_min_inner_size([980.0, 620.0])
        .with_visible(!opts.start_hidden)
        .with_icon(egui::IconData {
            rgba: icon::icon_rgba(icon_size, [45, 212, 191]),
            width: icon_size,
            height: icon_size,
        });

    eframe::run_native(
        "Discord Activity Studio",
        eframe::NativeOptions {
            viewport,
            renderer: eframe::Renderer::Glow,
            centered: true,
            ..Default::default()
        },
        Box::new(move |cc| Ok(Box::new(StudioApp::new(cc, store, opts)))),
    )
}
