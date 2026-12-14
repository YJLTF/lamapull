//! 应用设置：下载目录 / 并发数 / 网络代理。
//! 存于 `~/.lamapull/settings.json`，修改后重启应用生效。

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
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            download_dir: None,
            concurrency: 3,
            proxy: None,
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
