# 开发指南

## 环境要求

- Windows 10/11 x64（Rust target 为 `x86_64-pc-windows-msvc`）
- Node.js 20.19+（或 22+）与 npm
- Rust stable（MSVC 工具链）
- WebView2 Runtime（Windows 11 自带，Windows 10 通常随 Edge 安装）
- 可选：`sccache`（安装后可自行设置环境变量 `RUSTC_WRAPPER=sccache` 启用）

## 首次准备

仓库不包含 `node_modules/`、`target/`、`dist/` 与生成文件，克隆后先安装前端依赖：

```bash
cd cloud-pxl
npm ci
```

## 常用命令

| 目的 | 命令 |
|---|---|
| 桌面应用开发模式（Vite 热更新 + Rust 增量编译） | `npm run app:dev`（等价 `npx tauri dev`） |
| TypeScript 类型检查 | `npm run typecheck` |
| 前端单元测试 | `npm run test` |
| 前端检查（类型检查 + 前端测试） | `npm run verify` |
| 前端生产构建 | `npm run build` |
| Rust 全部测试 | `cargo test --workspace` |
| 仅测某个 Rust crate | `cargo test -p cloud-pxl-app`（可替换为 `core` / `doc` / `edit` / `compose`） |
| 仅编译检查 Rust workspace | `cargo check --workspace` |
| 构建单文件桌面程序 | `npm run app:build`（等价 `npx tauri build --no-bundle`） |

测试位置：前端测试为 `src/` 下的 `*.test.ts`（与被测模块同目录）；Rust 集成测试为 `crates/*/tests/*.rs`。

## Windows 便捷脚本

`scripts/` 提供三个 PowerShell 封装（均会自动切换到仓库根目录；`node_modules` 缺失时提示先执行 `npm ci` 并以非零状态退出）：

| 脚本 | 作用 |
|---|---|
| `scripts/dev.ps1` | 检测 sccache（可选）后执行 `npm run app:dev` |
| `scripts/verify.ps1` | 执行 `npm run verify` 与 `cargo test --workspace` |
| `scripts/build.ps1` | 执行 `npm run app:build` 并报告生成的 exe 路径 |

运行示例：

```powershell
powershell -ExecutionPolicy Bypass -File scripts\dev.ps1
powershell -ExecutionPolicy Bypass -File scripts\verify.ps1
powershell -ExecutionPolicy Bypass -File scripts\build.ps1
```

## 构建产物与版本控制

- 单文件可执行程序输出到 `target/release/cloud-pxl.exe`。
- 以下内容由 `.gitignore` / `src-tauri/.gitignore` 忽略，不提交：
  - `target/`、`dist/`、`node_modules/`
  - `src-tauri/gen/schemas/`（Tauri 构建时自动生成）
  - 运行期生成的 `.webview2/`、日志（`*.log`）与 `.env*`
- 分发时只拷贝 `cloud-pxl.exe`，不要附带 `cloud_pxl.pdb`（调试符号，可能包含本机路径）或 `.webview2/`（本机浏览器数据与设置为按机器生成）。
- `.cargo/config.toml` 将 Windows MSVC 链接器指向工具链自带的 `rust-lld.exe`；`Cargo.toml` 中的 `[profile.dev]` / `[profile.release]` 控制体积与链接优化，一般无需修改。

## 数据目录

运行期数据目录优先为 exe 所在目录，不可写时回退 `%APPDATA%\Cloud Pxl`；WebView2 用户数据位于该目录下的 `.webview2/`。删除 `.webview2/` 可把本机设置、调色板和最近打开记录重置为初始状态。
