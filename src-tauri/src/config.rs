//! 配置持久化：基于 tauri-plugin-store，读写悬浮球坐标 / 收藏目录 / 布局参数。

use serde::{Deserialize, Serialize};
use tauri::AppHandle;
use tauri_plugin_store::StoreExt;

const STORE_FILE: &str = "orbit-folder.json";
const CONFIG_KEY: &str = "config";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OrbConfig {
    /// 悬浮球中心点的逻辑坐标（屏幕坐标系）
    pub x: f64,
    pub y: f64,
    pub auto_dock_edge: bool,
    pub idle_opacity: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LayoutConfig {
    pub radius: f64,
    pub show_hidden_files: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PinnedDir {
    pub id: String,
    pub name: String,
    pub path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    pub orb: OrbConfig,
    pub layout: LayoutConfig,
    pub pinned_dirs: Vec<PinnedDir>,
}

impl Default for OrbConfig {
    fn default() -> Self {
        Self {
            // 0/0 视为"尚未定位"，启动时由 window_ctrl 落位到屏幕右侧居中
            x: 0.0,
            y: 0.0,
            auto_dock_edge: true,
            idle_opacity: 0.48,
        }
    }
}

impl Default for LayoutConfig {
    fn default() -> Self {
        Self {
            radius: 150.0,
            show_hidden_files: false,
        }
    }
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            orb: OrbConfig::default(),
            layout: LayoutConfig::default(),
            pinned_dirs: Vec::new(),
        }
    }
}

/// 读取配置；store 损坏或字段缺失时回落到默认值，保证启动永不失败。
pub fn load(app: &AppHandle) -> AppConfig {
    let mut cfg = AppConfig::default();
    if let Ok(store) = app.store(STORE_FILE) {
        if let Some(value) = store.get(CONFIG_KEY) {
            if let Ok(parsed) = serde_json::from_value::<AppConfig>(value) {
                cfg = parsed;
            }
        }
    }
    // 老版本落盘的路径可能带 `\\?\` 前缀，读入时统一清洗，避免界面上显示得很丑
    for dir in &mut cfg.pinned_dirs {
        dir.path = strip_verbatim(&dir.path);
    }
    cfg
}

/// 去掉 Windows `\\?\` 长路径前缀（UNC 还原成 `\\server\share`）
fn strip_verbatim(path: &str) -> String {
    if let Some(rest) = path.strip_prefix(r"\\?\UNC\") {
        return format!(r"\\{rest}");
    }
    if let Some(rest) = path.strip_prefix(r"\\?\") {
        return rest.to_string();
    }
    path.to_string()
}

/// 落盘配置。
pub fn save(app: &AppHandle, cfg: &AppConfig) -> Result<(), String> {
    let store = app.store(STORE_FILE).map_err(|e| e.to_string())?;
    let value = serde_json::to_value(cfg).map_err(|e| e.to_string())?;
    store.set(CONFIG_KEY, value);
    store.save().map_err(|e| e.to_string())
}
