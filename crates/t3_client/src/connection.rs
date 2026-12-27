//! WebSocket `effect/rpc` 会话与订阅状态机。
//!
//! 游标为 `(sequence, eventLogId)` 二元组；`snapshot-required` 需走 HTTP 快照回退
//! 后重新订阅，不能单用 sequence 恢复（见 `docs/03-core-subscriptions.md`）。

use std::collections::HashMap;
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
    pub fn subscribe_shell_input(&self, http_fallback: bool) -> SubscribeShellInput {
        SubscribeShellInput {
            event_log_id: self.event_log_id.clone(),
            after_sequence: self.sequence,
            http_snapshot_fallback: http_fallback.then_some(true),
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
                if let Some(event) = self.handle_message(message) {
                    return Ok(Some(event));
                }
            }
        }
    }

    fn handle_message(&mut self, message: FromServer) -> Option<ClientEvent> {
        match message {
            FromServer::Chunk { request_id, values } => {
                let (tag, thread_id) = {
                    let p = self.pending.get(&request_id)?;
                    (p.tag.clone(), p.thread_id.clone())
                };
                for value in values {
                    match tag.as_str() {
                        "subscribeServerConfig" => {
                            if let Ok(event) =
                                serde_json::from_value::<ConfigStreamEvent>(value.clone())
                            {
                                if matches!(event, ConfigStreamEvent::Snapshot { .. }) {
                                    self.config_ready = true;
                                }
                                return Some(ClientEvent::Config(event));
                            }
                        }
                        "orchestration.subscribeShell" => {
                            if let Ok(event) =
                                serde_json::from_value::<ShellStreamItem>(value.clone())
                            {
                                match &event {
                                    ShellStreamItem::Snapshot { snapshot } => {
                                        self.shell_cursor.event_log_id =
                                            snapshot.event_log_id.clone();
                                    }
                                    ShellStreamItem::Synchronized { event_log_id, .. } => {
                                        if event_log_id.is_some() {
                                            self.shell_cursor.event_log_id = event_log_id.clone();
                                        }
                                    }
                                    ShellStreamItem::Cursor { sequence } => {
                                        self.shell_cursor.sequence = Some(*sequence);
                                    }
                                    ShellStreamItem::SnapshotRequired => {
                                        return Some(ClientEvent::SnapshotRequired);
                                    }
                                    _ => {}
                                }
                                return Some(ClientEvent::Shell(event));
                            }
                        }
                        "orchestration.subscribeThread" => {
                            if let Ok(item) =
                                serde_json::from_value::<ThreadStreamItem>(value.clone())
                            {
                                return Some(ClientEvent::Thread {
                                    thread_id: thread_id.unwrap_or_default(),
                                    item,
                                });
                            }
                        }
                        _ => {}
                    }
                    return Some(ClientEvent::Raw {
                        tag: tag.clone(),
                        value,
                    });
                }
                None
            }
            FromServer::Exit { request_id, exit } => {
                let pending = self.pending.remove(&request_id);
                if let Some(p) = pending {
                    if p.unary {
                        let result = match exit {
                            t3_protocol::Exit::Success { value } => Ok(value),
                            t3_protocol::Exit::Failure { cause } => Err(format!("{cause:?}")),
                        };
                        return Some(ClientEvent::CommandResult { request_id, result });
                    }
                    let detail = match exit {
                        t3_protocol::Exit::Success { .. } => String::new(),
                        t3_protocol::Exit::Failure { cause } => {
                            // effect/rpc 会把被 Interrupt 的流以 Failure([Interrupt]) 结束，
                            // 这是客户端主动取消的确认，不是连接故障。
                            if cause.len() == 1
                                && matches!(cause[0], t3_protocol::Cause::Interrupt { .. })
                            {
                                return Some(ClientEvent::Cancelled { request_id });
                            }
                            format!("{cause:?}")
                        }
                    };
                    if !detail.is_empty() {
                        return Some(ClientEvent::State(RpcState::Failed(format!(
                            "{}: {detail}",
                            p.tag
                        ))));
                    }
                }
                None
            }
            FromServer::Defect { defect } => Some(ClientEvent::State(RpcState::Failed(format!(
                "defect: {defect}"
            )))),
            FromServer::ClientProtocolError { error, .. } => Some(ClientEvent::State(
                RpcState::Failed(format!("protocol error: {error}")),
            )),
            FromServer::Pong | FromServer::Request { .. } => None,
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

fn to_value<T: Serialize>(value: &T) -> Result<Value, ConnectionError> {
    serde_json::to_value(value).map_err(|e| ConnectionError::Protocol(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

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
