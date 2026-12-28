//! 所有客户端（桌面/web/CLI/移动端）共享的纯逻辑与数据模型。
//!
//! 本 crate 不依赖 Rune、网络或文件系统；Rune GUI 共享状态/视图在 `t3_ui`，
//! 协议与运行时分别在 `t3_protocol` / `t3_contracts` / `t3_client`。

#![forbid(unsafe_code)]

pub mod atomic_write;
pub mod prefs;
pub mod project;
pub mod sidebar_width;
pub mod theme;
pub mod timestamp;
