# 架构说明

Cloud Pxl（云顶像素）是一个 Windows 桌面像素编辑器：Rust 内核负责像素、合成、撤销与文件格式，Tauri 2 提供桌面壳与 IPC，React + TypeScript + Zustand 实现界面与交互。

本文只描述稳定的结构边界与数据所有权；具体实现以源码和测试为准。

## 目录结构

```text
cloud-pxl/
├─ src/                      # React 前端（@ 别名指向 src/）
│  ├─ main.tsx               # 入口
│  ├─ app/                   # App、ModalLayer、全局样式
│  ├─ pages/                 # 页面级组件（Home）
│  ├─ components/
│  │  ├─ canvas/             # CanvasArea
│  │  ├─ layout/             # MenuBar、Toolbar
│  │  ├─ panels/             # LayersPanel、PalettePanel
│  │  └─ dialogs/            # SettingsDialog、NewCanvasDialog、CanvasTransformDialog
│  ├─ hooks/                 # useCanvasInteractions
│  ├─ lib/                   # api、persist、i18n、types
│  └─ store/                 # useAppStore（Zustand）
├─ src-tauri/                # Tauri 2 桌面壳（二进制 + 命令注册）
│  ├─ src/main.rs
│  ├─ src/lib.rs
│  ├─ tauri.conf.json
│  └─ capabilities/ icons/
├─ crates/
│  ├─ core/                  # 颜色、图像、PNG 编解码、原子写
│  ├─ doc/                   # Document / Layer / Tool 模型
│  ├─ edit/                  # 画笔、填充、图形、选区、撤销栈
│  ├─ compose/               # 显示与导出共用的合成
│  └─ app/                   # 应用状态、命令实现、文档操作层
├─ Cargo.toml                # Rust workspace（crates/* + src-tauri）
├─ package.json
├─ tsconfig.json
└─ vite.config.ts
```

## 分层与依赖方向

```text
src/（React + Zustand）
  │  通过 lib/api.ts 的 invoke 调用
  ▼
src-tauri/（Tauri 窗口、WebView2 配置、命令注册）
  ▼
crates/app（EditorApp、命令实现、DocumentCore）
  ├─► crates/compose ──► crates/core、crates/doc
  ├─► crates/edit    ──► crates/doc
  ├─► crates/doc
  └─► crates/core
```

- `crates/core`、`doc`、`edit`、`compose`、`app` 都不依赖 Tauri，可脱离桌面环境运行 `cargo test`。
- `src-tauri` 只做 IPC 参数转发、显示用编码、宿主/系统薄操作与初始化，不承载文档与编辑状态逻辑；其 `src/lib.rs` 是全部 Tauri 命令的注册入口。
- 前端只通过 `src/lib/api.ts` 与后端通信，不直接拼接底层像素调用。

## 状态与数据所有权

| 数据 | 所有者 | 说明 |
|---|---|---|
| 图层像素、画布尺寸、选区、剪贴板、浮动选区、重着色快照、撤销/重做历史 | Rust（`EditorApp` / `UndoStack`） | 逐像素操作在 Rust 内完成，不跨 IPC 搬运整块像素用于编辑 |
| 图层元数据与顺序（名称、不透明度、可见性、混合模式、顺序、当前激活图层） | 前端（Zustand `useAppStore`） | 普通元数据编辑由前端乐观更新后经 `sync_layer_view` 推给内核；结构性增删（新建/复制/删除/合并/清空）由 Rust 命令执行并返回新状态；`layerOrder` 影子数组维护前端顺序到内核索引的映射 |
| settings、调色板色块、最近打开列表 | 前端 `src/lib/persist.ts`（localStorage） | 设置项受 `SETTING_KEYS` 白名单约束；键为 `cloud-pxl.settings`、`cloud-pxl.palette`、`cloud-pxl.recent` |
| 当前文件路径、视图状态、模态框与提示 | 前端（`useAppStore`） | 不持久化的界面状态只在本次会话有效 |

Rust 侧 `DocumentCore` 负责新建、关闭、加载、保存文档；`EditorApp` 持有 `core` 以及撤销栈、进行中的笔画状态、选区、浮动选区、剪贴板、保存基线快照、重着色状态与图层元数据检查点。

图层结构操作（新建、复制、删除、清空、向下合并）由专门的 Rust 命令完成并接入撤销历史（清空原本为空的图层不产生记录）；图层重命名、显隐、不透明度、混合模式、顺序与激活变化经 `sync_layer_view` 同步，相关命令负责重映射撤销历史与重着色快照中的图层索引。

## 关键机制

### 渲染与合成

- `crates/compose` 是显示与导出共用的唯一合成实现：支持 6 种混合模式（正常、正片叠底、滤色、线性减淡/添加、变暗、变亮）与图层不透明度。
- `render_composite` 返回二进制帧（小端 u32 宽、高，后接 RGBA 字节），前端直接写入画布；`render_layer_thumbnail` 返回单个图层当前有效像素（包含尚未提交的浮动选区叠加）的 base64 PNG。
- 取色（`pick_color`）使用逐像素合成，结果与整帧合成一致；PNG 导出与工程保存由 `DocumentCore` 完成。
- 不透明度缩放与低 alpha 门控规则集中在 `crates/compose/src/composite.rs`，修改时需同步保持显示与导出结果一致。

### 撤销 / 重做

- 画笔、填充、图形、清空、选区像素操作、重着色、画布变换与图层结构/元数据变化都进入 `UndoStack`（上限 128 步）。
- 像素改动通常以矩形差分记录；图层结构、合并、画布尺寸变化等使用文档快照记录。
- 图层顺序变化时通过索引重映射让历史记录继续作用于原图层；图层元数据检查点（滑块拖动、拖拽排序）在操作结束时合并为一步。
- 切换当前激活图层不产生撤销步骤；新建/打开文档会清空历史。

### 保存与加载

- `DocumentCore::load` 按内容识别文件：PNG 魔数交给 PNG 解码；首个非空白字符为 `{` 时按 `.cpxl` 工程 JSON 解析。
- `DocumentCore::save_result` 按扩展名决定格式：`.cpxl`（大小写不敏感）写工程，否则写 PNG 合成图；写入均经 `atomic_write` 原子替换。
- 前端 `saveDocSmart` 负责交互层策略：无路径弹出另存对话框；已有 `.cpxl` 或单层无特殊属性 `.png` 直接覆盖；已有 `.png` 路径且作品含多图层或特殊属性时提示另存为 `.cpxl` 或合并覆盖；独立的“导出 PNG”只导出合成图，不修改当前文件路径。
- 保存是显式提交点：写入前会先落位浮动选区并提交重着色预览。

### 数据目录与 WebView2

- `crates/app/src/persist.rs::appdata_dir` 优先使用 exe 所在目录（以临时文件探测可写性），不可写时回退 `%APPDATA%\Cloud Pxl`。
- `src-tauri/src/lib.rs::run` 在启动前把 `WEBVIEW2_USER_DATA_FOLDER` 设为数据目录下的 `.webview2`，使 localStorage 与浏览器数据按 exe 位置隔离。
- 运行状态（localStorage）只存在于本机 `.webview2` 中；调色板导出文件的位置与文件名由用户保存对话框决定，`palette.txt` 只是默认建议名。

### 安全约束

- CSP 在 `src-tauri/tauri.conf.json` 中限制资源加载来源。
- 图片读取（`read_file_base64`，用于工作区壁纸）只接受常见图片扩展名、常规文件、大小上限 32MB，并按文件头魔数嗅探 MIME。
- 调色板路径读取限制为常规文件且不超过 1MB；文档加载限制文件不超过 256MB、画布边长不超过 4096。
- PNG 解码在 `crates/core` 中校验 IHDR 尺寸并做有界解压，错误数据返回错误而不影响当前文档。

## 代码放置规则

| 需求类型 | 放置位置 |
|---|---|
| 像素缓冲区操作、PNG/工程文件格式、撤销历史、逐帧热路径 | Rust `crates/edit` 或 `crates/app` |
| 应用状态、命令实现、文档读写 | `crates/app` |
| 桌面壳、窗口与权限配置 | `src-tauri`（保持薄转发，不写业务状态） |
| 界面、交互、视图状态、快捷键、i18n 文案 | `src/`；共享逻辑放 `src/lib/`，状态放 `src/store/` |
| 设置、调色板、最近打开 | 前端 `src/lib/persist.ts`，不新增 Rust 持久化命令 |
| 新 Tauri 命令 | 先判断是否只是前端状态；确需逐像素操作时在 `crates/app` 实现并由 `src-tauri` 注册 |

约定：

- 前端内部模块使用 `@/` 别名；测试与被测模块放在同一目录（`*.test.ts`）。
- Rust 集成测试放在各 crate 的 `tests/` 目录；仅依赖 Rust 的改动优先用 `cargo test -p <crate>` 迭代。
- 工程与文件格式的字段约定见 `docs/file-formats.md`，开发命令见 `docs/development.md`。
