//! OrbitFolder —— Tauri v2 应用入口：命令注册、系统托盘、失焦事件派发。

mod config;
mod fs_engine;
mod window_ctrl;

use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Emitter, Manager};

// ── 配置读写 ────────────────────────────────────────────────

#[tauri::command]
fn get_config(app: AppHandle) -> config::AppConfig {
    config::load(&app)
}

#[tauri::command]
fn save_config(app: AppHandle, config: config::AppConfig) -> Result<(), String> {
    config::save(&app, &config)
}

// ── 窗口态 ─────────────────────────────────────────────────

#[tauri::command]
fn expand_orb_window(app: AppHandle) -> Result<window_ctrl::ExpandLayoutMeta, String> {
    window_ctrl::expand(&app)
}

#[tauri::command]
fn collapse_orb_window(app: AppHandle) -> Result<(), String> {
    window_ctrl::collapse(&app)
}

#[tauri::command]
fn dock_orb_if_needed(app: AppHandle) -> Result<window_ctrl::DockState, String> {
    window_ctrl::dock(&app)
}

// ── 系统托盘 ───────────────────────────────────────────────

fn build_tray(app: &AppHandle) -> tauri::Result<()> {
    let add = MenuItem::with_id(app, "add_pinned", "添加收藏目录…", true, None::<&str>)?;
    let reset = MenuItem::with_id(app, "reset_orb", "重置悬浮球到屏幕右侧居中", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "退出 OrbitFolder", true, None::<&str>)?;
    let sep = PredefinedMenuItem::separator(app)?;
    let menu = Menu::with_items(app, &[&add, &reset, &sep, &quit])?;

    let icon = app.default_window_icon().cloned().or_else(|| {
        tauri::image::Image::from_bytes(include_bytes!("../icons/32x32.png"))
            .ok()
    });

    let mut builder = TrayIconBuilder::with_id("orbit-tray")
        .tooltip("OrbitFolder")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "add_pinned" => {
                if let Some(win) = app.get_webview_window("main") {
                    let _ = win.emit("tray-add-folder", ());
                    let _ = win.set_focus();
                }
            }
            "reset_orb" => {
                if let Err(err) = window_ctrl::reset(app) {
                    eprintln!("[orbit] 重置悬浮球失败: {err}");
                }
                if let Some(win) = app.get_webview_window("main") {
                    let _ = win.emit("orb-reset", ());
                }
            }
            "quit" => {
                app.exit(0);
            }
            _ => {}
        });

    if let Some(img) = icon {
        builder = builder.icon(img);
    }

    builder.build(app)?;
    Ok(())
}

// ── 启动 ───────────────────────────────────────────────────

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_store::Builder::new().build())
        .manage(window_ctrl::WinState::default())
        .invoke_handler(tauri::generate_handler![
            get_config,
            save_config,
            expand_orb_window,
            collapse_orb_window,
            dock_orb_if_needed,
            fs_engine::list_directory,
            fs_engine::open_path,
            fs_engine::reveal_in_explorer,
            fs_engine::add_pinned_dirs,
        ])
        .setup(|app| {
            let handle = app.handle().clone();
            let cfg = config::load(&handle);

            if let Some(win) = app.get_webview_window("main") {
                // 先落位再显示，避免窗口在默认位置闪一下
                window_ctrl::apply_initial_position(&win, &cfg);

                let emitter = win.clone();
                win.on_window_event(move |event| {
                    if let tauri::WindowEvent::Focused(false) = event {
                        let _ = emitter.emit("orb-blur", ());
                    }
                });

                win.show()?;
            }

            build_tray(&handle)?;
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("OrbitFolder 启动失败");
}
