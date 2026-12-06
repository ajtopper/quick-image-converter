pub mod commands;
pub mod image_pipeline;
pub mod path_planner;
pub mod settings;

use commands::RuntimeState;
use std::fs::{self, OpenOptions};
use std::path::Path;
use tauri::utils::config::AppDirectoriesOverride;
use tauri::Manager;

fn is_dir_writable(dir: &Path) -> bool {
    if fs::create_dir_all(dir).is_err() {
        return false;
    }
    let probe = dir.join(format!(".write-probe-{}", std::process::id()));
    match OpenOptions::new().write(true).create_new(true).open(&probe) {
        Ok(file) => {
            drop(file);
            let _ = fs::remove_file(&probe);
            true
        }
        Err(_) => false,
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let mut context = tauri::generate_context!();

    let portable_dir = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|p| p.join("app-data")));

    let portable_writable = portable_dir
        .as_deref()
        .map(is_dir_writable)
        .unwrap_or(false);

    if !portable_writable {
        context.config_mut().app.app_directories_override = None;
    } else if context.config().app.app_directories_override.is_none() {
        context.config_mut().app.app_directories_override =
            Some(AppDirectoriesOverride::Root("./app-data".into()));
    }

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .setup(move |app| {
            let data_dir = app
                .path()
                .app_local_data_dir()
                .map(|p| p.to_string_lossy().to_string())
                .unwrap_or_default();
            app.manage(RuntimeState {
                portable_writable,
                data_dir,
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_runtime_info,
            commands::load_settings,
            commands::save_settings,
            commands::convert_batch,
            commands::open_output_dir,
        ])
        .run(context)
        .expect("error while running Quick Image Converter");
}
