//! WebSocket `effect/rpc` 会话与最小订阅状态机。
//!
//! 第一版只做启动闭环：`server.subscribeConfig` → `orchestration.subscribeShell`，
//! 请求以 `Chunk` 流返回；重连监管与 `(sequence, eventLogId)` 游标持久化在后续接入。

use std::collections::HashMap;
use std::time::Instant;

use serde_json::Value;
use tungstenite::http::Uri as Url;
use tungstenite::stream::MaybeTlsStream;
use tungstenite::{Message, WebSocket};

use t3_contracts::{ConfigStreamEvent, ShellStreamItem};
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
    Raw { tag: String, value: Value },
}

/// 一个正在进行的 RPC 请求（一元或订阅流）。
#[derive(Debug)]
struct Pending {
    tag: String,
}

/// 同步 WebSocket RPC 客户端。
pub struct Connection {
    ws: WebSocket<MaybeTlsStream<std::net::TcpStream>>,
    next_id: u64,
    pending: HashMap<RequestId, Pending>,
    reassembler: FrameReassembler,
    last_frame: Instant,
    config_ready: bool,
    shell_started: bool,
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
            shell_started: false,
        })
    }

    /// 连接后立刻发起 `server.subscribeConfig` 与 `orchestration.subscribeShell`。
    pub fn start_subscriptions(&mut self) -> Result<(), ConnectionError> {
        self.request("server.subscribeConfig", Value::Null)?;
        self.request("orchestration.subscribeShell", Value::Null)?;
        Ok(())
    }

    /// 发一个 RPC；`streaming == true` 时 `Chunk` 会持续到达直到 `Exit`。
    pub fn request(&mut self, tag: &str, payload: Value) -> Result<RequestId, ConnectionError> {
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
        loop {
            if self.last_frame.elapsed() >= t3_protocol::PING_INTERVAL {
                let ping = encode_message(&FromClient::Ping)
                    .map_err(|e| ConnectionError::Protocol(e.to_string()))?;
                self.send_text(&ping)?;
                self.last_frame = Instant::now();
            }

            let msg = self
                .ws
                .read()
                .map_err(|e| ConnectionError::Io(e.to_string()))?;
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
                let tag = self.pending.get(&request_id)?.tag.clone();
                for value in values {
                    match tag.as_str() {
                        "server.subscribeConfig" => {
                            if let Ok(event) =
                                serde_json::from_value::<ConfigStreamEvent>(value.clone())
                            {
                                if matches!(event, ConfigStreamEvent::Snapshot { .. }) {
                                    self.config_ready = true;
                                    if !self.shell_started {
                                        self.shell_started = true;
                                    }
                                }
                                return Some(ClientEvent::Config(event));
                            }
                        }
                        "orchestration.subscribeShell" => {
                            if let Ok(event) =
                                serde_json::from_value::<ShellStreamItem>(value.clone())
                            {
                                return Some(ClientEvent::Shell(event));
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
                    let detail = match exit {
                        t3_protocol::Exit::Success { .. } => String::new(),
                        t3_protocol::Exit::Failure { cause } => format!("{cause:?}"),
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

    pub fn shell_started(&self) -> bool {
        self.shell_started
    }
}
