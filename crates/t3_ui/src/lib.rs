//! aa-t3code Rune GUI 客户端共享层：状态、视图与可复用 UI 组件。
//!
//! 分层约定：
//! - 跨客户端纯逻辑/数据模型（UiPrefs、主题色板、侧边栏宽度、项目算法）→ `t3_shared`（不依赖 Rune）
//! - 跨项目通用 Rune 原语（图标按钮、窗口按钮、通用图标）→ `aa_ui_rune`
//! - t3code Rune GUI 共享的状态/视图/组件（主题渲染、Settings、侧边栏、会话）→ `t3_ui`
//! - 平台入口与存储适配（状态路径、文件原子读写、打包）→ 各端薄 app 包（`apps/*`）

#![forbid(unsafe_code)]

pub mod app;
pub mod chat;
pub mod chrome;
pub use t3_shared::prefs;
pub mod project_tile;
pub(crate) mod provider_icon;
pub mod settings;
pub mod shared;
pub mod sidebar;
pub mod surface_grain;
pub mod terminal;
pub mod theme;
