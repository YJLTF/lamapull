mod downloader;
mod local_store;
mod registry;
mod scraper;
mod settings;

use tauri::Manager;
use tauri_plugin_opener::OpenerExt;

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

/// 用系统文件管理器打开数据目录（Rust 侧调用不受前端 opener 路径白名单限制）
#[tauri::command]
fn open_data_dir(
    app: tauri::AppHandle,
    manager: tauri::State<'_, DownloadManager>,
) -> Result<(), String> {
    let dir = manager.base_dir();
    std::fs::create_dir_all(dir).map_err(|e| format!("创建数据目录失败: {e}"))?;
    app.opener()
        .open_path(dir.to_string_lossy().to_string(), None::<&str>)
        .map_err(|e| format!("打开目录失败: {e}"))
}

#[tauri::command]
fn get_settings() -> settings::Settings {
    settings::load()
}

#[tauri::command]
fn save_settings(new_settings: settings::Settings) -> Result<(), String> {
    settings::save(&new_settings)?;
    // 限速实时生效
    downloader::set_speed_limit_kb(new_settings.speed_limit_kb);
    Ok(())
}

// ── 本地模型管理 ──────────────────────────────────────────────

#[tauri::command]
fn list_local_models(manager: tauri::State<'_, DownloadManager>) -> Vec<local_store::LocalModel> {
    local_store::list_local_models(manager.base_dir())
}

#[tauri::command]
fn delete_local_model(
    manager: tauri::State<'_, DownloadManager>,
    namespace: String,
    name: String,
    tag: String,
    mode: String,
) -> Result<(), String> {
    if mode == downloader::MODE_GGUF {
        local_store::delete_gguf_model(manager.base_dir(), &name, &tag)
    } else {
        local_store::delete_local_model(manager.base_dir(), &namespace, &name, &tag)
    }
}

#[tauri::command]
fn import_to_ollama(
    manager: tauri::State<'_, DownloadManager>,
    namespace: Option<String>,
    name: Option<String>,
    tag: Option<String>,
) -> Result<local_store::ImportResult, String> {
    local_store::import_to_ollama(
        manager.base_dir(),
        namespace.as_deref(),
        name.as_deref(),
        tag.as_deref(),
    )
}

/// 显示并聚焦主窗口（托盘/通知等场景）
#[tauri::command]
fn show_main_window(app: tauri::AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}

/// 系统托盘：左键单击切换窗口显隐，右键菜单（显示 / 退出）
fn setup_tray(app: &tauri::App) -> tauri::Result<()> {
    use tauri::menu::{Menu, MenuItem};
    use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};

    let show = MenuItem::with_id(app, "show", "显示主窗口", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "退出", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&show, &quit])?;

    TrayIconBuilder::with_id("main-tray")
        .icon(app.default_window_icon().expect("应用图标缺失").clone())
        .tooltip("LamaPull")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "show" => {
                if let Some(w) = app.get_webview_window("main") {
                    let _ = w.show();
                    let _ = w.set_focus();
                }
            }
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                if let Some(w) = tray.app_handle().get_webview_window("main") {
                    if w.is_visible().unwrap_or(false) {
                        let _ = w.hide();
                    } else {
                        let _ = w.show();
                        let _ = w.set_focus();
                    }
                }
            }
        })
        .build(app)?;
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            None,
        ))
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
            open_data_dir,
            get_settings,
            save_settings,
            list_local_models,
            delete_local_model,
            import_to_ollama,
            show_main_window
        ])
        .setup(|app| {
            let manager = DownloadManager::new(app.handle().clone());
            downloader::set_speed_limit_kb(settings::load().speed_limit_kb);
            manager.restore();
            app.manage(manager);
            setup_tray(app)?;
            Ok(())
        })
        .on_window_event(|window, event| {
            // 关闭行为：最小化到托盘（可在设置关闭），窗口隐藏后任务继续
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                if settings::load().close_to_tray {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
