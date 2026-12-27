//! t3code server 客户端：发现、换票、WebSocket `effect/rpc` 会话与最小订阅状态机。
//!
//! 纯客户端代码，不依赖 Rune；Rune GUI 只消费 [`Connection`] 暴露出的连接状态与事件。

#![forbid(unsafe_code)]

pub mod auth;
pub mod connection;

pub use auth::{AuthError, discover_origin, mint_ws_ticket};
pub use connection::{ClientEvent, Connection, ConnectionError, RpcState};
