# Cloud Pxl · 云顶像素

<p align="center">
  <img src="src-tauri/icons/app-icon.png" width="112" alt="Cloud Pxl icon" />
</p>

<p align="center">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-blue.svg" alt="License: MIT" /></a>
  <img src="https://img.shields.io/badge/Tauri-2-24C8DB?logo=tauri&logoColor=white" alt="Tauri 2" />
  <img src="https://img.shields.io/badge/React-19-61DAFB?logo=react&logoColor=black" alt="React 19" />
  <img src="https://img.shields.io/badge/TypeScript-5-3178C6?logo=typescript&logoColor=white" alt="TypeScript 5" />
  <img src="https://img.shields.io/badge/Rust-stable-orange?logo=rust&logoColor=white" alt="Rust" />
  <img src="https://img.shields.io/badge/Platform-Windows%2010%2F11-0078D4?logo=windows&logoColor=white" alt="Windows 10/11" />
</p>

Cloud Pxl（云顶像素）是一款面向 Windows 的轻量桌面像素画编辑器：Rust 内核负责像素、合成、撤销与文件格式，Tauri 2 提供桌面壳与 IPC，React + TypeScript + Zustand 实现界面与交互。全部处理都在本地完成，无账号、无遥测。

## 功能特性

- **绘制工具**：画笔、橡皮、填充、取色器、直线、矩形、椭圆、矩形选区、魔棒、套索；矩形/椭圆支持空心描边与填充切换；支持水平/垂直镜像与前背景色互换。
- **多图层**：新建、复制、删除、向下合并、清空、重命名、显隐、不透明度、6 种混合模式（正常、正片叠底、滤色、线性减淡/添加、变暗、变亮）、拖拽排序与缩略图。
- **选区操作**：矩形、魔棒容差选区、多边形套索；支持复制、剪切、粘贴、移动、清空与方向键微调。
- **画布与视图**：缩放（12.5%–64×）、平移、像素网格、棋盘格、画布边框、工作区壁纸、全屏；支持调整画布尺寸（九宫格锚点）、按选区裁剪、翻转与旋转。
- **颜色与调色板**：HSV 取色区 + 色相条 + Alpha 滑条；色块添加、从画布提色、导入/导出、排序、重置，以及一键重着色匹配像素。
- **文件格式**：`.cpxl` 多图层工程与 PNG 图片；智能保存（已有路径直接覆写、多图层 `png` 提示另存工程或合并覆盖）、原子写与 PNG 合成导出。
- **体验细节**：撤销/重做、中英文界面、完整快捷键、可拖动分栏布局与面板锁定、便携式数据目录、可自定义工作区壁纸。

## 技术栈与架构

| 层 | 技术 | 职责 |
|---|---|---|
| 前端 | React 19、TypeScript、Zustand、Vite | 界面、交互、视图状态、i18n、设置/调色板持久化 |
| 桌面壳 | Tauri 2 | 窗口、IPC 命令注册、权限与 CSP、WebView2 数据目录隔离 |
| 应用层 | `cloud-pxl-app` | `EditorApp`、命令实现、`DocumentCore`、`.cpxl` 读写 |
| 编辑内核 | `cloud-pxl-edit`、`cloud-pxl-compose` | 画笔/填充/图形/选区/撤销、混合模式合成 |
| 基础层 | `cloud-pxl-core`、`cloud-pxl-doc` | 颜色/图像/PNG 编解码/原子写、文档与图层模型 |

显示与导出共用同一套合成实现；像素、撤销和文件格式逻辑全部位于不依赖 Tauri 的 Rust crates 中，可独立测试。

## 快速开始

### 运行预构建版本

在 GitHub Releases 下载最新的 `cloud-pxl.exe`，放到任意可写目录即可运行。系统要求 Windows 10/11 x64，以及 WebView2 Runtime（Windows 11 自带，Windows 10 通常随 Edge 已安装）。

运行数据（设置、调色板、最近打开）保存在 exe 同目录的 `.webview2/` 中；若 exe 所在目录不可写则回退到 `%APPDATA%\Cloud Pxl`。分发时只需拷贝 `cloud-pxl.exe`，不需要附带 `.webview2/` 或 `cloud_pxl.pdb`。

### 从源码运行与构建

环境要求：Node.js 20.19+（或 22+）、Rust stable（MSVC 工具链 `x86_64-pc-windows-msvc`）、WebView2 Runtime。

```bash
npm ci
npm run app:dev               # 开发模式（Vite 热更新）
npm run app:build             # 构建单文件 EXE -> target/release/cloud-pxl.exe
```

### 测试与检查

```bash
npm run verify                # TypeScript 类型检查 + 前端单元测试
cargo test --workspace        # Rust 工作区测试
npm run build                 # 前端生产构建
```

Windows 下也可直接运行 `scripts/dev.ps1`、`scripts/verify.ps1`、`scripts/build.ps1` 便捷脚本（详见[开发指南](docs/development.md)）。

## 文档

- [架构说明](docs/architecture.md) —— 目录结构、分层边界、状态所有权与关键机制
- [开发指南](docs/development.md) —— 环境要求、常用命令、构建产物与版本控制约定
- [文件格式](docs/file-formats.md) —— `.cpxl` 工程、PNG 与调色板文本格式约定

## 目录结构

```text
cloud-pxl/
├─ src/                # React 前端（入口、页面、组件、Hooks、lib、store）
├─ src-tauri/          # Tauri 2 桌面壳与命令注册
├─ crates/             # Rust 内核（core / doc / edit / compose / app）
├─ docs/               # 项目文档
├─ scripts/            # Windows 便捷脚本（dev / verify / build）
├─ Cargo.toml          # Rust workspace
├─ package.json        # 前端依赖与脚本
├─ tsconfig.json
└─ vite.config.ts
```

## 许可证

本项目基于 [MIT License](LICENSE) 开源。
