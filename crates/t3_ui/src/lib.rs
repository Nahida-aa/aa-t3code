//! aa-t3code 项目专属的可复用 Rune UI 组件。
//!
//! 分层约定：
//! - 跨项目通用原语（图标按钮、窗口按钮、通用图标）→ `aa_ui_rune`
//! - t3code 视觉/语义绑定的复用组件（主题、Settings 原语、项目图标）→ `t3_ui`
//! - 具体页面、`AppState` 交互与业务逻辑 → `apps/desktop`

#![forbid(unsafe_code)]

pub mod project_tile;
pub mod settings;
pub mod theme;
