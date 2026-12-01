//! 窗口控制：DPI 感知的动态缩放、显示器工作区钳制、扇区决策、边缘吸附。
//!
//! 关键不变量：无论展开还是收起，悬浮球在**屏幕坐标系**中的中心点始终不变。
//! 因此展开时窗口左上角并非恒定 `(cx-230, cy-230)`，而是钳制到工作区后的
//! `(wx, wy)`，真实锚点 `anchor = (cx - wx, cy - wy)` 回传前端用于渲染圆环。

use serde::Serialize;
use std::sync::Mutex;
use tauri::{AppHandle, LogicalPosition, LogicalSize, Manager, WebviewWindow};

use crate::config::AppConfig;

/// 收起态窗口边长（逻辑像素）：48px 球体 + 四周 8px 投影留白
pub const COLLAPSED_SIZE: f64 = 64.0;
/// 展开态窗口边长（逻辑像素）
pub const EXPANDED_SIZE: f64 = 460.0;
/// 判定"贴近屏幕边缘"的安全阈值（逻辑像素）
const EDGE_THRESHOLD: f64 = 190.0;
/// 贴角扇形的开口角宽度（度）
const CORNER_SPAN: f64 = 110.0;
/// 拖拽结束后的吸附判定距离（逻辑像素）
const EDGE_SNAP: f64 = 16.0;

/// 运行期窗口状态：记录悬浮球中心的屏幕坐标（逻辑像素）
#[derive(Default)]
pub struct WinState {
    pub center: Mutex<Option<(f64, f64)>>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ExpandLayoutMeta {
    pub anchor_x: f64,
    pub anchor_y: f64,
    pub mode: String,
    pub start_deg: f64,
    pub end_deg: f64,
    pub max_items: u32,
}

#[derive(Debug, Clone, Serialize)]
pub struct DockState {
    pub x: f64,
    pub y: f64,
    pub docked: bool,
    pub edge: String,
}

/// 当前显示器工作区（已扣除任务栏），返回逻辑像素 `(x, y, width, height)`
fn work_area(win: &WebviewWindow) -> (f64, f64, f64, f64) {
    let monitor = win
        .current_monitor()
        .ok()
        .flatten()
        .or_else(|| win.primary_monitor().ok().flatten());

    if let Some(m) = monitor {
        let sf = if m.scale_factor() > 0.0 {
            m.scale_factor()
        } else {
            1.0
        };
        let wa = m.work_area();
        let x = wa.position.x as f64 / sf;
        let y = wa.position.y as f64 / sf;
        let w = wa.size.width as f64 / sf;
        let h = wa.size.height as f64 / sf;
        if w > 0.0 && h > 0.0 {
            return (x, y, w, h);
        }
    }
    (0.0, 0.0, 1920.0, 1080.0)
}

/// 读取当前窗口左上角逻辑坐标
fn logical_origin(win: &WebviewWindow) -> Result<(f64, f64), String> {
    let sf = win.scale_factor().map_err(|e| e.to_string())?;
    let pos = win.outer_position().map_err(|e| e.to_string())?;
    Ok((pos.x as f64 / sf, pos.y as f64 / sf))
}

/// 由悬浮球中心与工作区的位置关系推导展开形态与扇区角度。
/// 角度采用屏幕坐标系（y 轴向下），0° 指向右，90° 指向下。
fn decide_sector(cx: f64, cy: f64, area: (f64, f64, f64, f64)) -> (String, f64, f64, u32) {
    let (ax, ay, aw, ah) = area;
    let left = cx - ax;
    let right = ax + aw - cx;
    let top = cy - ay;
    let bottom = ay + ah - cy;

    let near_l = left < EDGE_THRESHOLD;
    let near_r = right < EDGE_THRESHOLD;
    let near_t = top < EDGE_THRESHOLD;
    let near_b = bottom < EDGE_THRESHOLD;

    if !near_l && !near_r && !near_t && !near_b {
        // 屏幕中央区域：360° 全圆
        return ("full".into(), -90.0, 270.0, 8);
    }

    if (near_l || near_r) && (near_t || near_b) {
        // 贴角：向屏幕中心方向张开 110°
        let dir = match (near_l, near_t) {
            (true, true) => 45.0,     // 左上角 → 右下方
            (true, false) => -45.0,   // 左下角 → 右上方
            (false, true) => 135.0,   // 右上角 → 左下方
            (false, false) => -135.0, // 右下角 → 左上方
        };
        return (
            "corner".into(),
            dir - CORNER_SPAN / 2.0,
            dir + CORNER_SPAN / 2.0,
            4,
        );
    }

    // 贴单边：向内 180°
    if near_l {
        ("half".into(), -90.0, 90.0, 5)
    } else if near_r {
        ("half".into(), 90.0, 270.0, 5)
    } else if near_t {
        ("half".into(), 0.0, 180.0, 5)
    } else {
        ("half".into(), 180.0, 360.0, 5)
    }
}

/// 展开：保持球心不动地把窗口扩容到 460x460，并回传锚点与扇区参数
pub fn expand(app: &AppHandle) -> Result<ExpandLayoutMeta, String> {
    let win = app
        .get_webview_window("main")
        .ok_or_else(|| "主窗口不存在".to_string())?;

    let (ox, oy) = logical_origin(&win)?;
    let cx = ox + COLLAPSED_SIZE / 2.0;
    let cy = oy + COLLAPSED_SIZE / 2.0;

    let area = work_area(&win);
    let (ax, ay, aw, ah) = area;

    // 理想左上角
    let ideal_x = cx - EXPANDED_SIZE / 2.0;
    let ideal_y = cy - EXPANDED_SIZE / 2.0;
    // 钳制进工作区（工作区比展开窗口还小时贴住左上角）
    let max_x = (ax + aw - EXPANDED_SIZE).max(ax);
    let max_y = (ay + ah - EXPANDED_SIZE).max(ay);
    let wx = ideal_x.clamp(ax, max_x);
    let wy = ideal_y.clamp(ay, max_y);

    if let Ok(mut guard) = app.state::<WinState>().center.lock() {
        *guard = Some((cx, cy));
    }

    // 先定尺寸再定位：两次 set 在同一事件循环批次内完成，肉眼不可见
    win.set_size(LogicalSize::new(EXPANDED_SIZE, EXPANDED_SIZE))
        .map_err(|e| e.to_string())?;
    win.set_position(LogicalPosition::new(wx, wy))
        .map_err(|e| e.to_string())?;

    let (mode, start_deg, end_deg, max_items) = decide_sector(cx, cy, area);

    Ok(ExpandLayoutMeta {
        anchor_x: cx - wx,
        anchor_y: cy - wy,
        mode,
        start_deg,
        end_deg,
        max_items,
    })
}

/// 收起：把窗口缩回 64x64 并定位到原球心处，保证零位移
pub fn collapse(app: &AppHandle) -> Result<(), String> {
    let win = app
        .get_webview_window("main")
        .ok_or_else(|| "主窗口不存在".to_string())?;

    let stored = app
        .state::<WinState>()
        .center
        .lock()
        .ok()
        .and_then(|g| *g);

    let (cx, cy) = match stored {
        Some(c) => c,
        None => {
            let (ox, oy) = logical_origin(&win)?;
            (
                ox + EXPANDED_SIZE / 2.0,
                oy + EXPANDED_SIZE / 2.0,
            )
        }
    };

    win.set_size(LogicalSize::new(COLLAPSED_SIZE, COLLAPSED_SIZE))
        .map_err(|e| e.to_string())?;
    win.set_position(LogicalPosition::new(
        cx - COLLAPSED_SIZE / 2.0,
        cy - COLLAPSED_SIZE / 2.0,
    ))
    .map_err(|e| e.to_string())?;

    Ok(())
}

/// 拖拽结束后调用：必要时吸附到最近的屏幕边缘，并持久化球心坐标
pub fn dock(app: &AppHandle) -> Result<DockState, String> {
    let win = app
        .get_webview_window("main")
        .ok_or_else(|| "主窗口不存在".to_string())?;

    let mut cfg = crate::config::load(app);
    let (ox, oy) = logical_origin(&win)?;
    let mut cx = ox + COLLAPSED_SIZE / 2.0;
    let mut cy = oy + COLLAPSED_SIZE / 2.0;

    let (ax, ay, aw, ah) = work_area(&win);
    let mut docked = false;
    let mut edge = String::from("none");

    // 球半径 24（48px 直径），吸附后球体外沿正好贴合工作区边界
    let inset = 24.0;
    if cfg.orb.auto_dock_edge {
        if (cx - ax) < EDGE_SNAP {
            cx = ax + inset;
            docked = true;
            edge = "left".into();
        } else if (ax + aw - cx) < EDGE_SNAP {
            cx = ax + aw - inset;
            docked = true;
            edge = "right".into();
        }
        if (cy - ay) < EDGE_SNAP {
            cy = ay + inset;
            docked = true;
            if edge == "none" {
                edge = "top".into();
            }
        } else if (ay + ah - cy) < EDGE_SNAP {
            cy = ay + ah - inset;
            docked = true;
            if edge == "none" {
                edge = "bottom".into();
            }
        }
    }

    if docked {
        win.set_position(LogicalPosition::new(
            cx - COLLAPSED_SIZE / 2.0,
            cy - COLLAPSED_SIZE / 2.0,
        ))
        .map_err(|e| e.to_string())?;
    }

    let moved = (cfg.orb.x - cx).abs() > 0.5 || (cfg.orb.y - cy).abs() > 0.5;
    if moved || docked {
        cfg.orb.x = cx;
        cfg.orb.y = cy;
        crate::config::save(app, &cfg)?;
    }

    Ok(DockState {
        x: cx,
        y: cy,
        docked,
        edge,
    })
}

/// 托盘「重置悬浮球位置」：屏幕右侧垂直居中
pub fn reset(app: &AppHandle) -> Result<DockState, String> {
    let win = app
        .get_webview_window("main")
        .ok_or_else(|| "主窗口不存在".to_string())?;

    let (ax, ay, aw, ah) = work_area(&win);
    let cx = ax + aw - 40.0;
    let cy = ay + ah / 2.0;

    win.set_size(LogicalSize::new(COLLAPSED_SIZE, COLLAPSED_SIZE))
        .map_err(|e| e.to_string())?;
    win.set_position(LogicalPosition::new(
        cx - COLLAPSED_SIZE / 2.0,
        cy - COLLAPSED_SIZE / 2.0,
    ))
    .map_err(|e| e.to_string())?;

    let mut cfg = crate::config::load(app);
    cfg.orb.x = cx;
    cfg.orb.y = cy;
    crate::config::save(app, &cfg)?;

    Ok(DockState {
        x: cx,
        y: cy,
        docked: true,
        edge: "right".into(),
    })
}

/// 启动落位：配置里的坐标越界或未初始化时，落到屏幕右侧垂直居中
pub fn apply_initial_position(win: &WebviewWindow, cfg: &AppConfig) {
    let (ax, ay, aw, ah) = work_area(win);
    let mut cx = cfg.orb.x;
    let mut cy = cfg.orb.y;

    let out_of_bounds =
        cx < ax || cy < ay || cx > ax + aw || cy > ay + ah || (cx == 0.0 && cy == 0.0);
    if out_of_bounds {
        cx = ax + aw - 40.0;
        cy = ay + ah / 2.0;
    }

    let _ = win.set_size(LogicalSize::new(COLLAPSED_SIZE, COLLAPSED_SIZE));
    let _ = win.set_position(LogicalPosition::new(
        cx - COLLAPSED_SIZE / 2.0,
        cy - COLLAPSED_SIZE / 2.0,
    ));
}
