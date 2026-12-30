#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

pub use oxide_core::{auth, config, minecraft, models, mods, updater};

mod app;
mod discord;
mod ui;

use app::OxideApp;
use eframe::egui;
use std::sync::Arc;

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1040.0, 680.0])
            .with_min_inner_size([820.0, 540.0])
            .with_icon(Arc::new(ui::icons::build_window_icon()))
            .with_title("Oxide Launcher"),
        multisampling: 0,
        depth_buffer: 0,
        stencil_buffer: 0,
        vsync: true,
        centered: true,
        ..Default::default()
    };

    eframe::run_native(
        "Oxide Launcher",
        options,
        Box::new(|cc| Ok(Box::new(OxideApp::new(cc)))),
    )
}
