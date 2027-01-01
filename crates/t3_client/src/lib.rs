//! t3code server 客户端运行时 —— 对应 t3code `packages/client-runtime` 的 Rust 实现。
//!
//! 与上游 `client-runtime` 一样，这里只放**无 GUI / 无 Rune 依赖**的客户端逻辑：
//! 认证发现与换票（`auth`）、WebSocket `effect/rpc` 连接与后台监管（`connection` /
//! `supervisor`）、订阅状态机与领域投影（`state` / `shell` / `timeline`）、命令构造
//! （`commands`）。Rune GUI 只消费 [`Connection`] 的事件与状态；上游尚未覆盖的
//! `environment` / `relay` / `operations` 等领域按需继续补到这一层。

#![forbid(unsafe_code)]

pub mod auth;
pub mod commands;
pub mod connection;
pub mod onboarding;
pub mod platform;
pub mod scoped_settings;
pub mod shell;
pub mod sidebar;
pub mod state;
pub mod supervisor;
pub mod terminal;
pub mod terminal_coordinator;
pub mod terminal_scheduler;
pub mod timeline;
pub mod voice;

pub use auth::{
    AuthError, SessionCredentials, discover_origin, fetch_http_shell_snapshot, mint_ws_ticket,
};
pub use connection::{ClientEvent, Connection, ConnectionError, Cursor, RpcState};
pub use onboarding::{PairingResult, pair_remote_host};
pub use shell::{ShellApply, ShellState};
pub use state::{Action, SupervisorState};
pub use supervisor::{
    Control, SupervisorConfig, SupervisorHandle, backoff_for, spawn as spawn_supervisor,
};
pub use timeline::TimelineState;

/// 真实 dev server 集成测试（`#[ignore]`）共用的凭据与连接构造。
#[cfg(test)]
mod test_support {
    use std::path::PathBuf;

    use crate::Cursor;
    use crate::connection::Connection;
    use crate::supervisor::SupervisorConfig;

    pub const DEV_ORIGIN: &str = "http://127.0.0.1:13773";

    pub fn dev_token() -> String {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tmp/dev-auth-token");
        std::fs::read_to_string(path)
            .expect("先运行 `just dev-token` 生成 tmp/dev-auth-token")
            .trim()
            .to_owned()
    }

    pub fn dev_supervisor_config() -> SupervisorConfig {
        let creds = crate::mint_ws_ticket(DEV_ORIGIN, &dev_token()).expect("mint ws ticket");
        SupervisorConfig {
            ws_url: t3_protocol::ws_url(DEV_ORIGIN, false, 1),
            http_origin: DEV_ORIGIN.into(),
            ws_ticket: creds.ws_ticket,
            cookie: creds.cookie,
            cursor: Cursor::default(),
        }
    }

    pub fn dev_connection() -> Connection {
        let creds = crate::mint_ws_ticket(DEV_ORIGIN, &dev_token()).expect("mint ws ticket");
        let url = format!(
            "{}&wsTicket={}",
            t3_protocol::ws_url(DEV_ORIGIN, false, 1),
            creds.ws_ticket
        );
        Connection::connect(&url).expect("connect dev server")
    }
}
