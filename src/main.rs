#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]
use std::path::PathBuf;
use triptych_studio::app::{APP_TITLE, LaunchOptions, Studio};

fn main() -> eframe::Result {
    let mut options = LaunchOptions::default();
    let mut args = std::env::args_os().skip(1);
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("--folder") => options.folder = args.next().map(PathBuf::from),
            Some("--data-dir") => options.data_dir = args.next().map(PathBuf::from),
            Some("--demo") => options.demo = true,
            _ => {}
        }
    }
    let native = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_inner_size([1680.0, 1000.0])
            .with_min_inner_size([1120.0, 740.0])
            .with_title(APP_TITLE)
            .with_icon(std::sync::Arc::new(triptych_studio::app::app_icon())),
        ..Default::default()
    };
    eframe::run_native(
        APP_TITLE,
        native,
        Box::new(move |cc| Ok(Box::new(Studio::new(cc, options)))),
    )
}
