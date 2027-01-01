//! server 发现与 HTTP 换票（见 `docs/06-auth-and-discovery.md`）。

use std::path::PathBuf;

use serde::Deserialize;
use t3_contracts::{HttpShellSnapshotResponse, ThreadHistoryPage};

/// 换票结果：短时 `wsTicket` 与浏览器会话 cookie（供 HTTP 快照回退复用）。
#[derive(Clone, Debug)]
pub struct SessionCredentials {
    pub ws_ticket: String,
    pub cookie: String,
}

#[derive(Debug)]
pub enum AuthError {
    Http(String),
    Json(String),
    NoOrigin,
}

impl std::fmt::Display for AuthError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Http(m) => write!(f, "HTTP error: {m}"),
            Self::Json(m) => write!(f, "JSON error: {m}"),
            Self::NoOrigin => write!(f, "no server origin found"),
        }
    }
}

impl std::error::Error for AuthError {}

/// 从 `<T3 home>/userdata/server-runtime.json` 读取 `origin`。
/// 本地 desktop 默认 `~/.t3/userdata`；可用 `T3CODE_HOME` 覆盖。
pub fn discover_origin() -> Result<String, AuthError> {
    let home = std::env::var_os("T3CODE_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".t3")))
        .ok_or(AuthError::NoOrigin)?;
    discover_origin_with_home(&home)
}

fn discover_origin_with_home(home: &std::path::Path) -> Result<String, AuthError> {
    let path = home.join("userdata").join("server-runtime.json");
    let text = std::fs::read_to_string(&path).map_err(|e| AuthError::Http(e.to_string()))?;
    #[derive(Deserialize)]
    struct Runtime {
        origin: Option<String>,
    }
    let runtime: Runtime =
        serde_json::from_str(&text).map_err(|e| AuthError::Json(e.to_string()))?;
    runtime.origin.ok_or(AuthError::NoOrigin)
}

#[derive(Deserialize)]
struct WebSocketTicketResult {
    ticket: String,
}

/// 用 bootstrap `credential` 换取短时 `wsTicket`。
///
/// 1. `POST /api/auth/browser-session` `{"credential": ...}`，保留 `Set-Cookie`。
/// 2. `POST /api/auth/websocket-ticket/rpc`（404 时回退无 `/:use` 的旧路径）。
pub fn mint_ws_ticket(origin: &str, credential: &str) -> Result<SessionCredentials, AuthError> {
    let agent = ureq::Agent::config_builder()
        .timeout_global(Some(std::time::Duration::from_secs(10)))
        .build()
        .new_agent();

    let url = format!("{}/api/auth/browser-session", origin.trim_end_matches('/'));
    let body = serde_json::to_vec(&serde_json::json!({ "credential": credential }))
        .map_err(|e| AuthError::Json(e.to_string()))?;
    let resp = agent
        .post(&url)
        .header("content-type", "application/json")
        .send(&body[..])
        .map_err(|e| AuthError::Http(e.to_string()))?;
    let cookie = resp
        .headers()
        .get("set-cookie")
        .and_then(|v| v.to_str().ok())
        .map(|s| s.split(';').next().unwrap_or("").to_owned())
        .unwrap_or_default();

    let mut last_err = None;
    for path in [
        "/api/auth/websocket-ticket/rpc",
        "/api/auth/websocket-ticket",
    ] {
        let url = format!("{}{}", origin.trim_end_matches('/'), path);
        let mut req = agent.post(&url);
        if !cookie.is_empty() {
            req = req.header("cookie", &cookie);
        }
        match req.send_empty() {
            Ok(resp) => {
                let raw = resp
                    .into_body()
                    .read_to_string()
                    .map_err(|e| AuthError::Http(e.to_string()))?;
                let result: WebSocketTicketResult =
                    serde_json::from_str(&raw).map_err(|e| AuthError::Json(e.to_string()))?;
                return Ok(SessionCredentials {
                    ws_ticket: result.ticket,
                    cookie,
                });
            }
            Err(e) => last_err = Some(e.to_string()),
        }
    }
    Err(AuthError::Http(
        last_err.unwrap_or_else(|| "ticket issuance failed".into()),
    ))
}

/// `GET /api/orchestration/shell` 的 HTTP 快照回退。
/// `resumeFrom` 为客户端持有的 `sequence`；若 server 能回放则返回 `Resumable`。
pub fn fetch_http_shell_snapshot(
    origin: &str,
    cookie: &str,
    event_log_id: Option<&str>,
    resume_from: Option<u64>,
) -> Result<HttpShellSnapshotResponse, AuthError> {
    let agent = ureq::Agent::config_builder()
        .timeout_global(Some(std::time::Duration::from_secs(30)))
        .build()
        .new_agent();
    let mut url = format!("{}/api/orchestration/shell", origin.trim_end_matches('/'));
    let mut query = Vec::new();
    if let Some(id) = event_log_id {
        query.push(format!("eventLogId={id}"));
    }
    if let Some(seq) = resume_from {
        query.push(format!("resumeFrom={seq}"));
    }
    if !query.is_empty() {
        url.push('?');
        url.push_str(&query.join("&"));
    }
    let mut req = agent.get(&url).header("x-t3-orchestration-protocol", "2");
    if !cookie.is_empty() {
        req = req.header("cookie", cookie);
    }
    let raw = req
        .call()
        .map_err(|e| AuthError::Http(e.to_string()))?
        .into_body()
        .read_to_string()
        .map_err(|e| AuthError::Http(e.to_string()))?;
    serde_json::from_str(&raw).map_err(|e| AuthError::Json(e.to_string()))
}

/// `GET /api/orchestration/threads/:threadId/bounded` 的有界线程快照（冷打开首屏）。
///
/// 对齐上游 `boundedThreadSnapshotHttp.ts`：请求紧凑/去重/有界/剪枝/延迟工作的全部
/// opt-in 参数，使生产长线程首屏体积与官方客户端一致；解码前先展开紧凑 ID 表，
/// 再按 `boundedSnapshotProjection` 恢复本地可见 turnItems 与去重正文。
pub fn fetch_http_thread_snapshot(
    origin: &str,
    cookie: &str,
    thread_id: &str,
) -> Result<t3_contracts::HttpThreadSnapshot, AuthError> {
    let agent = ureq::Agent::config_builder()
        .timeout_global(Some(std::time::Duration::from_secs(30)))
        .build()
        .new_agent();
    let url = format!(
        "{}/api/orchestration/threads/{}/bounded?compactTurnItems=1&dedupeBodies=1&compactIds=1&compactItemBodies=1&pruneOffWindowMessages=1&deferWork=1&deferTurns=1&historyGap=1",
        origin.trim_end_matches('/'),
        thread_id
    );
    let mut req = agent.get(&url).header("x-t3-orchestration-protocol", "2");
    if !cookie.is_empty() {
        req = req.header("cookie", cookie);
    }
    let raw = req
        .call()
        .map_err(|e| AuthError::Http(e.to_string()))?
        .into_body()
        .read_to_string()
        .map_err(|e| AuthError::Http(e.to_string()))?;
    let mut value: serde_json::Value =
        serde_json::from_str(&raw).map_err(|e| AuthError::Json(e.to_string()))?;
    crate::connection::id_table::expand_record_ids(&mut value);
    crate::connection::bounded_snapshot::restore_bounded_snapshot(&mut value);
    serde_json::from_value(value).map_err(|e| AuthError::Json(e.to_string()))
}

/// `GET /api/orchestration/threads/:threadId/history?cursor=...` 的历史分页
/// （对齐上游 `threadHistoryHttp.ts`）。
pub fn fetch_http_thread_history_page(
    origin: &str,
    cookie: &str,
    thread_id: &str,
    cursor: &str,
) -> Result<ThreadHistoryPage, AuthError> {
    let agent = ureq::Agent::config_builder()
        .timeout_global(Some(std::time::Duration::from_secs(60)))
        .build()
        .new_agent();
    let url = format!(
        "{}/api/orchestration/threads/{}/history?cursor={}&dedupeBodies=1&compactIds=1&compactItemBodies=1&deferWork=1&deferTurns=1",
        origin.trim_end_matches('/'),
        thread_id,
        urlencode(cursor),
    );
    let mut req = agent.get(&url).header("x-t3-orchestration-protocol", "2");
    if !cookie.is_empty() {
        req = req.header("cookie", cookie);
    }
    let raw = req
        .call()
        .map_err(|e| AuthError::Http(e.to_string()))?
        .into_body()
        .read_to_string()
        .map_err(|e| AuthError::Http(e.to_string()))?;
    let mut value: serde_json::Value =
        serde_json::from_str(&raw).map_err(|e| AuthError::Json(e.to_string()))?;
    crate::connection::id_table::expand_record_ids(&mut value);
    crate::connection::bounded_snapshot::restore_history_page_bodies(&mut value);
    serde_json::from_value(value).map_err(|e| AuthError::Json(e.to_string()))
}

fn urlencode(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for byte in value.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char);
            }
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn discover_origin_reads_runtime_file() {
        let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../tmp/t3-client-discover-test");
        std::fs::create_dir_all(dir.join("userdata")).unwrap();
        std::fs::write(
            dir.join("userdata").join("server-runtime.json"),
            r#"{"version":1,"origin":"http://127.0.0.1:3773"}"#,
        )
        .unwrap();
        let origin = discover_origin_with_home(&dir).unwrap();
        assert_eq!(origin, "http://127.0.0.1:3773");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// 端到端验证：先 `just dev-server`，再 `cargo test -p t3_client --offline -- --ignored`。
    #[test]
    #[ignore]
    fn dev_server_mint_ws_ticket() {
        let token = crate::test_support::dev_token();
        let creds = mint_ws_ticket(crate::test_support::DEV_ORIGIN, token.trim()).unwrap();
        assert!(creds.ws_ticket.len() > 40);
        assert!(creds.cookie.contains("t3_dev_session_"));
    }
}
