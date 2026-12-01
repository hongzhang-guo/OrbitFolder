//! 文件系统引擎：异步目录扫描、排序过滤、打开 / 资源管理器定位。

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

#[cfg(windows)]
use std::os::windows::fs::MetadataExt;

/// 目录项统一结构（前端 `FileEntry` 与此一一对应）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileEntry {
    pub name: String,
    pub path: String,
    pub is_dir: bool,
    pub ext: String,
    pub size: u64,
    /// 修改时间：Unix 毫秒时间戳
    pub modified: u64,
}

const SKIP_NAMES: [&str; 4] = [
    "$RECYCLE.BIN",
    "System Volume Information",
    "desktop.ini",
    "Thumbs.db",
];

fn is_hidden(entry: &std::fs::DirEntry, md: &std::fs::Metadata) -> bool {
    let name = entry.file_name();
    let name = name.to_string_lossy();
    if name.starts_with('.') {
        return true;
    }
    #[cfg(windows)]
    {
        if md.file_attributes() & 0x2 != 0 {
            return true;
        }
    }
    false
}

fn to_entry(entry: &std::fs::DirEntry) -> Option<FileEntry> {
    let md = entry.metadata().ok()?;
    let path = entry.path();
    let name = entry.file_name().to_string_lossy().to_string();
    let is_dir = md.is_dir();
    let ext = if is_dir {
        String::new()
    } else {
        path.extension()
            .map(|e| e.to_string_lossy().to_lowercase())
            .unwrap_or_default()
    };
    let modified = md
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);

    if !is_dir && SKIP_NAMES.contains(&name.as_str()) {
        return None;
    }

    Some(FileEntry {
        name,
        path: path.to_string_lossy().to_string(),
        is_dir,
        ext,
        size: if is_dir { 0 } else { md.len() },
        modified,
    })
}

fn scan_blocking(path: PathBuf, show_hidden: bool) -> Result<Vec<FileEntry>, String> {
    if !path.exists() {
        return Err(format!("路径不存在：{}", path.display()));
    }
    if !path.is_dir() {
        return Err(format!("不是文件夹：{}", path.display()));
    }

    let read = std::fs::read_dir(&path).map_err(|e| format!("读取目录失败：{e}"))?;
    let mut out: Vec<FileEntry> = Vec::new();

    for entry in read.flatten() {
        let md = match entry.metadata() {
            Ok(m) => m,
            Err(_) => continue,
        };
        if !show_hidden && is_hidden(&entry, &md) {
            continue;
        }
        if let Some(item) = to_entry(&entry) {
            out.push(item);
        }
    }

    // 文件夹优先，其次名称不区分大小写升序
    out.sort_by(|a, b| match (a.is_dir, b.is_dir) {
        (true, false) => std::cmp::Ordering::Less,
        (false, true) => std::cmp::Ordering::Greater,
        _ => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
    });

    Ok(out)
}

/// 异步读取目录（内部走阻塞线程池，避免卡住 UI 线程）
#[tauri::command]
pub async fn list_directory(path: String, show_hidden: bool) -> Result<Vec<FileEntry>, String> {
    tauri::async_runtime::spawn_blocking(move || scan_blocking(PathBuf::from(path), show_hidden))
        .await
        .map_err(|e| format!("目录扫描任务异常：{e}"))?
}

/// 用系统默认程序打开文件或文件夹
#[tauri::command]
pub fn open_path(app: tauri::AppHandle, path: String) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    app.opener()
        .open_path(path, None::<&str>)
        .map_err(|e| format!("打开失败：{e}"))
}

/// 在资源管理器中高亮定位文件 / 文件夹
#[tauri::command]
pub fn reveal_in_explorer(app: tauri::AppHandle, path: String) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    app.opener()
        .reveal_item_in_dir(path)
        .map_err(|e| format!("定位失败：{e}"))
}

/// canonicalize 在 Windows 上会带出 `\\?\` 前缀，资源管理器与
/// `explorer /select,` 对它有兼容问题（也会在界面上显示得很丑），
/// 所以本地盘统一去掉前缀，UNC 路径还原成 `\\server\share`。
fn normalize_dir(dir: &Path) -> PathBuf {
    let canonical = dir.canonicalize().unwrap_or_else(|_| dir.to_path_buf());
    let text = canonical.to_string_lossy().to_string();
    if let Some(rest) = text.strip_prefix(r"\\?\UNC\") {
        return PathBuf::from(format!(r"\\{rest}"));
    }
    if let Some(rest) = text.strip_prefix(r"\\?\") {
        return PathBuf::from(rest.to_string());
    }
    canonical
}

/// 把拖入的路径中有意义的文件夹收进收藏（文件则取其父目录）。
/// 返回去重后的最新配置。
#[tauri::command]
pub fn add_pinned_dirs(
    app: tauri::AppHandle,
    paths: Vec<String>,
) -> Result<super::config::AppConfig, String> {
    let mut config = super::config::load(&app);

    for raw in paths {
        let p = Path::new(&raw);
        let dir: PathBuf = if p.is_dir() {
            p.to_path_buf()
        } else if let Some(parent) = p.parent() {
            parent.to_path_buf()
        } else {
            continue;
        };

        let dir = normalize_dir(&dir);
        let canonical = dir.to_string_lossy().to_string();
        if config.pinned_dirs.iter().any(|d| d.path == canonical) {
            continue;
        }

        let name = dir
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| canonical.clone());

        config.pinned_dirs.push(super::config::PinnedDir {
            id: format!("pinned-{}", config.pinned_dirs.len() + 1),
            name,
            path: canonical,
            color: None,
        });
    }

    super::config::save(&app, &config)?;
    Ok(config)
}
