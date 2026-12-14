//! 应用设置：下载目录 / 并发数 / 网络代理 / 托盘 / 通知 / 限速。
//! 存于 `~/.lamapull/settings.json`，修改后重启应用生效
//! （关闭行为、限速为实时生效）。

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    /// 自定义数据目录（默认 %USERPROFILE%\.lamapull）
    pub download_dir: Option<String>,
    /// 同时下载的任务数（1~5）
    pub concurrency: u32,
    /// HTTP 代理，如 http://127.0.0.1:7890
    pub proxy: Option<String>,
    /// 点击关闭时最小化到托盘（false = 直接退出）
    pub close_to_tray: bool,
    /// 下载完成/失败系统通知
    pub notify_enabled: bool,
    /// 全局限速（KB/s），0 = 不限
    pub speed_limit_kb: u32,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            download_dir: None,
            concurrency: 3,
            proxy: None,
            close_to_tray: true,
            notify_enabled: true,
            speed_limit_kb: 0,
        }
    }
}

fn settings_path() -> std::path::PathBuf {
    let home = std::env::var("USERPROFILE").unwrap_or_else(|_| ".".into());
    std::path::Path::new(&home)
        .join(".lamapull")
        .join("settings.json")
}

pub fn load() -> Settings {
    std::fs::read_to_string(settings_path())
        .ok()
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_default()
}

pub fn save(settings: &Settings) -> Result<(), String> {
    if let Some(dir) = settings_path().parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("创建目录失败: {e}"))?;
    }
    let json = serde_json::to_string_pretty(settings).map_err(|e| e.to_string())?;
    std::fs::write(settings_path(), json).map_err(|e| format!("写入设置失败: {e}"))
}

/// 字节数的人性化展示（预检报错等场景）
pub fn human_bytes(bytes: u64) -> String {
    const UNITS: [&str; 4] = ["KB", "MB", "GB", "TB"];
    let mut v = bytes as f64;
    let mut unit = "B";
    for u in UNITS {
        if v < 1024.0 {
            break;
        }
        v /= 1024.0;
        unit = u;
    }
    if unit == "B" {
        format!("{bytes} B")
    } else {
        format!("{v:.1} {unit}")
    }
}
