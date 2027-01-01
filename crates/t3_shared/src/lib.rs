//! 所有客户端（桌面/web/CLI/移动端）共享的非 GUI 核心：纯逻辑与数据模型。
//!
//! 本 crate 不依赖 Rune、网络或文件系统；Rune GUI 共享状态/视图在 `t3_ui`，
//! 协议与运行时分别在 `t3_protocol` / `t3_contracts` / `t3_client`。
//!
//! 对齐上游 `packages/shared/src/atomicWrite.ts` 的宿主文件持久化
//! （`atomic_write`：原子写 + JSON 读写）位于可选 `fs` feature 之后，仅桌面/CLI 等
//! 有文件系统的 app 显式开启（`t3_shared = { ..., features = ["fs"] }`）；web/WASM
//! 保持默认（不编译 `std::fs` / `serde_json`）。

#![forbid(unsafe_code)]

#[cfg(all(feature = "fs", target_family = "wasm"))]
compile_error!("t3_shared `fs` feature is not supported on wasm targets");

#[cfg(feature = "fs")]
pub mod atomic_write;
pub mod background_activity;
pub mod chat_settings;
pub mod custom_model_editor;
pub mod prefs;
pub mod project;
pub mod project_settings;
pub mod provider;
pub mod provider_clients;
pub mod provider_environment;
pub mod provider_models;
pub mod sidebar_width;
pub mod theme;
pub mod thread_details;
pub mod thread_status;
pub mod thread_visibility;
pub mod timeline;
pub mod timestamp;
