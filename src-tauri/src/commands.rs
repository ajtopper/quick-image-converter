use crate::image_pipeline::{process_single_job, ItemResult};
use crate::path_planner::plan_batch;
use crate::settings::{load_from_path, save_to_path, AppSettings};
use fast_image_resize::Resizer;
use rayon::prelude::*;
use serde::Serialize;
use std::path::PathBuf;
use tauri::ipc::Channel;
use tauri::{AppHandle, Manager, State};
use tauri_plugin_opener::OpenerExt;

pub struct RuntimeState {
    pub portable_writable: bool,
    pub data_dir: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RuntimeInfo {
    pub portable_writable: bool,
    pub data_dir: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BatchSummary {
    pub ok_count: usize,
    pub error_count: usize,
    pub skipped_count: usize,
    pub total_src_bytes: u64,
    pub total_dst_bytes: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase", tag = "event", content = "data")]
pub enum BatchEvent {
    #[serde(rename_all = "camelCase")]
    Started {
        total_files: usize,
        skipped_non_images: usize,
    },
    ItemFinished(ItemResult),
}

fn settings_file_path(app: &AppHandle) -> Result<PathBuf, String> {
    let dir = app
        .path()
        .app_config_dir()
        .map_err(|e| format!("Não foi possível resolver pasta de configurações: {e}"))?;
    Ok(dir.join("settings.json"))
}

#[tauri::command]
pub fn get_runtime_info(state: State<'_, RuntimeState>) -> RuntimeInfo {
    RuntimeInfo {
        portable_writable: state.portable_writable,
        data_dir: state.data_dir.clone(),
    }
}

#[tauri::command]
pub fn load_settings(app: AppHandle) -> AppSettings {
    match settings_file_path(&app) {
        Ok(path) => load_from_path(&path),
        Err(_) => AppSettings::default(),
    }
}

#[tauri::command]
pub fn save_settings(app: AppHandle, settings: AppSettings) -> Result<(), String> {
    let path = settings_file_path(&app)?;
    save_to_path(&path, &settings)
}

#[tauri::command]
pub async fn convert_batch(
    app: AppHandle,
    paths: Vec<String>,
    settings: AppSettings,
    channel: Channel<BatchEvent>,
) -> Result<BatchSummary, String> {
    let clean_settings = settings.sanitize();
    if let Ok(cfg_path) = settings_file_path(&app) {
        let _ = save_to_path(&cfg_path, &clean_settings);
    }

    tauri::async_runtime::spawn_blocking(move || {
        let input_paths: Vec<PathBuf> = paths.into_iter().map(PathBuf::from).collect();
        let plan = plan_batch(&input_paths, &clean_settings);

        let _ = channel.send(BatchEvent::Started {
            total_files: plan.jobs.len(),
            skipped_non_images: plan.skipped_non_images,
        });

        let results: Vec<ItemResult> = plan
            .jobs
            .par_iter()
            .map_init(Resizer::new, |resizer, job| {
                let item = process_single_job(resizer, job, &clean_settings);
                let _ = channel.send(BatchEvent::ItemFinished(item.clone()));
                item
            })
            .collect();

        let mut summary = BatchSummary {
            ok_count: 0,
            error_count: 0,
            skipped_count: plan.skipped_non_images,
            total_src_bytes: 0,
            total_dst_bytes: 0,
        };

        for item in results {
            if item.ok {
                summary.ok_count += 1;
                summary.total_src_bytes += item.src_bytes;
                summary.total_dst_bytes += item.dst_bytes.unwrap_or(0);
            } else {
                summary.error_count += 1;
            }
        }

        summary
    })
    .await
    .map_err(|e| format!("Falha interna ao processar lote: {e}"))
}

#[tauri::command]
pub fn open_output_dir(app: AppHandle, path: String) -> Result<(), String> {
    let dir = PathBuf::from(&path);
    if !dir.is_dir() {
        return Err("A pasta de saída não foi encontrada no disco.".to_string());
    }
    app.opener()
        .open_path(dir.to_string_lossy().to_string(), None::<&str>)
        .map_err(|e| format!("Não foi possível abrir a pasta no Explorer: {e}"))
}
