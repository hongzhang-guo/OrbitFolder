# 任务：开发 Windows 轻量级 iOS 风格圆形悬浮目录启动器（OrbitFolder）

你是一名精通 Tauri v2 (Rust)、Windows 桌面交互与现代前端动效的高级全栈工程师。请从零初始化并完整实现一个名为 **OrbitFolder** 的 Windows 桌面应用。

## 一、产品核心定位
一个常驻屏幕的极简悬浮球（类似 iOS AssistiveTouch）。点击悬浮球后，以球心为原点向四周呈**圆形（Radial Menu）**丝滑展开用户收藏的常用文件夹目录；点击任意子文件夹，下一级目录同样以圆形丝滑切换展开；点击文件直接用系统默认程序打开。整体视觉追求 iOS 的通透玻璃质感、极简克制与弹簧物理动效。

## 二、技术栈与环境约束
- **框架**：Tauri v2 (Rust) + Vue 3 (`<script setup lang="ts">`) + TypeScript + Vite
- **插件**：`tauri-plugin-opener`、`tauri-plugin-dialog`、`tauri-plugin-store`，以及 Tauri v2 内置 `tray-icon` 特性
- **样式**：纯 CSS3 + CSS Custom Properties（不引入 ElementPlus、AntDesign 等重型组件库，保持极简与轻量）
- **目标平台**：Windows 11 / 10（必须正确处理高 DPI 缩放）

## 三、目录结构规范
```text
orbit-folder/
├── src/
│   ├── types/index.ts              # 统一前后端数据类型
│   ├── styles/ios-tokens.css       # iOS 亮/暗色玻璃质感、阴影、弹簧缓动变量
│   ├── composables/
│   │   ├── useRadialLayout.ts      # 360度/180度/110度 极坐标计算与滚轮分页逻辑
│   │   └── useDirectoryNav.ts      # 目录导航栈（根目录/进栈/退栈/缓存）
│   ├── components/
│   │   ├── FloatingOrb.vue         # 悬浮球本体（休眠贴边、点击与拖拽隔离）
│   │   ├── RadialMenu.vue          # 圆环容器（中心返回钮、弧形分页点、滚轮监听）
│   │   ├── RadialNode.vue          # 单个节点（iOS 质感圆托、SVG 分类图标、悬停放大与完整名胶囊）
│   │   └── ContextPill.vue         # 右键微型胶囊菜单（定位文件/复制路径/移除收藏）
│   └── App.vue
└── src-tauri/
    ├── capabilities/default.json   # 显式配置 Tauri v2 所需窗口与插件权限
    ├── tauri.conf.json             # 透明无边框置顶窗口配置
    └── src/
        ├── lib.rs                  # Tauri Builder、命令注册、系统托盘与失焦事件
        ├── config.rs               # 持久化配置读写
        ├── fs_engine.rs            # 异步目录扫描、排序过滤、打开/定位文件
        └── window_ctrl.rs          # DPI 感知动态窗口缩放、屏幕边界钳制、扇区计算
```

## 四、关键技术与防坑硬性要求（必须严格遵守）

### 1. 窗口配置与 ACL 权限
- `tauri.conf.json` 主窗口必须配置：`transparent: true`, `decorations: false`, `alwaysOnTop: true`, `skipTaskbar: true`, `resizable: false`, `shadow: false`（关闭 Windows DWM 矩形阴影），初始尺寸 `width: 64`, `height: 64`。
- `capabilities/default.json` 必须完整声明 `core:default`, `core:window:allow-start-dragging`, `core:window:allow-set-size`, `core:window:allow-set-position`, `opener:default`, `dialog:default`, `store:default`。

### 2. 动态窗口缩放与防跳变数学模型（`window_ctrl.rs`）
- 收起态窗口为 `64x64` 逻辑像素，展开态窗口为 `460x460` 逻辑像素。
- 调用 `expand_orb_window` 时：
  1. 读取当前窗口物理位置与当前显示器的 `scale_factor` 及工作区边界（Work Area）。
  2. 计算收起态悬浮球中心的逻辑坐标 `(cx, cy)`。
  3. 计算展开窗口理想左上角 `(cx - 230, cy - 230)`，并将其钳制在显示器工作区内部得到实际左上角 `(wx, wy)`。
  4. 调用窗口 API 同步更新尺寸为 `460x460` 并移动到 `(wx, wy)`。
  5. 返回 `ExpandLayoutMeta`：包含悬浮球在展开画布内的精准相对坐标 `anchor_x = cx - wx`、`anchor_y = cy - wy`，以及根据 `(cx, cy)` 距屏幕四边距离（阈值 `190px`）计算出的展开模式：
     - 居中：`mode: "full"`, `start_deg: -90`, `end_deg: 270`, `max_items: 8`
     - 贴单边：`mode: "half"`（向屏幕内侧 180度展开）, `max_items: 5`
     - 贴四角：`mode: "corner"`（向屏幕中心 110度展开）, `max_items: 4`
- 调用 `collapse_orb_window` 时，利用保存的球心坐标 `(cx, cy)` 将窗口缩回 `64x64` 并定位到 `(cx - 32, cy - 32)`，确保收起瞬间悬浮球位置零偏移。

### 3. 拖拽与点击隔离
- **严禁使用 `data-tauri-drag-region`**。
- 在悬浮球上监听 `pointerdown` / `pointermove` / `pointerup`：
  - 若按下后指针位移大于等于 `5px`，立即调用 `getCurrentWindow().startDragging()` 触发原生拖拽，并标记本次为拖拽操作。
  - 若抬起时位移小于 `5px`，判定为点击，触发展开。
- 休眠态：收起状态下无操作超过 3 秒，悬浮球透明度平滑降至 `0.48`；鼠标移入时回弹至 `1.0` 并微放大。

### 4. 失焦自动收起
- 在 Rust 监听 `WindowEvent::Focused(false)` 向前端派发 `orb-blur` 事件，前端收到后播放收起动画，待动画结束（约 `220ms`）后再调用 `collapse_orb_window`。
- 展开操作发起后的 `250ms` 内忽略 `orb-blur`，防止窗口重定位导致的误收起。

### 5. iOS 视觉质感与圆形多级交互
- **玻璃拟态适配**：由于 Windows WebView2 的 `backdrop-filter` 无法模糊底层桌面，节点底托必须采用高通透半透明渐变底色 + `1px solid rgba(255,255,255,0.45)` 内高光描边 + 多层柔和弥散阴影，并基于 `prefers-color-scheme` 自动适配亮色与暗色模式。
- **弹簧动效**：使用类弹簧缓动（`cubic-bezier(0.22, 1.25, 0.36, 1)` 或物理插值），节点展开带 `18ms` 顺时针阶梯延迟（stagger）。
- **多级目录丝滑切换**：
  - 第 0 级（根环）：显示已收藏的常用目录 + 一个「+ 添加目录」快捷节点。
  - 点击任意子文件夹：当前目录压入导航栈，旧圆环收缩淡出，中心圆切换为当前文件夹名称/返回图标，新一圈子项从圆心弹性绽放。
  - 左键点击中心圆：返回上一级（若已在根目录则收起）；右键中心圆或点击画布空白处：直接收起。
  - 支持鼠标滚轮在当前目录多页间丝滑翻页，外围显示极细页码指示点。
  - 支持直接从 Windows 资源管理器拖拽文件夹到悬浮球上，自动加入根目录收藏（监听 Tauri v2 `tauri://drag-drop` 事件）。
- **图标系统**：先实现一套精致统一的 iOS 风格内联 SVG 分类图标（文件夹、代码、PDF、Word/Excel/PPT、图片、视频、音频、压缩包、通用文件），保证视觉极度简洁美观。
- **右键微菜单**：右键任意目录或文件节点弹出紧凑胶囊条：根目录项支持「打开文件夹 / 移出收藏」；子级文件支持「打开 / 在资源管理器中定位 / 复制路径」。
- **系统托盘**：支持「添加收藏文件夹」「重置悬浮球到屏幕右侧居中」「退出」。

## 五、分步执行与自检要求
请按以下顺序逐步推进，每步完成后执行静态检查或编译验证，修复所有报错后再进入下一步：
1. **初始化工程与配置**：创建 Tauri v2 + Vue 3 + TS 项目，配置 `Cargo.toml`、`package.json`、`tauri.conf.json`、`capabilities/default.json`。
2. **实现 Rust 后端**：完成 `config.rs`、`fs_engine.rs`、`window_ctrl.rs`、`lib.rs`，运行 `cargo check` 确保零错误。
3. **实现前端交互与视觉**：完成 `ios-tokens.css`、极坐标与导航 composables 及全部 Vue 组件，运行 `npm run build` 确保 TypeScript 与 Vite 零报错。
4. **集成自检清单**：
   - 核对前后端所有 `invoke` 命令名和参数字段名是否完全一致（注意 Rust snake_case 与前端传参映射）。
   - 核对 `html, body, #app` 背景为完全透明且无滚动条（`overflow: hidden; background: transparent;`）。
   - 核对根目录为空时有清晰引导（自带「+」按钮可点击弹出系统目录选择框）。
   - 输出简洁的本地启动命令（`npm run tauri dev`）与功能测试清单。