//! t3code server 客户端：发现、换票、WebSocket `effect/rpc` 会话与最小订阅状态机。
//!
//! 纯客户端代码，不依赖 Rune；Rune GUI 只消费 [`Connection`] 暴露出的连接状态与事件。

#![forbid(unsafe_code)]

pub mod auth;
pub mod commands;
pub mod connection;
pub mod shell;
pub mod state;
pub mod supervisor;
pub mod timeline;

pub use auth::{
    AuthError, SessionCredentials, discover_origin, fetch_http_shell_snapshot, mint_ws_ticket,
};
pub use connection::{ClientEvent, Connection, ConnectionError, Cursor, RpcState};
pub use shell::{ShellApply, ShellState};
pub use state::{Action, SupervisorState};
pub use supervisor::{
    Control, SupervisorConfig, SupervisorHandle, backoff_for, run as run_supervisor,
    spawn as spawn_supervisor,
};
pub use timeline::TimelineState;
