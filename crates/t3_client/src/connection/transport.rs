//! WebSocket `effect/rpc` 会话与订阅状态机。
//!
//! 游标为 `(sequence, eventLogId)` 二元组；`snapshot-required` 需走 HTTP 快照回退
//! 后重新订阅，不能单用 sequence 恢复（见 `docs/03-core-subscriptions.md`）。

use std::collections::{HashMap, VecDeque};
use std::time::{Duration, Instant};

use serde::Serialize;
use serde_json::Value;
use tungstenite::http::Uri as Url;
use tungstenite::stream::MaybeTlsStream;
use tungstenite::{Message, WebSocket};

use t3_contracts::{
    ConfigStreamEvent, ShellStreamItem, SubscribeShellInput, SubscribeThreadInput, ThreadStreamItem,
};
use t3_protocol::{
    FrameReassembler, FromClient, FromServer, RequestId, decode_frame, encode_message,
};

#[derive(Debug)]
pub enum ConnectionError {
    Url(String),
    Handshake(String),
    Io(String),
    Protocol(String),
}

impl std::fmt::Display for ConnectionError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Url(m) | Self::Handshake(m) | Self::Io(m) | Self::Protocol(m) => f.write_str(m),
        }
    }
}

impl std::error::Error for ConnectionError {}

/// 客户端连接状态（供 GUI 渲染）。
#[derive(Clone, Debug, PartialEq)]
pub enum RpcState {
    Disconnected,
    Connecting,
    Connected {
        environment: String,
        server_version: String,
    },
    Failed(String),
}

/// 从 server 流中汇总出的 UI 事件。
#[derive(Clone, Debug)]
pub enum ClientEvent {
    State(RpcState),
    Config(ConfigStreamEvent),
    Shell(ShellStreamItem),
    Thread {
        thread_id: String,
        item: ThreadStreamItem,
    },
    /// 有界快照的历史分页结果（对齐上游 `applyThreadHistoryPage`）。
    ThreadHistoryPage {
        thread_id: String,
        page: t3_contracts::ThreadHistoryPage,
    },
    /// 线程流项解码失败（对齐上游 `onDefect`：不能静默丢弃快照）。
    ThreadDecodeFailed {
        thread_id: String,
        error: String,
    },
    /// 线程同步可恢复错误（对齐上游 `ThreadSyncError`），仅更新 UI 状态，不终止监管者。
    ThreadSyncError(String),
    /// 终端 attach/observe 流事件（解码自 `terminal.attach` / `terminal.observe` 的 Chunk）。
    TerminalAttach {
        event: t3_contracts::terminal::TerminalAttachStreamEvent,
    },
    /// 终端元数据订阅事件（`subscribeTerminalMetadata`）。
    TerminalMetadata {
        event: t3_contracts::terminal::TerminalMetadataStreamEvent,
    },
    /// `subscribeShell` 回复 `snapshot-required`：需 HTTP 快照回退后重新订阅。
    SnapshotRequired,
    /// 客户端主动 `Interrupt` 某个订阅后的正常终结确认。
    Cancelled {
        request_id: RequestId,
    },
    /// 一元 RPC 的结果（如 `orchestration.dispatchCommand`）；`tag` 供调用方区分返回类型。
    CommandResult {
        request_id: RequestId,
        tag: String,
        result: Result<Value, String>,
    },
    Raw {
        tag: String,
        value: Value,
    },
}

/// 游标二元组：必须与 `event_log_id` 成对持久化；取消不得推进游标。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Cursor {
    pub sequence: Option<u64>,
    pub event_log_id: Option<String>,
}

impl Cursor {
    /// 对齐官方 `environmentShells.ts`：只有「带着已持有的游标恢复」才允许
    /// `httpSnapshotFallback`，否则 server 会拒绝游标让我们走 HTTP 快照，
    /// 反而多一次往返和中间态空快照。每次订阅都请求 `synchronized` 完成标记。
    pub fn subscribe_shell_input(&self, http_fallback: bool) -> SubscribeShellInput {
        let resuming = self.event_log_id.is_some() && self.sequence.is_some();
        SubscribeShellInput {
            event_log_id: self.event_log_id.clone(),
            after_sequence: self.sequence,
            http_snapshot_fallback: (http_fallback && resuming).then_some(true),
            request_completion_marker: Some(true),
        }
    }

    pub fn subscribe_thread_input(&self, thread_id: String) -> SubscribeThreadInput {
        SubscribeThreadInput {
            thread_id,
            event_log_id: self.event_log_id.clone(),
            after_sequence: self.sequence,
            request_completion_marker: Some(true),
            accept_text_deltas: Some(true),
            accept_compact_ids: Some(true),
            accept_deduped_bodies: Some(true),
            accept_compact_item_bodies: Some(true),
            accept_bounded_snapshot: Some(true),
            accept_deferred_work: Some(true),
            accept_deferred_turns: Some(true),
            accept_compact_turn_items: Some(true),
            accept_pruned_off_window_messages: Some(true),
            accept_history_gap: Some(true),
        }
    }
}

/// 一个正在进行的 RPC 请求（一元或订阅流）。
#[derive(Debug)]
struct Pending {
    tag: String,
    thread_id: Option<String>,
    unary: bool,
}

/// 同步 WebSocket RPC 客户端。
pub struct Connection {
    ws: WebSocket<MaybeTlsStream<std::net::TcpStream>>,
    next_id: u64,
    pending: HashMap<RequestId, Pending>,
    reassembler: FrameReassembler,
    last_frame: Instant,
    event_queue: VecDeque<ClientEvent>,
}

impl Connection {
    /// 以已获得的 `wsTicket` 直接建立连接（URL 由 `t3_protocol::ws_url` 构造）。
    pub fn connect(ws_url: &str) -> Result<Self, ConnectionError> {
        let url = ws_url
            .parse::<Url>()
            .map_err(|e| ConnectionError::Url(e.to_string()))?;
        let (ws, _resp) =
            tungstenite::connect(url).map_err(|e| ConnectionError::Handshake(e.to_string()))?;
        Ok(Self {
            ws,
            next_id: 1,
            pending: HashMap::new(),
            reassembler: FrameReassembler::new(),
            last_frame: Instant::now(),
            event_queue: VecDeque::new(),
        })
    }

    /// 连接后发起 `server.subscribeConfig` 与 `orchestration.subscribeShell`。
    pub fn start_subscriptions(&mut self, cursor: &Cursor) -> Result<(), ConnectionError> {
        self.request(
            "subscribeServerConfig",
            // 上游 `withWireSubscriptionDefaults` 默认 `discoveryDeltas: true`，
            // 让延迟的 availableEditors 探测以 discoveryUpdated 增量送达。
            serde_json::json!({ "omitKeybindings": true, "discoveryDeltas": true }),
            None,
        )?;
        let input = cursor.subscribe_shell_input(true);
        self.request("orchestration.subscribeShell", to_value(&input)?, None)?;
        Ok(())
    }

    /// 订阅单个线程的时间线（可带 `acceptTextDeltas`）。
    pub fn subscribe_thread(
        &mut self,
        thread_id: &str,
        cursor: &Cursor,
    ) -> Result<RequestId, ConnectionError> {
        let input = cursor.subscribe_thread_input(thread_id.to_owned());
        self.request(
            "orchestration.subscribeThread",
            to_value(&input)?,
            Some(thread_id.to_owned()),
        )
    }

    /// 订阅某个 provider 的登录/安装认证状态（`provider.auth.subscribe` 流）。
    pub fn subscribe_provider_auth(
        &mut self,
        instance_id: &str,
    ) -> Result<RequestId, ConnectionError> {
        self.request(
            crate::commands::PROVIDER_AUTH_SUBSCRIBE,
            crate::commands::provider_setup_payload(instance_id),
            None,
        )
    }

    /// 订阅某个 provider 的安装状态（`provider.install.subscribe` 流）。
    pub fn subscribe_provider_install(
        &mut self,
        instance_id: &str,
    ) -> Result<RequestId, ConnectionError> {
        self.request(
            crate::commands::PROVIDER_INSTALL_SUBSCRIBE,
            crate::commands::provider_setup_payload(instance_id),
            None,
        )
    }

    /// 订阅全部终端元数据流（`subscribeTerminalMetadata`）。
    pub fn subscribe_terminal_metadata(&mut self) -> Result<RequestId, ConnectionError> {
        self.request(
            t3_contracts::terminal::WS_SUBSCRIBE_TERMINAL_METADATA,
            serde_json::json!({}),
            None,
        )
    }

    /// `terminal.open` 一元 RPC：返回 `TerminalSessionSnapshot`。
    pub fn terminal_open(
        &mut self,
        input: &t3_contracts::terminal::TerminalOpenInput,
    ) -> Result<RequestId, ConnectionError> {
        let payload = crate::terminal::open_payload(input).map_err(ConnectionError::Protocol)?;
        self.request_unary(
            t3_contracts::terminal::WS_TERMINAL_OPEN,
            payload,
            Some(input.thread_id.clone()),
        )
    }

    /// `terminal.attach` 流：持续收到 `TerminalAttachStreamEvent`。
    pub fn terminal_attach(
        &mut self,
        input: &t3_contracts::terminal::TerminalAttachInput,
    ) -> Result<RequestId, ConnectionError> {
        let payload = crate::terminal::attach_payload(input).map_err(ConnectionError::Protocol)?;
        self.request(
            t3_contracts::terminal::WS_TERMINAL_ATTACH,
            payload,
            Some(input.thread_id.clone()),
        )
    }

    /// `terminal.observe` 只读流：持续收到 `TerminalAttachStreamEvent`。
    pub fn terminal_observe(
        &mut self,
        input: &t3_contracts::terminal::TerminalObserveInput,
    ) -> Result<RequestId, ConnectionError> {
        let payload = crate::terminal::observe_payload(input).map_err(ConnectionError::Protocol)?;
        self.request(
            t3_contracts::terminal::WS_TERMINAL_OBSERVE,
            payload,
            Some(input.thread_id.clone()),
        )
    }

    /// `terminal.write`：按 `TERMINAL_WRITE_MAX_LENGTH` 分块发送，返回全部请求 id。
    pub fn terminal_write(
        &mut self,
        thread_id: &str,
        terminal_id: &str,
        text: &str,
        bracketed: bool,
    ) -> Result<Vec<RequestId>, ConnectionError> {
        let payloads = crate::terminal::write_payloads(thread_id, terminal_id, text, bracketed)
            .map_err(ConnectionError::Protocol)?;
        payloads
            .into_iter()
            .map(|payload| {
                self.request_unary(
                    t3_contracts::terminal::WS_TERMINAL_WRITE,
                    payload,
                    Some(thread_id.to_owned()),
                )
            })
            .collect()
    }

    /// `terminal.resize`。
    pub fn terminal_resize(
        &mut self,
        input: &t3_contracts::terminal::TerminalResizeInput,
    ) -> Result<RequestId, ConnectionError> {
        let payload = crate::terminal::resize_payload(input).map_err(ConnectionError::Protocol)?;
        self.request_unary(
            t3_contracts::terminal::WS_TERMINAL_RESIZE,
            payload,
            Some(input.thread_id.clone()),
        )
    }

    /// `terminal.clear`。
    pub fn terminal_clear(
        &mut self,
        input: &t3_contracts::terminal::TerminalSessionInput,
    ) -> Result<RequestId, ConnectionError> {
        let payload =
            serde_json::to_value(input).map_err(|e| ConnectionError::Protocol(e.to_string()))?;
        self.request_unary(
            t3_contracts::terminal::WS_TERMINAL_CLEAR,
            payload,
            Some(input.thread_id.clone()),
        )
    }

    /// `terminal.close`。
    pub fn terminal_close(
        &mut self,
        input: &t3_contracts::terminal::TerminalCloseInput,
    ) -> Result<RequestId, ConnectionError> {
        let payload = crate::terminal::close_payload(input).map_err(ConnectionError::Protocol)?;
        self.request_unary(
            t3_contracts::terminal::WS_TERMINAL_CLOSE,
            payload,
            Some(input.thread_id.clone()),
        )
    }

    /// 取消一个订阅/请求（`effect/rpc` 的 `Interrupt`），让 server 释放 viewer。
    pub fn interrupt(&mut self, id: &RequestId) -> Result<(), ConnectionError> {
        let msg = FromClient::interrupt(id.clone());
        let text = encode_message(&msg).map_err(|e| ConnectionError::Protocol(e.to_string()))?;
        self.send_text(&text)
    }

    /// 发一个 RPC；订阅会持续收到 `Chunk` 直到 `Exit`。
    pub fn request(
        &mut self,
        tag: &str,
        payload: Value,
        thread_id: Option<String>,
    ) -> Result<RequestId, ConnectionError> {
        self.request_with_mode(tag, payload, thread_id, false)
    }

    /// 发一个一元 RPC；`Exit` 会以 `ClientEvent::CommandResult` 回报。
    pub fn request_unary(
        &mut self,
        tag: &str,
        payload: Value,
        thread_id: Option<String>,
    ) -> Result<RequestId, ConnectionError> {
        self.request_with_mode(tag, payload, thread_id, true)
    }

    fn request_with_mode(
        &mut self,
        tag: &str,
        payload: Value,
        thread_id: Option<String>,
        unary: bool,
    ) -> Result<RequestId, ConnectionError> {
        let id = RequestId::Num(self.next_id);
        self.next_id += 1;
        let msg = FromClient::request(id.clone(), tag, payload);
        let text = encode_message(&msg).map_err(|e| ConnectionError::Protocol(e.to_string()))?;
        self.ws
            .send(Message::Text(text.into()))
            .map_err(|e| ConnectionError::Io(e.to_string()))?;
        self.pending.insert(
            id.clone(),
            Pending {
                tag: tag.to_owned(),
                thread_id,
                unary,
            },
        );
        Ok(id)
    }

    fn send_text(&mut self, text: &str) -> Result<(), ConnectionError> {
        self.ws
            .send(Message::Text(text.to_owned().into()))
            .map_err(|e| ConnectionError::Io(e.to_string()))
    }

    /// 从 socket 读出下一条 UI 事件；返回 `None` 表示通道关闭。
    /// 阻塞读取，适合放在后台线程；GUI 侧通过 channel 消费。
    pub fn next_event(&mut self) -> Result<Option<ClientEvent>, ConnectionError> {
        self.next_event_with_timeout(None)
    }

    /// 带超时的读取：`Ok(None)` 既可能是关闭也可能是超时，调用方用 `try_recv` 区分，
    /// 以便监管者在等待帧的同时响应控制消息（如切换当前订阅线程）。
    pub fn next_event_with_timeout(
        &mut self,
        timeout: Option<Duration>,
    ) -> Result<Option<ClientEvent>, ConnectionError> {
        if let Some(d) = timeout {
            set_read_timeout(self.ws.get_mut(), Some(d))?;
        }
        let result = self.next_event_inner();
        if timeout.is_some() {
            let _ = set_read_timeout(self.ws.get_mut(), None);
        }
        result
    }

    fn next_event_inner(&mut self) -> Result<Option<ClientEvent>, ConnectionError> {
        loop {
            if self.last_frame.elapsed() >= t3_protocol::PING_INTERVAL {
                let ping = encode_message(&FromClient::Ping)
                    .map_err(|e| ConnectionError::Protocol(e.to_string()))?;
                self.send_text(&ping)?;
                self.last_frame = Instant::now();
            }

            let msg = match self.ws.read() {
                Ok(msg) => msg,
                Err(tungstenite::Error::Io(e))
                    if e.kind() == std::io::ErrorKind::WouldBlock
                        || e.kind() == std::io::ErrorKind::TimedOut =>
                {
                    return Ok(None);
                }
                Err(e) => return Err(ConnectionError::Io(e.to_string())),
            };
            let text = match msg {
                Message::Text(t) => t.to_string(),
                Message::Ping(p) => {
                    self.ws
                        .send(Message::Pong(p))
                        .map_err(|e| ConnectionError::Io(e.to_string()))?;
                    continue;
                }
                Message::Pong(_) => continue,
                Message::Close(_) => return Ok(None),
                _ => continue,
            };

            // 分块传输时每段注入 Pong 作为存活帧，不计为完整帧。
            if text == r#"{"_tag":"Pong"}"# {
                continue;
            }
            let Some(frame) = self.reassembler.push(&text) else {
                continue;
            };
            self.last_frame = Instant::now();
            let messages =
                decode_frame(&frame).map_err(|e| ConnectionError::Protocol(e.to_string()))?;

            for message in messages {
                self.handle_message(message);
            }
            if let Some(event) = self.event_queue.pop_front() {
                return Ok(Some(event));
            }
        }
    }

    fn handle_message(&mut self, message: FromServer) {
        match message {
            FromServer::Chunk { request_id, values } => handle_chunk_values(
                &mut ChunkState {
                    pending: &self.pending,
                    event_queue: &mut self.event_queue,
                },
                request_id,
                values,
            ),
            FromServer::Exit { request_id, exit } => {
                let pending = self.pending.remove(&request_id);
                if let Some(p) = pending {
                    if p.unary {
                        let result = match exit {
                            t3_protocol::Exit::Success { value } => Ok(value),
                            t3_protocol::Exit::Failure { cause } => {
                                Err(format_failure_cause(&cause))
                            }
                        };
                        self.event_queue.push_back(ClientEvent::CommandResult {
                            request_id,
                            tag: p.tag,
                            result,
                        });
                        return;
                    }
                    let detail = match exit {
                        t3_protocol::Exit::Success { .. } => String::new(),
                        t3_protocol::Exit::Failure { cause } => {
                            // effect/rpc 会把被 Interrupt 的流以 Failure([Interrupt]) 结束，
                            // 这是客户端主动取消的确认，不是连接故障。
                            if cause.len() == 1
                                && matches!(cause[0], t3_protocol::Cause::Interrupt { .. })
                            {
                                self.event_queue
                                    .push_back(ClientEvent::Cancelled { request_id });
                                return;
                            }
                            format_failure_cause(&cause)
                        }
                    };
                    if !detail.is_empty() {
                        self.event_queue
                            .push_back(ClientEvent::State(RpcState::Failed(format!(
                                "{}: {detail}",
                                p.tag
                            ))));
                    }
                }
            }
            FromServer::Defect { defect } => {
                self.event_queue
                    .push_back(ClientEvent::State(RpcState::Failed(format!(
                        "defect: {defect}"
                    ))))
            }
            FromServer::ClientProtocolError { error, .. } => {
                self.event_queue
                    .push_back(ClientEvent::State(RpcState::Failed(format!(
                        "protocol error: {error}"
                    ))))
            }
            FromServer::Pong | FromServer::Request { .. } => {}
        }
    }
}

/// 把 effect `Cause` 格式化给 UI：优先使用 `ProviderSetupError` / `ServerSettingsError`
/// 的脱敏文案，避免把 OAuth code / token 或内部结构直接展示出来。
fn format_failure_cause(cause: &[t3_protocol::Cause]) -> String {
    for item in cause {
        let t3_protocol::Cause::Fail { error } = item else {
            continue;
        };
        let tag = error.get("_tag").and_then(Value::as_str);
        if tag == Some("ServerSettingsError")
            && let Ok(parsed) = serde_json::from_value::<
                t3_contracts::server_settings::ServerSettingsError,
            >(error.clone())
        {
            return parsed.message();
        }
        if tag == Some("ProviderSetupError")
            && let Ok(parsed) = serde_json::from_value::<
                t3_contracts::provider_setup::ProviderSetupError,
            >(error.clone())
        {
            return parsed.message();
        }
        if let Some(detail) = error
            .get("detail")
            .and_then(Value::as_str)
            .filter(|detail| !detail.trim().is_empty())
        {
            return detail.to_owned();
        }
    }
    format!("{cause:?}")
}

fn set_read_timeout(
    stream: &mut MaybeTlsStream<std::net::TcpStream>,
    timeout: Option<Duration>,
) -> Result<(), ConnectionError> {
    let tcp = match stream {
        MaybeTlsStream::Plain(tcp) => tcp,
        _ => return Ok(()),
    };
    tcp.set_read_timeout(timeout)
        .map_err(|e| ConnectionError::Io(e.to_string()))
}

fn handle_chunk_values(state: &mut ChunkState<'_>, request_id: RequestId, values: Vec<Value>) {
    let Some((tag, thread_id)) = state
        .pending
        .get(&request_id)
        .map(|p| (p.tag.clone(), p.thread_id.clone()))
    else {
        return;
    };
    for value in values {
        match tag.as_str() {
            "subscribeServerConfig" => {
                if let Ok(event) = serde_json::from_value::<ConfigStreamEvent>(value.clone()) {
                    state.event_queue.push_back(ClientEvent::Config(event));
                    continue;
                }
            }
            "orchestration.subscribeShell" => {
                if let Ok(event) = serde_json::from_value::<ShellStreamItem>(value.clone()) {
                    if matches!(event, ShellStreamItem::SnapshotRequired) {
                        state.event_queue.push_back(ClientEvent::SnapshotRequired);
                        continue;
                    }
                    state.event_queue.push_back(ClientEvent::Shell(event));
                    continue;
                }
            }
            "orchestration.subscribeThread" => {
                let thread_id = thread_id.clone().unwrap_or_default();
                let mut value = value;
                crate::connection::id_table::expand_record_ids(&mut value);
                crate::connection::bounded_snapshot::restore_bounded_snapshot(&mut value);
                match serde_json::from_value::<ThreadStreamItem>(value.clone()) {
                    Ok(item) => {
                        state
                            .event_queue
                            .push_back(ClientEvent::Thread { thread_id, item });
                        continue;
                    }
                    Err(error) => {
                        state
                            .event_queue
                            .push_back(ClientEvent::ThreadDecodeFailed {
                                thread_id,
                                error: error.to_string(),
                            });
                        continue;
                    }
                }
            }
            "subscribeTerminalMetadata" => {
                if let Ok(event) = serde_json::from_value::<
                    t3_contracts::terminal::TerminalMetadataStreamEvent,
                >(value.clone())
                {
                    state
                        .event_queue
                        .push_back(ClientEvent::TerminalMetadata { event });
                    continue;
                }
            }
            "terminal.attach" | "terminal.observe" => {
                if let Ok(event) = serde_json::from_value::<
                    t3_contracts::terminal::TerminalAttachStreamEvent,
                >(value.clone())
                {
                    state
                        .event_queue
                        .push_back(ClientEvent::TerminalAttach { event });
                    continue;
                }
            }
            _ => {}
        }
        state.event_queue.push_back(ClientEvent::Raw {
            tag: tag.clone(),
            value,
        });
    }
}

struct ChunkState<'a> {
    pending: &'a HashMap<RequestId, Pending>,
    event_queue: &'a mut VecDeque<ClientEvent>,
}

fn to_value<T: Serialize>(value: &T) -> Result<Value, ConnectionError> {
    serde_json::to_value(value).map_err(|e| ConnectionError::Protocol(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 一个 `Chunk` 可携带多个 `values`，必须全部入队，不能只取第一个。
    #[test]
    fn chunk_multiple_values_are_all_queued() {
        let mut pending = HashMap::new();
        pending.insert(
            RequestId::Num(1),
            Pending {
                tag: "orchestration.subscribeShell".into(),
                thread_id: None,
                unary: false,
            },
        );
        let mut event_queue = VecDeque::new();
        handle_chunk_values(
            &mut ChunkState {
                pending: &pending,
                event_queue: &mut event_queue,
            },
            RequestId::Num(1),
            vec![
                serde_json::json!({"kind": "cursor", "sequence": 5}),
                serde_json::json!({"kind": "cursor", "sequence": 6}),
            ],
        );
        assert_eq!(event_queue.len(), 2);
        assert!(matches!(
            event_queue.pop_front(),
            Some(ClientEvent::Shell(ShellStreamItem::Cursor { sequence: 5 }))
        ));
        assert!(matches!(
            event_queue.pop_front(),
            Some(ClientEvent::Shell(ShellStreamItem::Cursor { sequence: 6 }))
        ));
    }

    /// `provider.auth.subscribe` 的流式 `ProviderAuthState` 作为 Raw 事件透传给 UI。
    #[test]
    fn provider_auth_chunk_is_forwarded_as_raw_event() {
        let mut pending = HashMap::new();
        pending.insert(
            RequestId::Num(2),
            Pending {
                tag: "provider.auth.subscribe".into(),
                thread_id: None,
                unary: false,
            },
        );
        let mut event_queue = VecDeque::new();
        handle_chunk_values(
            &mut ChunkState {
                pending: &pending,
                event_queue: &mut event_queue,
            },
            RequestId::Num(2),
            vec![serde_json::json!({
                "instanceId": "codex",
                "phase": "waiting",
                "flowId": "flow-1"
            })],
        );
        match event_queue.pop_front() {
            Some(ClientEvent::Raw { tag, value }) => {
                assert_eq!(tag, "provider.auth.subscribe");
                assert_eq!(value["instanceId"], "codex");
                assert_eq!(value["phase"], "waiting");
            }
            other => panic!("expected Raw event, got {other:?}"),
        }
    }

    #[test]
    fn provider_install_chunk_is_forwarded_and_parses_typed_state() {
        use t3_contracts::provider_setup::ProviderInstallState;

        let mut pending = HashMap::new();
        pending.insert(
            RequestId::Num(3),
            Pending {
                tag: "provider.install.subscribe".into(),
                thread_id: None,
                unary: false,
            },
        );
        let mut event_queue = VecDeque::new();
        let value = serde_json::json!({
            "driver": "codex",
            "operationId": "op-1",
            "phase": "downloading",
            "downloadedBytes": 10,
            "totalBytes": 20,
            "version": "0.60.0",
            "installedVersion": null,
            "canRemove": false,
            "message": null
        });
        handle_chunk_values(
            &mut ChunkState {
                pending: &pending,
                event_queue: &mut event_queue,
            },
            RequestId::Num(3),
            vec![value.clone()],
        );
        match event_queue.pop_front() {
            Some(ClientEvent::Raw { tag, value }) => {
                assert_eq!(tag, "provider.install.subscribe");
                let state: ProviderInstallState = serde_json::from_value(value).unwrap();
                assert_eq!(state.phase, "downloading");
                assert_eq!(state.progress_percent(), Some(50));
            }
            other => panic!("expected Raw install event, got {other:?}"),
        }
    }

    #[test]
    fn failure_cause_formats_safe_setup_and_settings_messages() {
        let cause = vec![t3_protocol::Cause::Fail {
            error: serde_json::json!({
                "_tag": "ProviderSetupError",
                "instanceId": "codex",
                "operation": "auth",
                "detail": "Sign-in was cancelled."
            }),
        }];
        assert_eq!(format_failure_cause(&cause), "Sign-in was cancelled.");

        let cause = vec![t3_protocol::Cause::Fail {
            error: serde_json::json!({
                "_tag": "ServerSettingsError",
                "settingsPath": "providerInstances.cursor",
                "operation": "use-disallowed-provider",
                "providerInstanceId": "cursor",
                "managedBy": "Example Corp",
                "providerLabel": "Cursor"
            }),
        }];
        assert_eq!(
            format_failure_cause(&cause),
            "Example Corp's policy does not allow the Cursor provider."
        );

        let cause = vec![t3_protocol::Cause::Die {
            defect: serde_json::json!("boom"),
        }];
        assert!(format_failure_cause(&cause).contains("boom"));
    }

    /// 终端流与元数据 Chunk 走强类型 ClientEvent，不再落入 Raw。
    #[test]
    fn terminal_chunks_dispatch_typed_events() {
        let mut pending = HashMap::new();
        pending.insert(
            RequestId::Num(7),
            Pending {
                tag: t3_contracts::terminal::WS_TERMINAL_ATTACH.into(),
                thread_id: Some("t1".into()),
                unary: false,
            },
        );
        pending.insert(
            RequestId::Num(8),
            Pending {
                tag: t3_contracts::terminal::WS_SUBSCRIBE_TERMINAL_METADATA.into(),
                thread_id: None,
                unary: false,
            },
        );
        let mut event_queue = VecDeque::new();
        handle_chunk_values(
            &mut ChunkState {
                pending: &pending,
                event_queue: &mut event_queue,
            },
            RequestId::Num(7),
            vec![serde_json::json!({
                "type": "output", "threadId": "t1", "terminalId": "term-1",
                "sequence": 2, "data": "hi"
            })],
        );
        handle_chunk_values(
            &mut ChunkState {
                pending: &pending,
                event_queue: &mut event_queue,
            },
            RequestId::Num(8),
            vec![serde_json::json!({
                "type": "upsert",
                "terminal": {
                    "threadId": "t1", "terminalId": "term-1", "cwd": "/home/aa",
                    "worktreePath": null, "status": "running", "pid": 42,
                    "exitCode": null, "exitSignal": null, "hasRunningSubprocess": true,
                    "label": "zsh", "updatedAt": "2027-01-01T00:00:00Z"
                }
            })],
        );
        assert!(matches!(
            event_queue.pop_front(),
            Some(ClientEvent::TerminalAttach {
                event: t3_contracts::terminal::TerminalAttachStreamEvent::Output { data, .. }
            }) if data == "hi"
        ));
        assert!(matches!(
            event_queue.pop_front(),
            Some(ClientEvent::TerminalMetadata {
                event: t3_contracts::terminal::TerminalMetadataStreamEvent::Upsert { .. }
            })
        ));
        assert!(event_queue.is_empty());
    }

    /// 端到端验证：先 `just dev-server`，再 `cargo test -p t3_client --offline -- --ignored`。
    #[test]
    #[ignore]
    fn real_server_config_and_shell_snapshots() {
        let mut conn = crate::test_support::dev_connection();
        conn.start_subscriptions(&Cursor::default()).unwrap();

        let mut got_config = false;
        let mut got_shell = false;
        for _ in 0..20 {
            let event = conn.next_event().unwrap().expect("socket closed");
            match event {
                ClientEvent::Config(ConfigStreamEvent::Snapshot { config, .. }) => {
                    assert!(!config.environment.label.is_empty());
                    assert!(!config.cwd.is_empty());
                    got_config = true;
                }
                ClientEvent::State(RpcState::Failed(msg)) => panic!("rpc failed: {msg}"),
                ClientEvent::Shell(ShellStreamItem::Snapshot {
                    snapshot,
                    resolved_repository_identity_roots: None,
                }) => {
                    assert!(snapshot.event_log_id.is_some());
                    got_shell = true;
                }
                ClientEvent::Raw { tag, value } => {
                    panic!("unparsed chunk from {tag}: {value}")
                }
                _ => {}
            }
            if got_config && got_shell {
                break;
            }
        }
        assert!(got_config, "missing ConfigStreamEvent::Snapshot");
        assert!(got_shell, "missing ShellStreamItem::Snapshot");
    }
}
