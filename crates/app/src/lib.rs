//! 应用级业务状态与命令实现（不依赖任何 UI 宿主框架）。
//! 由 Tauri 薄壳复用；可单独 `cargo test -p cloud-pxl-app` 快速迭代。
//!
//! `document_core` 是 GUI 文档操作层（`EditorApp.core`）——新建/打开/保存文档内核。

pub mod document_core;
pub mod edit;
pub mod layers;
pub mod persist;
pub mod selection;
pub mod state;

pub use document_core::DocumentCore;
