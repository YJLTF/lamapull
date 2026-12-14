mod downloader;
mod registry;
mod scraper;
mod settings;

use tauri::Manager;

use downloader::{DownloadManager, MODE_GGUF, MODE_OLLAMA};

#[tauri::command]
async fn popular_models() -> Result<Vec<scraper::ModelSummary>, String> {
    scraper::popular_models().await
}

#[tauri::command]
async fn search_models(query: String) -> Result<Vec<scraper::ModelSummary>, String> {
    scraper::search_models(&query).await
}

#[tauri::command]
async fn model_detail(namespace: String, name: String) -> Result<scraper::ModelDetail, String> {
    scraper::model_detail(&namespace, &name).await
}

/// 启动下载任务。`mode`: "ollama"（兼容布局）| "gguf"（裸 GGUF 导出）
#[tauri::command]
async fn start_download(
    manager: tauri::State<'_, DownloadManager>,
    namespace: String,
    name: String,
    tag: String,
    mode: Option<String>,
) -> Result<downloader::TaskState, String> {
    let mode = match mode.as_deref() {
        Some(MODE_GGUF) => MODE_GGUF.to_string(),
        _ => MODE_OLLAMA.to_string(),
    };
    manager.start(namespace, name, tag, mode).await
}

#[tauri::command]
fn pause_download(manager: tauri::State<'_, DownloadManager>, id: String) -> Result<(), String> {
    manager.pause(&id)
}

#[tauri::command]
fn resume_download(manager: tauri::State<'_, DownloadManager>, id: String) -> Result<(), String> {
    manager.resume(&id)
}

#[tauri::command]
fn remove_download(manager: tauri::State<'_, DownloadManager>, id: String) -> Result<(), String> {
    manager.remove(&id)
}

#[tauri::command]
fn list_downloads(manager: tauri::State<'_, DownloadManager>) -> Vec<downloader::TaskState> {
    manager.list()
}

#[tauri::command]
fn get_data_dir(manager: tauri::State<'_, DownloadManager>) -> String {
    manager.base_dir().to_string_lossy().to_string()
}

#[tauri::command]
fn get_settings() -> settings::Settings {
    settings::load()
}

#[tauri::command]
fn save_settings(new_settings: settings::Settings) -> Result<(), String> {
    settings::save(&new_settings)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![
            popular_models,
            search_models,
            model_detail,
            start_download,
            pause_download,
            resume_download,
            remove_download,
            list_downloads,
            get_data_dir,
            get_settings,
            save_settings
        ])
        .setup(|app| {
            let manager = DownloadManager::new(app.handle().clone());
            manager.restore();
            app.manage(manager);
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
