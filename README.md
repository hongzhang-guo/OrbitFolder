# OrbitFolder

![license](https://img.shields.io/badge/license-MIT-blue)
![release](https://img.shields.io/github/v/release/hongzhang-guo/OrbitFolder)
![platform](https://img.shields.io/badge/platform-Windows%2010%20%7C%2011-lightgrey)
![tauri](https://img.shields.io/badge/Tauri-v2-24C8DB)
![vue](https://img.shields.io/badge/Vue-3-42b883)

面向 Windows 的 iOS 风格圆形悬浮目录启动器。以一个常驻屏幕边缘的极简悬浮球为入口，点击后围绕球心弹性展开收藏的常用目录，点文件夹继续下钻、点文件直接打开，把「打开某个常用目录」压缩成一次点击加一次位移。

## 下载安装

不想编译的话，直接到 [Releases](https://github.com/hongzhang-guo/OrbitFolder/releases/latest) 下载安装包：

- `OrbitFolder_x.y.z_x64-setup.exe`：**推荐**，双击安装，自动创建开始菜单项与卸载入口
- `OrbitFolder_x.y.z_x64_en-US.msi`：需要通过组策略或系统管理工具批量部署时使用

当前版本未做代码签名，首次运行若出现「Windows 已保护你的电脑」，点 **更多信息 → 仍要运行** 即可。想从源码构建，见下方 [开发环境](#开发环境)。

## 演示

<!-- 录制完成后把 GIF 放到 docs/assets/demo.gif，并取消下面一行的注释 -->
<!-- ![OrbitFolder 演示](docs/assets/demo.gif) -->

> 演示资源待补充：`docs/assets/demo.gif`（悬浮球展开、多级下钻、滚轮翻页、拖入收藏）。

## 核心特性

- **iOS 质感悬浮球**：48px 玻璃圆球，常驻置顶、不入任务栏、无窗口边框；无操作 3 秒自动降低透明度，指针移入即回弹。
- **多级圆形展开**：以球心为锚点圆周排布节点，进入子目录后新一圈节点从圆心向外阶梯绽放，中心圆承担返回语义。
- **边缘自适应扇区**：依据球体位置自动切换全圆、180° 半圆或 110° 扇形，展开内容始终落在一个显示器工作区内，切换过程球心零跳变。
- **滚轮翻页**：目录条目超过单页上限时按页切分，滚轮循环切换，外围弧形指示点标记当前页。
- **拖入即收藏**：从资源管理器把文件夹拖到球上，自动加入根环并落盘。
- **拖出即复制**：把节点文件拖到资源管理器、聊天窗口等任意拖放目标，走系统原生 OLE 拖放。
- **系统原生图标**：通过自定义协议提取 Windows 关联图标，取不到时平滑回退内置 SVG 分类图标。
- **全局快捷键**：`Ctrl + Alt + O` 在任意界面呼出或收起。
- **亮暗色自适应**：跟随系统 `prefers-color-scheme` 切换玻璃材质与文字色。

## 技术栈

| 层 | 选型 |
| :--- | :--- |
| 桌面容器 | Tauri v2 |
| 后端 | Rust（窗口几何、文件系统、Win32 图标与 OLE 拖放） |
| 前端 | Vue 3 + TypeScript + Vite |
| 样式 | 纯 CSS 自定义属性，无 UI 组件库 |
| 持久化 | tauri-plugin-store（本地 JSON） |

## 开发环境

| 依赖 | 版本要求 |
| :--- | :--- |
| Windows | 10 / 11 |
| Node.js | 18 及以上 |
| Rust | 1.77 及以上（MSVC 工具链） |
| Visual Studio Build Tools | 含「使用 C++ 的桌面开发」工作负载 |
| WebView2 | Windows 11 自带，Windows 10 需单独安装 |

### 本地开发

```bash
npm install
npm run tauri dev
```

首次运行会编译全部 Rust 依赖，需要数分钟；之后为增量编译。若终端提示找不到 `cargo`，把 Cargo 的 bin 目录加入当前会话的 PATH 即可。

### 打包发布

```bash
# 只产出可执行文件，不打安装包
npm run tauri build -- --no-bundle

# 产出 exe 与安装程序（NSIS / MSI）
npm run tauri build
```

构建产物位于 `src-tauri/target/release/`。安装包生成需要联网下载打包器，离线环境可只用第一条命令。

## 使用说明

| 操作 | 效果 |
| :--- | :--- |
| 单击悬浮球 | 展开根环 |
| 按住并拖动 | 移动球体，松手后自动吸附最近的屏幕边缘并记忆位置 |
| 单击文件夹节点 | 进入下一级 |
| 单击文件节点 | 用系统默认程序打开 |
| 左键单击中心圆 | 返回上一级，已在根环时收起 |
| 右键中心圆 / 点击空白处 | 收起 |
| 鼠标滚轮 | 当前层级翻页 |
| 悬停节点 | 显示完整文件名胶囊 |
| 右键节点 | 打开 / 在资源管理器中定位 / 复制路径 / 移出收藏 |
| `Ctrl + Alt + O` | 全局呼出或收起 |
| 从资源管理器拖文件夹到球上 | 加入收藏 |

收藏与位置配置保存在 `%APPDATA%\com.orbitfolder.desktop\orbit-folder.json`，删除该文件即可恢复初始状态。托盘菜单提供「添加收藏目录」「重置悬浮球到屏幕右侧居中」「退出」。

## 项目结构

```text
src/                 前端：组件、composables、样式令牌
src-tauri/src/       Rust：窗口控制、目录引擎、系统图标、拖出
docs/DESIGN.md       架构设计与关键算法说明
```

更多实现细节与工程约束见 [docs/DESIGN.md](docs/DESIGN.md)。

## 已知限制

- 仅支持 Windows；macOS 与 Linux 未做适配（透明窗口、Win32 图标与 OLE 拖放均为平台相关实现）。
- 拖出文件时使用系统默认拖拽光标，未提供自定义缩略图预览。
- 未做代码签名，首次运行可能出现 SmartScreen 提示。

## 开源协议

本项目基于 [MIT License](LICENSE) 开源。
