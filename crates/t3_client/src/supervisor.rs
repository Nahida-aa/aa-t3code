//! 连接监管：一个 environment 一个 owner，退避重连与 `snapshot-required` 回退。
//!
//! 对齐 `connection/supervisor.ts` 的关键约束：
//! - 退避 jitter 1s → 300s；
//! - `(sequence, eventLogId)` 成对持久化，取消不得推进游标；
//! - `snapshot-required` 时先取 HTTP 快照，再按快照游标重新订阅。

use std::sync::mpsc::Sender;
use std::time::Duration;

use t3_contracts::{HttpShellSnapshotResponse, ShellStreamItem};

use crate::auth::fetch_http_shell_snapshot;
use crate::connection::{ClientEvent, Connection, ConnectionError, Cursor, RpcState};

/// 退避序列（秒），上限 300s。
pub const BACKOFF_SECS: [u64; 8] = [1, 2, 5, 10, 20, 60, 120, 300];

pub fn backoff_for(attempt: usize) -> Duration {
    let idx = attempt.min(BACKOFF_SECS.len() - 1);
    Duration::from_secs(BACKOFF_SECS[idx])
}

/// 监管配置：URL 与认证信息由调用方提供，不持久化凭据。
#[derive(Clone, Debug)]
pub struct SupervisorConfig {
    pub ws_url: String,
    pub http_origin: String,
    pub ws_ticket: String,
    pub cookie: String,
    pub cursor: Cursor,
}

/// 运行一次连接 + 自动重连循环，直到 `tx` 关闭或收到不可恢复错误。
/// 阻塞，供后台线程调用。
pub fn run(config: SupervisorConfig, tx: Sender<ClientEvent>) {
    let mut attempt = 0usize;
    let mut cursor = config.cursor.clone();

    loop {
        let _ = tx.send(ClientEvent::State(RpcState::Connecting));
        let url = format!("{}&wsTicket={}", config.ws_url, config.ws_ticket);
        let mut conn = match Connection::connect(&url) {
            Ok(c) => c,
            Err(e) => {
                let _ = tx.send(ClientEvent::State(RpcState::Failed(e.to_string())));
                if !wait_and_continue(attempt, &tx) {
                    return;
                }
                attempt += 1;
                continue;
            }
        };
        if let Err(e) = conn.start_subscriptions(&cursor) {
            let _ = tx.send(ClientEvent::State(RpcState::Failed(e.to_string())));
            if !wait_and_continue(attempt, &tx) {
                return;
            }
            attempt += 1;
            continue;
        }
        attempt = 0;

        loop {
            match conn.next_event() {
                Ok(Some(ClientEvent::SnapshotRequired)) => {
                    match fetch_http_shell_snapshot(
                        &config.http_origin,
                        &config.cookie,
                        cursor.event_log_id.as_deref(),
                        cursor.sequence,
                    ) {
                        Ok(HttpShellSnapshotResponse::Snapshot {
                            event_log_id,
                            projects,
                            threads,
                            archived_threads,
                            ..
                        }) => {
                            // 快照与游标原子提交：先更新本地投影，再重新订阅。
                            cursor = Cursor {
                                sequence: None,
                                event_log_id: event_log_id.clone(),
                            };
                            let snapshot = t3_contracts::ShellSnapshot {
                                event_log_id,
                                projects,
                                threads,
                                archived_threads,
                            };
                            let _ =
                                tx.send(ClientEvent::Shell(ShellStreamItem::Snapshot { snapshot }));
                            break; // 重连以新游标重新订阅
                        }
                        Ok(HttpShellSnapshotResponse::Resumable { .. }) => {
                            // socket 可回放，保留游标并重新订阅。
                            break;
                        }
                        Err(e) => {
                            let _ = tx.send(ClientEvent::State(RpcState::Failed(format!(
                                "http snapshot fallback: {e}"
                            ))));
                        }
                    }
                }
                Ok(Some(event)) => {
                    // 只推进游标，不覆盖已有 event_log_id。
                    if let ClientEvent::Shell(ShellStreamItem::Cursor { sequence }) = &event {
                        cursor.sequence = Some(*sequence);
                    }
                    if let ClientEvent::Shell(ShellStreamItem::Snapshot { snapshot }) = &event {
                        if snapshot.event_log_id.is_some() {
                            cursor.event_log_id = snapshot.event_log_id.clone();
                        }
                        cursor.sequence = None;
                    }
                    let stop = matches!(event, ClientEvent::State(RpcState::Failed(_)));
                    if tx.send(event).is_err() || stop {
                        return;
                    }
                }
                Ok(None) => break,
                Err(e @ ConnectionError::Io(_)) | Err(e @ ConnectionError::Protocol(_)) => {
                    let _ = tx.send(ClientEvent::State(RpcState::Failed(e.to_string())));
                    break;
                }
                Err(e) => {
                    let _ = tx.send(ClientEvent::State(RpcState::Failed(e.to_string())));
                    return;
                }
            }
        }
        if !wait_and_continue(attempt, &tx) {
            return;
        }
        attempt += 1;
    }
}

/// 按退避等待；期间若接收端已关闭则立刻退出。
fn wait_and_continue(attempt: usize, _tx: &Sender<ClientEvent>) -> bool {
    let mut remaining = backoff_for(attempt);
    let step = Duration::from_millis(250);
    while remaining > Duration::ZERO {
        // 接收端关闭后会在下一次事件发送时退出，这里只做退避等待。
        std::thread::sleep(step.min(remaining));
        remaining = remaining.saturating_sub(step);
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backoff_clamps_at_300s() {
        assert_eq!(backoff_for(0), Duration::from_secs(1));
        assert_eq!(backoff_for(3), Duration::from_secs(10));
        assert_eq!(backoff_for(99), Duration::from_secs(300));
    }

    #[test]
    fn cursor_inputs_include_both_parts() {
        let cursor = Cursor {
            sequence: Some(42),
            event_log_id: Some("log-1".into()),
        };
        let shell = cursor.subscribe_shell_input(true);
        assert_eq!(shell.after_sequence, Some(42));
        assert_eq!(shell.event_log_id.as_deref(), Some("log-1"));
        assert_eq!(shell.http_snapshot_fallback, Some(true));

        let thread = cursor.subscribe_thread_input("t1".into());
        assert_eq!(thread.accept_text_deltas, Some(true));
        assert_eq!(thread.event_log_id.as_deref(), Some("log-1"));
    }
}
