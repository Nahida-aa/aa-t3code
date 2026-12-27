//! 连接监管：一个 environment 一个 owner，退避重连与 `snapshot-required` 回退。
//!
//! 对齐 `connection/supervisor.ts` 的关键约束：
//! - 退避 jitter 1s → 300s；
//! - `(sequence, eventLogId)` 成对持久化，取消不得推进游标；
//! - `snapshot-required` 时先取 HTTP 快照，再按快照游标重新订阅；
//! - **只有当前选中的线程持有 live stream**：server 把每个 subscriber 计为 viewer，
//!   并保持该线程的 provider session 加载，不能给所有线程订阅。

use std::sync::mpsc::{Receiver, Sender, channel};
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

/// 从 UI 发给监管者的控制消息。
#[derive(Clone, Debug)]
pub enum Control {
    /// 切换当前持有 live stream 的线程；`None` 表示不订阅任何线程。
    SelectThread(Option<String>),
}

/// 监管者句柄：UI 侧用它表达「当前在看哪个线程」。
#[derive(Clone, Debug)]
pub struct SupervisorHandle {
    control: Sender<Control>,
}

impl SupervisorHandle {
    pub fn select_thread(&self, thread_id: Option<String>) {
        let _ = self.control.send(Control::SelectThread(thread_id));
    }
}

/// 启动监管线程，返回 `(UI 事件接收端, 控制句柄)`。
pub fn spawn(config: SupervisorConfig) -> (Receiver<ClientEvent>, SupervisorHandle) {
    let (tx, rx) = channel();
    let (control_tx, control_rx) = channel();
    std::thread::spawn(move || run_with_control(config, tx, control_rx));
    (
        rx,
        SupervisorHandle {
            control: control_tx,
        },
    )
}

/// 运行一次连接 + 自动重连循环，直到 `tx` 关闭或收到不可恢复错误。
/// 阻塞，供后台线程调用；未显式选择时只订阅 shell 快照里的第一个线程。
pub fn run(config: SupervisorConfig, tx: Sender<ClientEvent>) {
    let (_control_tx, control_rx) = channel();
    run_with_control(config, tx, control_rx);
}

fn run_with_control(
    config: SupervisorConfig,
    tx: Sender<ClientEvent>,
    control_rx: Receiver<Control>,
) {
    let mut attempt = 0usize;
    let mut cursor = config.cursor.clone();
    let mut active_thread: Option<String> = None;
    let mut subscribed_thread: Option<String>;
    let mut thread_sub_id: Option<t3_protocol::RequestId>;
    let mut first_thread: Option<String> = None;

    loop {
        let _ = tx.send(ClientEvent::State(RpcState::Connecting));
        let url = format!("{}&wsTicket={}", config.ws_url, config.ws_ticket);
        let mut conn = match Connection::connect(&url) {
            Ok(c) => c,
            Err(e) => {
                let _ = tx.send(ClientEvent::State(RpcState::Failed(e.to_string())));
                if !wait_and_continue(attempt, &control_rx) {
                    return;
                }
                attempt += 1;
                continue;
            }
        };
        if let Err(e) = conn.start_subscriptions(&cursor) {
            let _ = tx.send(ClientEvent::State(RpcState::Failed(e.to_string())));
            if !wait_and_continue(attempt, &control_rx) {
                return;
            }
            attempt += 1;
            continue;
        }
        attempt = 0;
        subscribed_thread = None;
        thread_sub_id = None;

        loop {
            // 先排空控制消息，避免频繁切换时漏掉最后一次选择。
            while let Ok(control) = control_rx.try_recv() {
                match control {
                    Control::SelectThread(id) => active_thread = id,
                }
            }
            // 未显式选择时默认跟随 shell 快照里的第一个线程。
            let wanted = active_thread.clone().or_else(|| first_thread.clone());
            if wanted != subscribed_thread {
                if let Some(old) = thread_sub_id.take() {
                    let _ = conn.interrupt(&old);
                }
                let mut new_sub_id = None;
                if let Some(id) = wanted.clone() {
                    match conn.subscribe_thread(&id, &cursor) {
                        Ok(req_id) => new_sub_id = Some(req_id),
                        Err(e) => {
                            let _ = tx.send(ClientEvent::State(RpcState::Failed(e.to_string())));
                            break;
                        }
                    }
                }
                thread_sub_id = new_sub_id;
                subscribed_thread = wanted;
            }

            match conn.next_event_with_timeout(Some(Duration::from_millis(100))) {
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
                    if matches!(event, ClientEvent::Cancelled { .. }) {
                        continue;
                    }
                    if let ClientEvent::Shell(ShellStreamItem::Cursor { sequence }) = &event {
                        cursor.sequence = Some(*sequence);
                    }
                    if let ClientEvent::Shell(ShellStreamItem::Snapshot { snapshot }) = &event {
                        if snapshot.event_log_id.is_some() {
                            cursor.event_log_id = snapshot.event_log_id.clone();
                        }
                        cursor.sequence = None;
                        if first_thread.is_none() {
                            first_thread = snapshot
                                .threads
                                .first()
                                .and_then(|t| t.get("id").and_then(|v| v.as_str()))
                                .map(str::to_owned);
                        }
                    }
                    let stop = matches!(event, ClientEvent::State(RpcState::Failed(_)));
                    if tx.send(event).is_err() || stop {
                        return;
                    }
                }
                Ok(None) => {
                    // 读超时或 socket 关闭；控制消息在下一次循环开始时处理。
                }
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
        if !wait_and_continue(attempt, &control_rx) {
            return;
        }
        attempt += 1;
    }
}

/// 按退避等待；期间排空控制消息。
fn wait_and_continue(attempt: usize, control_rx: &Receiver<Control>) -> bool {
    let mut remaining = backoff_for(attempt);
    let step = Duration::from_millis(250);
    while remaining > Duration::ZERO {
        while let Ok(Control::SelectThread(id)) = control_rx.try_recv() {
            let _ = id;
        }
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

    /// 端到端验证：先 `just dev-server`，再 `cargo test -p t3_client --offline -- --ignored`。
    #[test]
    #[ignore]
    fn real_server_thread_timeline_snapshot() {
        let origin = "http://127.0.0.1:13773";
        let token = std::fs::read_to_string(
            std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tmp/dev-auth-token"),
        )
        .unwrap();
        let creds = crate::mint_ws_ticket(origin, token.trim()).unwrap();
        let config = SupervisorConfig {
            ws_url: t3_protocol::ws_url(origin, false, 1),
            http_origin: origin.into(),
            ws_ticket: creds.ws_ticket,
            cookie: creds.cookie,
            cursor: Cursor::default(),
        };
        let (rx, _handle) = spawn(config);

        let mut got_shell = false;
        let mut got_thread_snapshot = false;
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while std::time::Instant::now() < deadline {
            match rx.recv_timeout(std::time::Duration::from_millis(500)) {
                Ok(ClientEvent::Shell(ShellStreamItem::Snapshot { snapshot })) => {
                    assert!(!snapshot.threads.is_empty());
                    got_shell = true;
                }
                Ok(ClientEvent::Thread {
                    item: t3_contracts::ThreadStreamItem::Snapshot { projection, .. },
                    ..
                }) => {
                    assert!(!projection.thread.is_null());
                    got_thread_snapshot = true;
                }
                Ok(ClientEvent::State(RpcState::Failed(msg))) => panic!("rpc failed: {msg}"),
                Ok(ClientEvent::Raw { tag, value }) => panic!("unparsed chunk from {tag}: {value}"),
                _ => {}
            }
            if got_shell && got_thread_snapshot {
                break;
            }
        }
        assert!(got_shell, "missing shell snapshot");
        assert!(got_thread_snapshot, "missing thread snapshot");
    }

    /// 切换选中线程时，只应收到被选中线程的快照。
    #[test]
    #[ignore]
    fn real_server_select_thread_switches_stream() {
        let origin = "http://127.0.0.1:13773";
        let token = std::fs::read_to_string(
            std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tmp/dev-auth-token"),
        )
        .unwrap();
        let creds = crate::mint_ws_ticket(origin, token.trim()).unwrap();
        let config = SupervisorConfig {
            ws_url: t3_protocol::ws_url(origin, false, 1),
            http_origin: origin.into(),
            ws_ticket: creds.ws_ticket,
            cookie: creds.cookie,
            cursor: Cursor::default(),
        };
        let (rx, handle) = spawn(config);
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        let mut thread_ids: Vec<String> = Vec::new();
        let mut got_first_snapshot = false;
        while std::time::Instant::now() < deadline {
            match rx.recv_timeout(std::time::Duration::from_millis(300)) {
                Ok(ClientEvent::Shell(ShellStreamItem::Snapshot { snapshot })) => {
                    thread_ids = snapshot
                        .threads
                        .iter()
                        .filter_map(|t| t.get("id").and_then(|v| v.as_str()).map(str::to_owned))
                        .collect();
                }
                Ok(ClientEvent::Thread {
                    thread_id,
                    item: t3_contracts::ThreadStreamItem::Snapshot { .. },
                }) => {
                    assert!(
                        !thread_ids.is_empty(),
                        "thread snapshot before shell snapshot"
                    );
                    assert_eq!(
                        thread_ids.first().map(String::as_str),
                        Some(thread_id.as_str())
                    );
                    got_first_snapshot = true;
                    break;
                }
                _ => {}
            }
        }
        assert!(got_first_snapshot, "missing initial thread snapshot");
        assert!(thread_ids.len() >= 2, "need at least two threads");
        let second = thread_ids[1].clone();
        handle.select_thread(Some(second.clone()));
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        let mut switched = false;
        while std::time::Instant::now() < deadline {
            match rx.recv_timeout(std::time::Duration::from_millis(300)) {
                Ok(ClientEvent::Thread {
                    thread_id,
                    item: t3_contracts::ThreadStreamItem::Snapshot { .. },
                }) if thread_id == second => {
                    switched = true;
                    break;
                }
                _ => {}
            }
        }
        assert!(switched, "select_thread did not switch live stream");
    }
}
