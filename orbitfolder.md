# OrbitFolder 工程级开发方案

## 一、产品定位与核心形态

**OrbitFolder** 是一款面向 Windows 10/11 的轻量级 iOS 风格悬浮目录启动器。它以常驻屏幕的极简悬浮球为入口，点击后围绕球心以圆形（Radial Menu）弹性展开用户收藏的常用目录；点击子文件夹即可平滑切换至下一级圆环，点击文件直接调用系统默认程序打开，兼顾极简视觉与高频路径的毫秒级访问体验。

---

## 二、技术栈与依赖锁定

*   **核心框架**：Tauri v2 (Rust) + Vue 3 (`<script setup lang="ts">`) + Vite + TypeScript
*   **UI 与动效**：纯 CSS3 + CSS Custom Properties（iOS Design Tokens），使用类弹簧缓动曲线或 `motion-v` 物理插值，不引入重型桌面 UI 组件库以保证极简体积与流畅度
*   **Tauri v2 官方插件**：
    *   `tauri-plugin-opener`：调用系统默认关联程序打开文件与文件夹
    *   `tauri-plugin-dialog`：弹出原生目录选择器，用于新增收藏目录
    *   `tauri-plugin-store`：持久化存储悬浮球坐标、收藏目录列表及用户偏好配置
*   **系统托盘**：直接使用 Tauri v2 内置 `tray-icon` 特性，提供「添加收藏目录」「重置悬浮球位置」「退出」入口
*   **主窗口底层配置**（`tauri.conf.json`）：
    *   必须配置：`transparent: true`、`decorations: false`、`alwaysOnTop: true`、`skipTaskbar: true`、`resizable: false`
    *   **强制配置 `shadow: false`**：关闭 Windows DWM 窗口阴影，避免在圆形透明窗口外出现明显的矩形阴影边框

---

## 三、交互与视觉规范（iOS 质感落地）

### 1. 窗口三种状态流转
*   **休眠贴边态**：悬浮球收起且无操作超过 3 秒后，平滑降低透明度（如 `opacity: 0.48`），贴近屏幕左右边缘时自动吸附，最小化视觉干扰。
*   **唤醒悬浮态**：鼠标移入瞬间回弹至完全不透明并微放大（基础直径 `48px`），支持按住自由拖动，松手后持久化保存坐标。
*   **圆形展开态**：单击悬浮球，以球心为锚点向四周弹性展开第一级收藏目录环；点击子文件夹时，当前目录压栈，中心圆切换为当前文件夹信息与返回按钮，新一圈子项从圆心向外顺时针阶梯绽放。左键圆心返回上一级，右键圆心或点击空白区域收起。

### 2. 空间自适应扇区布局
展开前由 Rust 依据悬浮球中心坐标 $(c_x, c_y)$ 与当前显示器工作区四边距离（安全阈值 `190px`）自动决策展开形态：

| 悬浮球位置 | 展开形态 | 角度区间 | 单页节点上限 |
| :--- | :--- | :--- | :--- |
| 屏幕中央区域（距四边均大于 `190px`） | **360度全圆** | `-90` 度至 `270` 度 | 8 项 |
| 贴近左、右、上、下任一单边 | **180度向内半圆** | 指向屏幕内侧（首尾留白） | 5 项 |
| 贴近四个屏幕角落 | **110度象限扇形** | 指向屏幕中心区域 | 4 项 |

节点极坐标排布公式（半径为 $r$，当前页共 $N$ 项，索引 $i = 0, 1, \dots, N-1$）：
*   全圆模式：$\theta_i = -\frac{\pi}{2} + \frac{2\pi i}{N}$
*   半圆 / 扇形模式：$\theta_i = \theta_{\text{start}} + \frac{(\theta_{\text{end}} - \theta_{\text{start}}) \cdot (i + 0.5)}{N}$
*   相对锚点偏移：$x_i = r \cos\theta_i,\quad y_i = r \sin\theta_i$

### 3. 大目录分页与信息展示
*   **表盘滚轮翻页**：目录项超过当前形态的单页上限时，圆环外围展示极细弧形页码指示点，通过鼠标滚轮平滑旋转切换上下页。
*   **标签与提示**：节点默认显示图标与单行截断名称（最多 6 至 8 个字符）；悬停时节点微放大并在外侧或中心浮现完整文件名胶囊。
*   **视觉材质**：由于 Windows 透明 WebView2 的 CSS `backdrop-filter` 无法模糊底层桌面内容，节点底托采用高通透半透明渐变底色 + `1px solid rgba(255, 255, 255, 0.45)` 内高光描边 + 多层柔和弥散阴影，并通过 `prefers-color-scheme` 自动跟随系统亮暗色主题。

---

## 四、Windows + Tauri v2 五大核心防坑规范

1.  **动态窗口缩放防跳变算法**
    *   收起态窗口尺寸锁定为 `64x64` 逻辑像素（`48px` 球体 + 四周各 `8px` 投影留白），展开态窗口尺寸为 `460x460` 逻辑像素。
    *   **严禁假设展开后圆心恒定在 `(230, 230)`**：当悬浮球靠近屏幕边缘时，Rust 需按物理像素与 `scale_factor` 计算展开窗口的理想左上角 `(cx - 230, cy - 230)`，将其钳制（Clamp）在当前显示器工作区 `work_area` 内得到实际左上角 `(wx, wy)`，并把真实相对锚点 `anchor_x = cx - wx`、`anchor_y = cy - wy` 返回给前端。前端围绕 `(anchor_x, anchor_y)` 渲染圆环，确保展开与收起瞬间悬浮球位置零抖动。
2.  **拖拽与点击事件严格隔离**
    *   **禁止在悬浮球上使用 `data-tauri-drag-region`**，避免原生拖拽区吞掉点击事件。
    *   使用 `pointerdown`、`pointermove`、`pointerup` 自行判定：位移小于 `5px` 抬起触发点击展开；位移达到或超过 `5px` 立即调用 `getCurrentWindow().startDragging()` 进入系统原生拖拽，拖拽停止 `250ms` 后执行靠边检测与坐标持久化。
3.  **失焦自动收起防抖保护**
    *   Rust 监听 `WindowEvent::Focused(false)` 向前端派发 `orb-blur` 事件触发优雅收起，动画完毕（约 `220ms`）后再缩回 `64x64` 窗口。
    *   在触发展开后的 `250ms` 保护期内忽略 `orb-blur`，防止窗口重定位和重绘焦点时引发误收起。
4.  **ACL 权限显式声明**
    *   Tauri v2 默认最小权限，必须在 `src-tauri/capabilities/default.json` 中显式授予 `core:default`、`core:window:allow-start-dragging`、`core:window:allow-set-size`、`core:window:allow-set-position`、`opener:default`、`dialog:default`、`store:default`。
5.  **图标系统分阶段演进**
    *   **Phase 1（优先跑通与视觉统一）**：内置一套风格统一的 iOS 分类 SVG 图标（文件夹、代码、PDF、办公文档、图片、音视频、压缩包、可执行程序等），零编译风险且视觉高度统一。
    *   **Phase 2（增强系统原生图标）**：注册 Tauri 自定义协议 `sysicon://localhost?path=...`，Rust 侧通过 Win32 `SHGetFileInfoW` 提取高清系统图标并按扩展名做内存 LRU 缓存，提取失败时平滑回退到 Phase 1 图标。

---

## 五、前后端 IPC 接口与数据契约

### 1. Rust Command 清单

| Command 名称 | 输入参数 | 返回值 | 职责说明 |
| :--- | :--- | :--- | :--- |
| `get_config` | 无 | `AppConfig` | 读取悬浮球坐标、收藏目录与布局参数 |
| `save_config` | `config: AppConfig` | `Result<(), String>` | 持久化保存配置至本地 Store |
| `list_directory` | `path: String`, `show_hidden: bool` | `Vec<FileEntry>` | 异步读取目录，过滤系统隐藏项，按文件夹优先与名称排序 |
| `open_path` | `path: String` | `Result<(), String>` | 调用系统默认程序打开文件或目录 |
| `reveal_in_explorer` | `path: String` | `Result<(), String>` | 调用 `explorer /select,<path>` 高亮定位文件 |
| `expand_orb_window` | 无 | `ExpandLayoutMeta` | 无跳变扩容至 `460x460`，返回画布锚点与自适应扇区参数 |
| `collapse_orb_window` | 无 | `Result<(), String>` | 收起动画结束后将窗口还原至原球心处的 `64x64` |
| `dock_orb_if_needed` | 无 | `DockState` | 检测边缘吸附并持久化保存球心位置 |

### 2. 核心类型定义

```ts
export interface PinnedDir {
  id: string;
  name: string;
  path: string;
  color?: string;
}

export interface FileEntry {
  name: string;
  path: string;
  is_dir: boolean;
  ext: string;
  size: number;
  modified: number;
}

export interface ExpandLayoutMeta {
  anchor_x: number;
  anchor_y: number;
  mode: "full" | "half" | "corner";
  start_deg: number;
  end_deg: number;
  max_items: number;
}

export interface AppConfig {
  orb: {
    x: number;
    y: number;
    auto_dock_edge: boolean;
    idle_opacity: number;
  };
  layout: {
    radius: number;
    show_hidden_files: boolean;
  };
  pinned_dirs: PinnedDir[];
}
```

---

## 六、项目目录结构

```text
orbit-folder/
├── src/
│   ├── types/index.ts              # 统一前后端接口类型
│   ├── styles/ios-tokens.css       # iOS 亮暗色玻璃材质、阴影与缓动变量
│   ├── composables/
│   │   ├── useRadialLayout.ts      # 360度/180度/110度 极坐标与分页算法
│   │   └── useDirectoryNav.ts      # 目录栈管理（进栈/退栈/分页状态）
│   ├── components/
│   │   ├── FloatingOrb.vue         # 悬浮球本体（休眠贴边、拖拽与点击隔离）
│   │   ├── RadialMenu.vue          # 圆环容器（中心按钮、弧形分页点、滚轮翻页）
│   │   ├── RadialNode.vue          # 圆形节点（图标、弹簧动效、悬停胶囊）
│   │   └── ContextPill.vue         # 右键微操作菜单
│   └── App.vue
└── src-tauri/
    ├── capabilities/default.json   # Tauri v2 ACL 权限配置
    ├── tauri.conf.json             # 透明无边框置顶窗口配置
    └── src/
        ├── lib.rs                  # Tauri Builder、命令注册、托盘与失焦事件
        ├── config.rs               # 持久化配置管理
        ├── fs_engine.rs            # 异步目录扫描、排序过滤与系统打开
        └── window_ctrl.rs          # DPI 感知动态缩放、边界钳制与扇区计算
```

---

## 七、分阶段里程碑与 Agent 协作建议

### 实施路线
1.  **Milestone 1（骨架与窗口态）**：初始化项目与权限，跑通无边框全透明置顶窗口、悬浮球拖拽与贴边休眠、动态无跳变缩放及失焦收起。
2.  **Milestone 2（圆形交互与 iOS 视觉）**：完成自适应极坐标布局、弹簧阶梯动效、多级目录平滑下钻与返回、滚轮分页、悬停胶囊与右键微菜单。
3.  **Milestone 3（文件系统与托盘集成）**：接入真实目录读取与打开、拖入文件夹至悬浮球自动收藏、系统托盘菜单与亮暗色主题自适应。
4.  **Milestone 4（进阶增强，可选）**：增量接入 `sysicon://` Windows 原生图标缓存、全局快捷键呼出与 `tauri-plugin-drag` 向外拖拽文件。

### 配合 Coding Agent 的实践建议
*   **规范先行落盘**：将提示词文档保存为项目根目录的 `SPEC.md`，让 Agent 先读取规范再分步编码，防止长上下文中遗漏 `shadow: false` 或锚点坐标计算等底层约束。
*   **分轮次迭代图标**：优先用统一风格的 iOS 分类 SVG 跑通首版，体验流畅后再单独开一轮对话按需叠加 Win32 原生图标协议。
*   **首版必测三项手感**：将悬浮球拖到屏幕最右边缘点击测试是否切换为 180度半圆且球心不抖动；在文件数超过 15 个的目录测试滚轮翻页手感；展开状态下点击桌面其他软件测试是否干脆收起。