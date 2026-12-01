/**
 * 前后端统一数据契约。
 * 字段命名严格对应 Rust 侧结构体（serde 默认 snake_case 直出），
 * 修改任一侧必须同步另一侧。
 */

export interface PinnedDir {
  id: string
  name: string
  path: string
  color?: string
}

export interface FileEntry {
  name: string
  path: string
  is_dir: boolean
  ext: string
  size: number
  /** Unix 毫秒时间戳 */
  modified: number
}

/** 展开形态：全圆 / 半圆 / 贴角扇形 */
export type ExpandMode = 'full' | 'half' | 'corner'

export interface ExpandLayoutMeta {
  anchor_x: number
  anchor_y: number
  mode: ExpandMode
  start_deg: number
  end_deg: number
  max_items: number
}

export interface OrbConfig {
  x: number
  y: number
  auto_dock_edge: boolean
  idle_opacity: number
}

export interface LayoutConfig {
  radius: number
  show_hidden_files: boolean
}

export interface AppConfig {
  orb: OrbConfig
  layout: LayoutConfig
  pinned_dirs: PinnedDir[]
}

export interface DockState {
  x: number
  y: number
  docked: boolean
  edge: string
}

/** 图标键：一套风格统一的内联 SVG，Phase 1 全部走这里 */
export type IconKey =
  | 'orbit'
  | 'folder'
  | 'code'
  | 'pdf'
  | 'word'
  | 'excel'
  | 'ppt'
  | 'image'
  | 'video'
  | 'audio'
  | 'archive'
  | 'app'
  | 'file'
  | 'plus'
  | 'back'
  | 'grid'

/** 圆环节点模型：目录 / 文件 / 特殊动作（添加收藏） */
export type MenuItemKind = 'dir' | 'file' | 'action'

export interface MenuItemModel {
  id: string
  kind: MenuItemKind
  label: string
  path: string
  isDir: boolean
  ext: string
  icon: IconKey
  /** Phase 2：Windows 原生图标地址（sysicon 协议），加载失败时回退到 icon */
  iconUrl?: string
}

export type PillActionId =
  | 'open'
  | 'reveal'
  | 'copy-path'
  | 'unpin'

export interface PillAction {
  id: PillActionId
  label: string
  danger?: boolean
}
