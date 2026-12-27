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
    /// `subscribeShell` 回复 `snapshot-required`：需 HTTP 快照回退后重新订阅。
    SnapshotRequired,
    /// 客户端主动 `Interrupt` 某个订阅后的正常终结确认。
    Cancelled {
        request_id: RequestId,
    },
    /// 一元 RPC 的结果（如 `orchestration.dispatchCommand`）。
    CommandResult {
        request_id: RequestId,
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
            accept_text_deltas: Some(true),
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
    config_ready: bool,
    shell_cursor: Cursor,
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
            config_ready: false,
            shell_cursor: Cursor::default(),
            event_queue: VecDeque::new(),
        })
    }

    /// 连接后发起 `server.subscribeConfig` 与 `orchestration.subscribeShell`。
    pub fn start_subscriptions(&mut self, cursor: &Cursor) -> Result<(), ConnectionError> {
        self.request(
            "subscribeServerConfig",
            serde_json::json!({ "omitKeybindings": true }),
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
                    config_ready: &mut self.config_ready,
                    shell_cursor: &mut self.shell_cursor,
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
                            t3_protocol::Exit::Failure { cause } => Err(format!("{cause:?}")),
                        };
                        self.event_queue
                            .push_back(ClientEvent::CommandResult { request_id, result });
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
                            format!("{cause:?}")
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

    pub fn config_ready(&self) -> bool {
        self.config_ready
    }

    pub fn shell_cursor(&self) -> &Cursor {
        &self.shell_cursor
    }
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
                    if matches!(event, ConfigStreamEvent::Snapshot { .. }) {
                        *state.config_ready = true;
                    }
                    state.event_queue.push_back(ClientEvent::Config(event));
                    continue;
                }
            }
            "orchestration.subscribeShell" => {
                if let Ok(event) = serde_json::from_value::<ShellStreamItem>(value.clone()) {
                    match &event {
                        ShellStreamItem::Snapshot { snapshot } => {
                            state.shell_cursor.event_log_id = snapshot.event_log_id.clone();
                        }
                        ShellStreamItem::Synchronized { event_log_id, .. } => {
                            if event_log_id.is_some() {
                                state.shell_cursor.event_log_id = event_log_id.clone();
                            }
                        }
                        ShellStreamItem::SnapshotRequired => {
                            state.event_queue.push_back(ClientEvent::SnapshotRequired);
                            continue;
                        }
                        _ => {}
                    }
                    if let Some(sequence) = event.cursor_sequence() {
                        state.shell_cursor.sequence = Some(
                            state
                                .shell_cursor
                                .sequence
                                .map_or(sequence, |current| current.max(sequence)),
                        );
                    }
                    state.event_queue.push_back(ClientEvent::Shell(event));
                    continue;
                }
            }
            "orchestration.subscribeThread" => {
                if let Ok(item) = serde_json::from_value::<ThreadStreamItem>(value.clone()) {
                    state.event_queue.push_back(ClientEvent::Thread {
                        thread_id: thread_id.clone().unwrap_or_default(),
                        item,
                    });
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
    config_ready: &'a mut bool,
    shell_cursor: &'a mut Cursor,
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
        let mut config_ready = false;
        let mut shell_cursor = Cursor::default();
        let mut event_queue = VecDeque::new();
        handle_chunk_values(
            &mut ChunkState {
                pending: &pending,
                config_ready: &mut config_ready,
                shell_cursor: &mut shell_cursor,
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
        assert_eq!(shell_cursor.sequence, Some(6));
    }

    /// 端到端验证：先 `just dev-server`，再 `cargo test -p t3_client --offline -- --ignored`。
    #[test]
    #[ignore]
    fn real_server_config_and_shell_snapshots() {
        let origin = "http://127.0.0.1:13773";
        let token = std::fs::read_to_string(
            std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tmp/dev-auth-token"),
        )
        .unwrap();
        let creds = crate::mint_ws_ticket(origin, token.trim()).unwrap();
        let url = format!(
            "{}&wsTicket={}",
            t3_protocol::ws_url(origin, false, 1),
            creds.ws_ticket
        );
        let mut conn = Connection::connect(&url).unwrap();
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
                ClientEvent::Shell(ShellStreamItem::Snapshot { snapshot }) => {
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
