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
