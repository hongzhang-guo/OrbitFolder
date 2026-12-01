# OrbitFolder 架构设计

本文档描述 OrbitFolder 的整体架构、核心算法与关键工程约束，是阅读源码前的第一入口。实现细节以 `src-tauri/src` 与 `src` 下的代码为准。

---

## 1. 项目概述

OrbitFolder 是面向 Windows 10 / 11 的轻量级悬浮目录启动器。它以一个常驻屏幕边缘的极简悬浮球为入口，点击后围绕球心以圆形（Radial Menu）弹性展开收藏的常用目录；点击子文件夹平滑切换到下一级圆环，点击文件调用系统默认程序打开。

设计上刻意避开传统窗口式文件管理器的层级视觉，用「球 → 环 → 环」的空间隐喻承载高频路径的访问，目标是把「打开某个常用目录」从数次点击压缩为一次点击加一次位移。

---

## 2. 设计目标

| 目标 | 具体要求 |
| :--- | :--- |
| 视觉克制 | 无边框、无标题栏、无任务栏图标，常驻时不打断当前工作 |
| 展开零跳变 | 窗口在 64×64 与 460×460 之间切换时，悬浮球在屏幕上的绝对位置必须保持不变 |
| 空间自适应 | 依据球体在屏幕中的位置自动选择全圆 / 半圆 / 扇形，保证展开内容不越出工作区 |
| 交互不误判 | 拖拽与点击、展开与失焦收起之间必须严格隔离，不允许出现「刚展开就收起」 |
| 体积与依赖 | 不引入重型 UI 组件库，界面全部由 CSS 自定义属性与内联 SVG 构建 |

---

## 3. 技术栈

| 层 | 选型 |
| :--- | :--- |
| 桌面容器 | Tauri v2（WebView2 渲染，Rust 宿主） |
| 前端 | Vue 3 `<script setup lang="ts">` + TypeScript + Vite |
| 样式 | 纯 CSS3 + CSS Custom Properties（iOS 风格设计令牌），无组件库 |
| 状态与持久化 | `tauri-plugin-store`（JSON 落在用户配置目录） |
| 系统集成 | `tauri-plugin-opener`、`tauri-plugin-dialog`、`tray-icon`、`tauri-plugin-global-shortcut` |
| 原生能力 | Win32（`windows` crate）：系统图标提取、OLE 拖拽 |

---

## 4. 架构总览

单进程架构：Rust 宿主负责窗口几何、文件系统、系统集成与原生能力，WebView 只负责渲染与交互状态。

| 层 | 模块 | 职责 |
| :--- | :--- | :--- |
| 宿主 | `lib.rs` | Builder、命令注册、系统托盘、全局快捷键、失焦事件派发 |
| 宿主 | `window_ctrl.rs` | DPI 感知的窗口缩放、工作区钳制、扇区决策、边缘吸附 |
| 宿主 | `fs_engine.rs` | 异步目录扫描与排序、打开 / 定位、拖入路径收藏 |
| 宿主 | `config.rs` | 配置读写与兼容清洗 |
| 宿主 | `sysicon.rs` | `sysicon://` 自定义协议，Win32 系统图标提取与缓存 |
| 宿主 | `drag_out.rs` | 原生 OLE 拖出，把节点文件交给系统拖放目标 |
| 渲染 | `App.vue` | 状态机编排：相位、展开 / 收起、失焦、托盘事件、右键菜单 |
| 渲染 | `composables/useRadialLayout.ts` | 极坐标布局、扇区路径、分页偏移 |
| 渲染 | `composables/useDirectoryNav.ts` | 目录栈、加载缓存、根环重建 |
| 渲染 | `components/*.vue` | 悬浮球、圆环容器、圆形节点、右键胶囊 |

数据流：用户交互 → Vue 状态 → `invoke` 命令 → Rust 处理 → 返回结构化元数据（锚点、扇区、条目）→ 渲染层按元数据布局。前端不自行推测窗口几何，所有与屏幕坐标相关的计算都在 Rust 侧完成。

---

## 5. 窗口状态机与防跳变

### 5.1 三种状态

| 状态 | 窗口尺寸 | 说明 |
| :--- | :--- | :--- |
| 收起态 | 64 × 64 | 48px 球体 + 四周各 8px 投影余量 |
| 展开态 | 460 × 460 | 圆环画布，半径默认 150px |
| 休眠态 | 64 × 64 | 收起后无操作 3 秒，球体透明度降至 0.48 |

```mermaid
stateDiagram-v2
    [*] --> Collapsed
    Collapsed --> Expanded: 点击 / 全局快捷键
    Expanded --> Collapsed: 空白处点击 / 右键中心圆 / 失焦 / 回到根再返回
    Collapsed --> Sleeping: 无操作 3 秒
    Sleeping --> Collapsed: 指针移入
    Expanded --> Expanded: 进入子目录 / 滚轮翻页
```

### 5.2 锚点零跳变的计算方式

收起态下球心位于窗口中心 `(wx + 32, wy + 32)`。展开时若简单地把窗口左上角设为 `(cx - 230, cy - 230)`，一旦球体贴近屏幕边缘，窗口会被工作区边界推回，导致球心相对画布偏移，视觉上出现跳变。因此展开过程分四步：

1. 以逻辑坐标读取窗口位置与尺寸，乘以 `scale_factor` 换算为物理像素，得到球心 `(cx, cy)`。
2. 计算理想左上角 `(cx - 230, cy - 230)`，并钳制进当前显示器工作区，得到实际左上角 `(wx, wy)`。
3. 同步设置窗口尺寸为 460×460 并移动到 `(wx, wy)`。
4. 把真实相对锚点 `anchor = (cx - wx, cy - wy)` 回传给前端，前端围绕该锚点渲染圆环。

收起时反向执行：按保存的球心 `(cx, cy)` 把窗口缩回 64×64 并定位到 `(cx - 32, cy - 32)`，因此球体在屏幕上的绝对位置始终不变。

前端在调用展开命令期间会置 `resizing` 标记隐藏球体，拿到锚点后与相位切换在同一次渲染提交中完成，避免中间帧出现球体闪动。

---

## 6. 自适应扇区布局

展开形态由球心到工作区四边的距离决定，安全阈值为 190px。

| 球心位置 | 形态 | 角度区间 | 单页上限 |
| :--- | :--- | :--- | :--- |
| 距四边均大于 190px | 全圆 | −90° → 270° | 8 |
| 贴近单边 | 半圆（朝屏幕内侧） | 依贴边方向取 180° | 5 |
| 贴近四角 | 扇形（朝屏幕中心） | 110° | 4 |

极坐标排布公式（半径 `r`，当前页 `N` 项，索引 `i`）：

- 全圆：`θᵢ = -π/2 + 2πi / N`
- 半圆与扇形：`θᵢ = θstart + (θend − θstart) × (i + 0.5) / N`
- 相对锚点：`xᵢ = r·cos θᵢ`，`yᵢ = r·sin θᵢ`

半圆与扇形用 `(i + 0.5)` 而非 `i`，使首尾节点落在区间内侧而非压在线段端点上，视觉上首尾对称留白。

---

## 7. 目录导航与分页

- **导航栈**：进入子目录时把当前层级压栈，返回时出栈；栈深为 1 时即根环，此时中心圆承担「返回即收起」的语义。
- **加载缓存**：同一路径的目录条目在会话内缓存，返回上一级不重新扫盘；收藏变更时只失效根环。
- **分页**：条目数超过当前形态的单页上限时，按页切分，鼠标滚轮在页间循环切换，圆环外围用弧形指示点标记页码。
- **切换动画**：旧圆环收缩淡出后新一圈节点从圆心向外按顺时针 18ms 阶梯延迟绽放，用类弹簧缓动 `cubic-bezier(0.22, 1.25, 0.36, 1)`。

---

## 8. 前后端数据契约

### 8.1 命令清单

| 命令 | 入参 | 返回 | 职责 |
| :--- | :--- | :--- | :--- |
| `get_config` | — | `AppConfig` | 读取坐标、收藏与布局参数 |
| `save_config` | `config: AppConfig` | `Result<(), String>` | 持久化配置 |
| `list_directory` | `path`, `showHidden` | `Vec<FileEntry>` | 异步扫描目录，过滤隐藏项，文件夹优先 |
| `open_path` | `path` | `Result<(), String>` | 以系统默认程序打开 |
| `reveal_in_explorer` | `path` | `Result<(), String>` | `explorer /select,` 定位 |
| `add_pinned_dirs` | `paths: Vec<String>` | `AppConfig` | 拖入路径收藏，文件取其父目录 |
| `expand_orb_window` | — | `ExpandLayoutMeta` | 无跳变扩容并返回锚点与扇区 |
| `collapse_orb_window` | — | `Result<(), String>` | 还原到原球心的 64×64 |
| `dock_orb_if_needed` | — | `DockState` | 边缘吸附并持久化球心 |
| `start_file_drag` | `paths: Vec<String>` | `Result<(), String>` | 触发原生 OLE 拖出 |

Tauri v2 会把前端传入的 camelCase 参数自动映射到 Rust 的 snake_case 形参。

### 8.2 核心类型

```ts
export interface FileEntry {
  name: string
  path: string
  is_dir: boolean
  ext: string
  size: number
  modified: number
}

export interface ExpandLayoutMeta {
  anchor_x: number
  anchor_y: number
  mode: 'full' | 'half' | 'corner'
  start_deg: number
  end_deg: number
  max_items: number
}

export interface AppConfig {
  orb: { x: number; y: number; auto_dock_edge: boolean; idle_opacity: number }
  layout: { radius: number; show_hidden_files: boolean }
  pinned_dirs: PinnedDir[]
}
```

---

## 9. 图标系统

分两级，按可用性回退：

1. **内置 SVG 分类图标**：文件夹、代码、PDF、办公文档、图片、音视频、压缩包、可执行文件、通用文件。零编译风险，浅色 / 深色主题下描边色由 CSS 变量控制。
2. **系统原生图标**：注册自定义协议 `sysicon`，Windows 下实际访问地址为 `http://sysicon.localhost/?path=<urlencoded>`。Rust 侧用 `SHGetFileInfoW` 取大图标，`GetDIBits` 读位图（高度取负表示自上而下），老式无 alpha 图标用 1bpp 掩码补齐透明度，再编码为 PNG。缓存按「文件夹取完整路径、文件取扩展名」做 300 条 LRU，失败结果同样缓存以免反复触发 Win32 调用。

前端用 `<img>` 加载原生图标，`@error` 时回退到内置 SVG。策略上**只给文件使用原生图标，文件夹保持统一 SVG**，避免整圈五颜六色破坏视觉一致性。

---

## 10. 拖拽体系

| 方向 | 实现 |
| :--- | :--- |
| 拖入（资源管理器 → 球体） | Tauri 窗口拖放事件，Rust 侧用 `Path::is_dir()` 判定，文件自动取父目录，去重后落盘 |
| 拖出（节点 → 其他程序） | 原生 OLE：`ILCreateFromPathW` → `SHCreateShellItemArrayFromIDLists` → `BindToHandler(BHID_DataObject)` 借用 Shell 的 `IDataObject`（自带 `CF_HDROP` 等格式），配合最小 `IDropSource` 调用 `DoDragDrop` |

拖出的两个细节：

- `DoDragDrop` 会阻塞至落点确定，因此通过 `run_on_main_thread` 派发，IPC 调用本身立即返回。
- 只声明 `DROPEFFECT_COPY`，避免用户误操作把文件从原位置移走。

没有采用 `tauri-plugin-drag`：它依赖的 `drag` crate 锁定 gtk 0.18，而 Tauri 2.13 已使用 gtk 0.19，两者在 `links = "gdk-3"` 上硬冲突，引入会导致整个框架降级。

---

## 11. 关键工程约束

以下约束在实现中属于硬性要求，改动相关代码时不要回退：

1. `tauri.conf.json` 必须保留 `shadow: false`，否则圆窗口外会浮现 DWM 矩形阴影。
2. **禁止使用 `data-tauri-drag-region`**，它会吞掉球体上的点击事件；拖拽用指针位移自行判定（阈值 5px）。
3. 展开窗口的左上角必须钳制进 `work_area`，并把真实锚点回传前端，不允许假设圆心恒定在画布中心。
4. 展开后 250ms 内忽略失焦事件；系统目录选择框打开期间同样忽略，防止误收起。
5. 收起态 64px 窗口容不下大范围模糊投影，球体投影必须在窗口边界内归零，否则会被裁成方形。
6. `capabilities/default.json` 必须显式声明 `core:default`、`core:window:allow-start-dragging`、`core:window:allow-set-size`、`core:window:allow-set-position`、`opener:default`、`dialog:default`、`store:default`。

---

## 12. 目录结构

```text
OrbitFolder/
├── src/
│   ├── types/index.ts              # 前后端共享类型
│   ├── styles/ios-tokens.css       # 亮暗色玻璃材质、阴影、缓动令牌
│   ├── composables/
│   │   ├── useRadialLayout.ts      # 极坐标与分页算法
│   │   └── useDirectoryNav.ts      # 目录栈与缓存
│   ├── components/
│   │   ├── FloatingOrb.vue         # 悬浮球本体
│   │   ├── RadialMenu.vue          # 圆环容器与滚轮分页
│   │   ├── RadialNode.vue          # 圆形节点
│   │   └── ContextPill.vue         # 右键微菜单
│   └── App.vue
└── src-tauri/
    ├── capabilities/default.json
    ├── tauri.conf.json
    └── src/
        ├── lib.rs
        ├── config.rs
        ├── fs_engine.rs
        ├── window_ctrl.rs
        ├── sysicon.rs
        └── drag_out.rs
```

---

## 13. 演进路线

| 阶段 | 内容 | 状态 |
| :--- | :--- | :--- |
| M1 | 骨架、透明置顶窗口、拖拽与贴边休眠、无跳变缩放、失焦收起 | 完成 |
| M2 | 自适应极坐标布局、阶梯动效、多级下钻、滚轮分页、悬停胶囊、右键微菜单 | 完成 |
| M3 | 真实目录读取、拖入收藏、系统托盘、亮暗色自适应 | 完成 |
| M4 | 原生图标协议、全局快捷键、向外拖出文件 | 完成 |

后续可能的方向：拖拽时的自定义缩略图预览（`IDragSourceHelper`）、收藏分组、快速搜索过滤、开机自启开关。
