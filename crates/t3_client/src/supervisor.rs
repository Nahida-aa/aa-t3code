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

use serde_json::Value;

use crate::auth::{
    fetch_http_shell_snapshot, fetch_http_thread_history_page, fetch_http_thread_snapshot,
};
use crate::connection::{ClientEvent, Connection, ConnectionError, Cursor, RpcState};
use crate::state::{Action, Step, SupervisorState};
use crate::terminal_coordinator::TerminalCoordinator;
use crate::terminal_scheduler::TerminalOp;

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
    /// 请求当前有界快照之外更早的历史分页。
    LoadThreadHistory,
    /// 发起一个一元命令 RPC；结果由 `ClientEvent::CommandResult` 回报。
    DispatchCommand { payload: Value },
    /// 发起任意一元 RPC（如 `server.updateSettings`）。
    RequestUnary { tag: &'static str, payload: Value },
    /// 订阅/切换当前 provider 的认证状态流；`None` 取消订阅。
    SubscribeProviderAuth(Option<String>),
    /// 订阅/切换当前 provider 的安装状态流；`None` 取消订阅。
    SubscribeProviderInstall(Option<String>),
    /// 终端操作：打开、附着、只读观察、写入、缩放、清屏、关闭。
    TerminalOpen {
        input: t3_contracts::terminal::TerminalOpenInput,
    },
    TerminalAttach {
        input: t3_contracts::terminal::TerminalAttachInput,
    },
    TerminalObserve {
        input: t3_contracts::terminal::TerminalObserveInput,
    },
    TerminalWrite {
        thread_id: String,
        terminal_id: String,
        text: String,
        bracketed: bool,
    },
    TerminalResize {
        input: t3_contracts::terminal::TerminalResizeInput,
    },
    TerminalClear {
        input: t3_contracts::terminal::TerminalSessionInput,
    },
    TerminalClose {
        input: t3_contracts::terminal::TerminalCloseInput,
    },
}

/// 监管者句柄：UI 侧用它表达「当前在看哪个线程」以及发送命令。
#[derive(Clone, Debug)]
pub struct SupervisorHandle {
    control: Sender<Control>,
}

impl SupervisorHandle {
    pub fn select_thread(&self, thread_id: Option<String>) {
        let _ = self.control.send(Control::SelectThread(thread_id));
    }

    /// 加载当前线程更早的历史页（对齐上游 `loadOlderHistory`）。
    pub fn load_thread_history(&self) {
        let _ = self.control.send(Control::LoadThreadHistory);
    }

    /// 用 `orchestration.dispatchCommand` 发送一条命令；`payload` 需自带幂等 `commandId`。
    pub fn dispatch_command(&self, payload: Value) {
        let _ = self.control.send(Control::DispatchCommand { payload });
    }

    /// 发起一元 RPC；结果由 `ClientEvent::CommandResult` 回报。
    pub fn request_unary(&self, tag: &'static str, payload: Value) {
        let _ = self.control.send(Control::RequestUnary { tag, payload });
    }

    /// 订阅当前详情页 provider 的认证状态流。
    pub fn subscribe_provider_auth(&self, instance_id: Option<String>) {
        let _ = self
            .control
            .send(Control::SubscribeProviderAuth(instance_id));
    }

    /// 订阅当前详情页 provider 的安装状态流。
    pub fn subscribe_provider_install(&self, instance_id: Option<String>) {
        let _ = self
            .control
            .send(Control::SubscribeProviderInstall(instance_id));
    }

    pub fn terminal_open(&self, input: t3_contracts::terminal::TerminalOpenInput) {
        let _ = self.control.send(Control::TerminalOpen { input });
    }

    pub fn terminal_attach(&self, input: t3_contracts::terminal::TerminalAttachInput) {
        let _ = self.control.send(Control::TerminalAttach { input });
    }

    pub fn terminal_observe(&self, input: t3_contracts::terminal::TerminalObserveInput) {
        let _ = self.control.send(Control::TerminalObserve { input });
    }

    pub fn terminal_write(
        &self,
        thread_id: String,
        terminal_id: String,
        text: String,
        bracketed: bool,
    ) {
        let _ = self.control.send(Control::TerminalWrite {
            thread_id,
            terminal_id,
            text,
            bracketed,
        });
    }

    pub fn terminal_resize(&self, input: t3_contracts::terminal::TerminalResizeInput) {
        let _ = self.control.send(Control::TerminalResize { input });
    }

    pub fn terminal_clear(&self, input: t3_contracts::terminal::TerminalSessionInput) {
        let _ = self.control.send(Control::TerminalClear { input });
    }

    pub fn terminal_close(&self, input: t3_contracts::terminal::TerminalCloseInput) {
        let _ = self.control.send(Control::TerminalClose { input });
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

fn run_with_control(
    config: SupervisorConfig,
    tx: Sender<ClientEvent>,
    control_rx: Receiver<Control>,
) {
    let mut attempt = 0usize;
    let mut state = SupervisorState::new(config.cursor.clone());
    let env = config.http_origin.clone();
    let mut terminals = TerminalCoordinator::new();
    let mut thread_sub_id: Option<t3_protocol::RequestId>;
    let mut provider_auth_instance: Option<String> = None;
    let mut provider_install_instance: Option<String> = None;

    loop {
        let _ = tx.send(ClientEvent::State(RpcState::Connecting));
        let url = format!("{}&wsTicket={}", config.ws_url, config.ws_ticket);
        let mut conn = match Connection::connect(&url) {
            Ok(c) => c,
            Err(e) => {
                let _ = tx.send(ClientEvent::State(RpcState::Failed(e.to_string())));
                if !wait_and_continue(attempt, &control_rx, &tx) {
                    return;
                }
                attempt += 1;
                continue;
            }
        };
        if let Err(e) = conn.start_subscriptions(&state.cursor) {
            let _ = tx.send(ClientEvent::State(RpcState::Failed(e.to_string())));
            if !wait_and_continue(attempt, &control_rx, &tx) {
                return;
            }
            attempt += 1;
            continue;
        }
        attempt = 0;
        state.on_reconnect();
        terminals.on_reconnect();
        thread_sub_id = None;
        let mut terminal_metadata_sub_id = match conn.subscribe_terminal_metadata() {
            Ok(id) => Some(id),
            Err(e) => {
                let _ = tx.send(ClientEvent::State(RpcState::Failed(e.to_string())));
                None
            }
        };
        let mut provider_auth_sub_id = if let Some(instance_id) = provider_auth_instance.as_deref()
        {
            match conn.subscribe_provider_auth(instance_id) {
                Ok(id) => Some(id),
                Err(e) => {
                    let _ = tx.send(ClientEvent::State(RpcState::Failed(e.to_string())));
                    None
                }
            }
        } else {
            None
        };
        let mut provider_install_sub_id =
            if let Some(instance_id) = provider_install_instance.as_deref() {
                match conn.subscribe_provider_install(instance_id) {
                    Ok(id) => Some(id),
                    Err(e) => {
                        let _ = tx.send(ClientEvent::State(RpcState::Failed(e.to_string())));
                        None
                    }
                }
            } else {
                None
            };

        loop {
            // 先排空控制消息，避免频繁切换时漏掉最后一次选择。
            while let Ok(control) = control_rx.try_recv() {
                match control {
                    Control::SelectThread(id) => state.active_thread = id,
                    Control::LoadThreadHistory => {
                        if let Some(Action::Stop) = apply_actions(
                            state.request_thread_history(),
                            &mut conn,
                            &tx,
                            &config,
                            &mut thread_sub_id,
                            &mut state,
                        ) {
                            return;
                        }
                    }
                    Control::DispatchCommand { payload } => {
                        if let Err(e) =
                            conn.request_unary(crate::commands::DISPATCH_COMMAND, payload, None)
                        {
                            let _ = tx.send(ClientEvent::State(RpcState::Failed(e.to_string())));
                        }
                    }
                    Control::RequestUnary { tag, payload } => {
                        if let Err(e) = conn.request_unary(tag, payload, None) {
                            let _ = tx.send(ClientEvent::State(RpcState::Failed(e.to_string())));
                        }
                    }
                    Control::SubscribeProviderAuth(next) => {
                        if next != provider_auth_instance {
                            if let Some(old) = provider_auth_sub_id.take() {
                                let _ = conn.interrupt(&old);
                            }
                            provider_auth_instance = next;
                            provider_auth_sub_id = None;
                            if let Some(instance_id) = provider_auth_instance.as_deref() {
                                match conn.subscribe_provider_auth(instance_id) {
                                    Ok(id) => provider_auth_sub_id = Some(id),
                                    Err(e) => {
                                        let _ = tx.send(ClientEvent::State(RpcState::Failed(
                                            e.to_string(),
                                        )));
                                    }
                                }
                            }
                        }
                    }
                    Control::SubscribeProviderInstall(next) => {
                        if next != provider_install_instance {
                            if let Some(old) = provider_install_sub_id.take() {
                                let _ = conn.interrupt(&old);
                            }
                            provider_install_instance = next;
                            provider_install_sub_id = None;
                            if let Some(instance_id) = provider_install_instance.as_deref() {
                                match conn.subscribe_provider_install(instance_id) {
                                    Ok(id) => provider_install_sub_id = Some(id),
                                    Err(e) => {
                                        let _ = tx.send(ClientEvent::State(RpcState::Failed(
                                            e.to_string(),
                                        )));
                                    }
                                }
                            }
                        }
                    }
                    Control::TerminalOpen { input } => {
                        terminals.enqueue(env.clone(), TerminalOp::Open(input));
                    }
                    Control::TerminalAttach { input } => {
                        terminals.enqueue(env.clone(), TerminalOp::Attach(input));
                    }
                    Control::TerminalObserve { input } => {
                        terminals.enqueue(env.clone(), TerminalOp::Observe(input));
                    }
                    Control::TerminalWrite {
                        thread_id,
                        terminal_id,
                        text,
                        bracketed,
                    } => {
                        if let Err(e) =
                            terminals.write(&mut conn, &thread_id, &terminal_id, &text, bracketed)
                        {
                            let _ = tx.send(ClientEvent::State(RpcState::Failed(e)));
                        }
                    }
                    Control::TerminalResize { input } => {
                        terminals.enqueue(env.clone(), TerminalOp::Resize(input));
                    }
                    Control::TerminalClear { input } => {
                        terminals.enqueue(env.clone(), TerminalOp::Clear(input));
                    }
                    Control::TerminalClose { input } => {
                        terminals.enqueue(env.clone(), TerminalOp::Close(input));
                    }
                }
            }
            for error in terminals.drain(&env, &mut conn) {
                let _ = tx.send(ClientEvent::State(RpcState::Failed(error)));
            }
            if let Some(Action::Stop) = apply_actions(
                state.reconcile(),
                &mut conn,
                &tx,
                &config,
                &mut thread_sub_id,
                &mut state,
            ) {
                return;
            }

            match conn.next_event_with_timeout(Some(Duration::from_millis(100))) {
                Ok(Some(event)) => {
                    terminals.on_event(&env, &event);
                    for error in terminals.drain(&env, &mut conn) {
                        let _ = tx.send(ClientEvent::State(RpcState::Failed(error)));
                    }
                    let step = state.on_event(event);
                    match apply_actions(
                        step,
                        &mut conn,
                        &tx,
                        &config,
                        &mut thread_sub_id,
                        &mut state,
                    ) {
                        Some(Action::Reconnect) => break,
                        Some(Action::Stop) => {
                            if let Some(id) = terminal_metadata_sub_id.take() {
                                let _ = conn.interrupt(&id);
                            }
                            return;
                        }
                        _ => {}
                    }
                }
                Ok(None) => {
                    // 读超时或 socket 关闭；控制消息在下一次循环开始时处理。
                }
                Err(e @ ConnectionError::Io(_)) | Err(e @ ConnectionError::Protocol(_)) => {
                    let step = state.on_transport_error(true);
                    let _ = tx.send(ClientEvent::State(RpcState::Failed(e.to_string())));
                    match apply_actions(
                        step,
                        &mut conn,
                        &tx,
                        &config,
                        &mut thread_sub_id,
                        &mut state,
                    ) {
                        Some(Action::Stop) => {
                            if let Some(id) = terminal_metadata_sub_id.take() {
                                let _ = conn.interrupt(&id);
                            }
                            return;
                        }
                        _ => break,
                    }
                }
                Err(e) => {
                    let _ = tx.send(ClientEvent::State(RpcState::Failed(e.to_string())));
                    return;
                }
            }
        }
        if !wait_and_continue(attempt, &control_rx, &tx) {
            return;
        }
        attempt += 1;
    }
}

/// 将纯状态机的动作翻译成 socket 操作；返回终止性的动作。
fn apply_actions(
    step: Step,
    conn: &mut Connection,
    tx: &Sender<ClientEvent>,
    config: &SupervisorConfig,
    thread_sub_id: &mut Option<t3_protocol::RequestId>,
    state: &mut SupervisorState,
) -> Option<Action> {
    let mut terminal = None;
    for event in step.events {
        if tx.send(event).is_err() {
            return Some(Action::Stop);
        }
    }
    let mut actions = step.actions;
    let mut index = 0;
    while index < actions.len() {
        let action = actions[index].clone();
        index += 1;
        match action {
            Action::SubscribeThread(id) => {
                // 冷打开先 HTTP 取线程快照并立即渲染（对齐上游 ThreadSnapshotLoader），
                // 拿到 (sequence, eventLogId) 后再以该游标订阅 WS 增量。
                if state.thread_cursor.sequence.is_none() {
                    let response =
                        fetch_http_thread_snapshot(&config.http_origin, &config.cookie, &id)
                            .map_err(|e| e.to_string());
                    let step = state.on_http_thread_snapshot(id.clone(), response);
                    for event in step.events {
                        if tx.send(event).is_err() {
                            return Some(Action::Stop);
                        }
                    }
                    actions.extend(step.actions);
                    continue;
                }
                let thread_cursor = state.thread_subscribe_cursor();
                match conn.subscribe_thread(&id, &thread_cursor) {
                    Ok(req_id) => *thread_sub_id = Some(req_id),
                    Err(e) => {
                        let _ = tx.send(ClientEvent::State(RpcState::Failed(e.to_string())));
                        return Some(Action::Stop);
                    }
                }
            }
            Action::InterruptThread => {
                if let Some(old) = thread_sub_id.take() {
                    let _ = conn.interrupt(&old);
                }
            }
            Action::HttpSnapshot {
                event_log_id,
                resume_from,
            } => {
                match fetch_http_shell_snapshot(
                    &config.http_origin,
                    &config.cookie,
                    event_log_id.as_deref(),
                    resume_from,
                ) {
                    Ok(response) => {
                        let step = state.on_http_snapshot(response);
                        for event in step.events {
                            if tx.send(event).is_err() {
                                return Some(Action::Stop);
                            }
                        }
                        terminal = Some(Action::Reconnect);
                    }
                    Err(e) => {
                        let _ = tx.send(ClientEvent::State(RpcState::Failed(format!(
                            "http snapshot fallback: {e}"
                        ))));
                        return Some(Action::Stop);
                    }
                }
            }
            Action::ResubscribeThread { thread_id } => {
                if let Some(old) = thread_sub_id.take() {
                    let _ = conn.interrupt(&old);
                }
                actions.push(Action::SubscribeThread(thread_id));
            }
            Action::FetchThreadHistoryPage { thread_id, cursor } => {
                let response = fetch_http_thread_history_page(
                    &config.http_origin,
                    &config.cookie,
                    &thread_id,
                    &cursor,
                )
                .map_err(|e| e.to_string());
                let step = state.on_thread_history_page(thread_id, cursor, response);
                for event in step.events {
                    if tx.send(event).is_err() {
                        return Some(Action::Stop);
                    }
                }
                actions.extend(step.actions);
            }
            Action::Reconnect => terminal = Some(Action::Reconnect),
            Action::Stop => terminal = Some(Action::Stop),
        }
    }
    terminal
}

/// 按退避等待；期间排空控制消息，UI 接收端关闭时立即退出。
fn wait_and_continue(
    attempt: usize,
    control_rx: &Receiver<Control>,
    tx: &Sender<ClientEvent>,
) -> bool {
    let mut remaining = backoff_for(attempt);
    let step = Duration::from_millis(250);
    while remaining > Duration::ZERO {
        while control_rx.try_recv().is_ok() {
            // 重连退避期间不重放 mutation；丢弃未确认命令，交由调用方按 commandId 显式重试。
        }
        if tx.send(ClientEvent::State(RpcState::Connecting)).is_err() {
            return false;
        }
        std::thread::sleep(step.min(remaining));
        remaining = remaining.saturating_sub(step);
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use t3_contracts::ShellStreamItem;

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
        assert_eq!(shell.request_completion_marker, Some(true));

        // 无游标时不应请求 HTTP 回退，否则 server 会主动拒绝并产生额外快照。
        let fresh = Cursor {
            sequence: None,
            event_log_id: None,
        }
        .subscribe_shell_input(true);
        assert_eq!(fresh.http_snapshot_fallback, None);
        assert_eq!(fresh.request_completion_marker, Some(true));

        let thread = cursor.subscribe_thread_input("t1".into());
        assert_eq!(thread.accept_text_deltas, Some(true));
        assert_eq!(thread.event_log_id.as_deref(), Some("log-1"));
    }

    /// 端到端验证：先 `just dev-server`，再 `cargo test -p t3_client --offline -- --ignored`。
    #[test]
    #[ignore]
    fn real_server_thread_timeline_snapshot() {
        let (rx, _handle) = spawn(crate::test_support::dev_supervisor_config());

        let mut got_shell = false;
        let mut got_thread_snapshot = false;
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while std::time::Instant::now() < deadline {
            match rx.recv_timeout(std::time::Duration::from_millis(500)) {
                Ok(ClientEvent::Shell(ShellStreamItem::Snapshot {
                    snapshot,
                    resolved_repository_identity_roots: None,
                })) => {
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
        let (rx, handle) = spawn(crate::test_support::dev_supervisor_config());
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        let mut thread_ids: Vec<String> = Vec::new();
        let mut got_first_snapshot = false;
        while std::time::Instant::now() < deadline {
            match rx.recv_timeout(std::time::Duration::from_millis(300)) {
                Ok(ClientEvent::Shell(ShellStreamItem::Snapshot {
                    snapshot,
                    resolved_repository_identity_roots: None,
                })) => {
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

    /// 端到端验证：通过 `SupervisorHandle::dispatch_command` 发真实用户消息，
    /// 收到一元 `CommandResult` 且同一 `commandId` 重放幂等。
    #[test]
    #[ignore]
    fn real_server_dispatch_command_is_idempotent() {
        let (rx, handle) = spawn(crate::test_support::dev_supervisor_config());
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        let mut thread_id: Option<String> = None;
        while std::time::Instant::now() < deadline {
            if let Ok(ClientEvent::Shell(ShellStreamItem::Snapshot {
                snapshot,
                resolved_repository_identity_roots: None,
            })) = rx.recv_timeout(std::time::Duration::from_millis(300))
                && let Some(id) = snapshot
                    .threads
                    .first()
                    .and_then(|t| t.get("id").and_then(|v| v.as_str()))
            {
                thread_id = Some(id.to_owned());
                break;
            }
        }
        let thread_id = thread_id.expect("missing thread in shell snapshot");
        handle.select_thread(Some(thread_id.clone()));

        let command_id = crate::commands::new_command_id();
        let message_id = crate::commands::new_command_id();
        let payload = crate::commands::send_user_message(
            &command_id,
            &thread_id,
            &message_id,
            "hello from rust client integration test",
        );
        // 同一个 commandId 连发两次，server 应按 receipt 去重。
        handle.dispatch_command(payload.clone());
        handle.dispatch_command(payload);

        // server 按 commandId 去重：两次发送只应得到一个成功结果（不会重复创建消息）。
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        let mut result = None;
        while std::time::Instant::now() < deadline {
            match rx.recv_timeout(std::time::Duration::from_millis(300)) {
                Ok(ClientEvent::CommandResult { result: r, .. }) => {
                    result = Some(r.expect("dispatchCommand failed"));
                    break;
                }
                Ok(ClientEvent::State(RpcState::Failed(msg))) => panic!("rpc failed: {msg}"),
                _ => {}
            }
        }
        assert!(result.is_some(), "missing command result");
        let mut duplicate = false;
        while let Ok(ClientEvent::CommandResult { .. }) =
            rx.recv_timeout(std::time::Duration::from_millis(200))
        {
            duplicate = true;
        }
        assert!(!duplicate, "commandId replay produced a duplicate result");
    }
}
