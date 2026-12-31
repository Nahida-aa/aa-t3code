//! t3code server 的 `effect/rpc` 线格式与 WS 分块规则。
//!
//! 依据 `docs/02-wire-protocol.md` 与 vendored effect `RpcMessage.ts` / `RpcSerialization.ts`。
//! 本 crate 只定义消息形状与编解码，不依赖 WebSocket 实现或 Rune。

#![forbid(unsafe_code)]

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// 大帧分块阈值（UTF-8 字节），来自 `socketFrameParts.ts`。
pub const SOCKET_FRAME_PART_BYTES: usize = 48 * 1024;
/// 非最后一段的前缀，JSON 不会以它开头。
pub const PART_PREFIX: char = '\u{001e}';
/// 客户端心跳间隔。
pub const PING_INTERVAL: std::time::Duration = std::time::Duration::from_secs(5);
/// 无帧容忍时间（liveness 超时）。
pub const PONG_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(15);
/// 强制协商的 orchestration 协议版本。
pub const ORCHESTRATION_PROTOCOL: u32 = 2;

/// 请求 id 可以是字符串或数字（effect `RequestId`）。
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(untagged)]
pub enum RequestId {
    Str(String),
    Num(u64),
}

impl From<u64> for RequestId {
    fn from(v: u64) -> Self {
        Self::Num(v)
    }
}

impl From<String> for RequestId {
    fn from(v: String) -> Self {
        Self::Str(v)
    }
}

/// 客户端 → server 的编码消息（`RpcMessage.FromClientEncoded`）。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "_tag", rename_all_fields = "camelCase")]
pub enum FromClient {
    Request {
        id: RequestId,
        tag: String,
        payload: Value,
        headers: Vec<(String, String)>,
        #[serde(skip_serializing_if = "Option::is_none")]
        is_notification: Option<bool>,
        #[serde(skip_serializing_if = "Option::is_none")]
        discard: Option<bool>,
        #[serde(skip_serializing_if = "Option::is_none")]
        trace_id: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        span_id: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        sampled: Option<bool>,
    },
    Ack {
        request_id: RequestId,
    },
    Interrupt {
        request_id: RequestId,
        #[serde(default)]
        interruptors: Vec<u64>,
    },
    Ping,
    Eof,
}

impl FromClient {
    /// 构造一个普通请求；`payload` 为 `Value::Null` 表示无输入。
    pub fn request(id: impl Into<RequestId>, tag: impl Into<String>, payload: Value) -> Self {
        Self::Request {
            id: id.into(),
            tag: tag.into(),
            payload,
            headers: Vec::new(),
            is_notification: None,
            discard: None,
            trace_id: None,
            span_id: None,
            sampled: None,
        }
    }

    pub fn ack(id: impl Into<RequestId>) -> Self {
        Self::Ack {
            request_id: id.into(),
        }
    }

    pub fn interrupt(id: impl Into<RequestId>) -> Self {
        Self::Interrupt {
            request_id: id.into(),
            interruptors: Vec::new(),
        }
    }
}

/// `ExitEncoded`：请求的终结状态。
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "_tag")]
pub enum Exit {
    Success { value: Value },
    Failure { cause: Vec<Cause> },
}

/// `Effect Cause` 的编码形式。
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "_tag")]
pub enum Cause {
    Fail {
        error: Value,
    },
    Die {
        defect: Value,
    },
    Interrupt {
        #[serde(default)]
        fiber_id: Option<u64>,
    },
}

/// server → 客户端的编码消息（`RpcMessage.FromServerEncoded`）。
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "_tag", rename_all_fields = "camelCase")]
pub enum FromServer {
    Chunk {
        request_id: RequestId,
        values: Vec<Value>,
    },
    Exit {
        request_id: RequestId,
        exit: Exit,
    },
    Defect {
        defect: Value,
    },
    Pong,
    ClientProtocolError {
        error: Value,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        request_ids: Option<Vec<RequestId>>,
    },
    // 双向通道，server 也可能推 Request
    Request {
        id: RequestId,
        tag: String,
        payload: Value,
        headers: Vec<(String, String)>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        is_notification: Option<bool>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        discard: Option<bool>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        trace_id: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        span_id: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        sampled: Option<bool>,
    },
}

/// 解析单个 WS 文本帧（可能是对象或数组 batch）。
pub fn decode_frame(frame: &str) -> Result<Vec<FromServer>, serde_json::Error> {
    let value: Value = serde_json::from_str(frame)?;
    if let Some(items) = value.as_array() {
        items.iter().cloned().map(serde_json::from_value).collect()
    } else {
        Ok(vec![serde_json::from_value(value)?])
    }
}

/// 编码客户端消息为 WS 文本帧。
pub fn encode_message(msg: &FromClient) -> Result<String, serde_json::Error> {
    serde_json::to_string(msg)
}

/// 按 UTF-8 字节把帧拆成不超过 `part_bytes` 的片段（不切在字符中间）。
/// 除最后一段外均加 `PART_PREFIX` 前缀。
pub fn split_frame(frame: &str, part_bytes: usize) -> Vec<String> {
    assert!(part_bytes > PART_PREFIX.len_utf8());
    if frame.len() <= part_bytes {
        return vec![frame.to_owned()];
    }
    let payload_limit = part_bytes - PART_PREFIX.len_utf8();
    let mut parts = Vec::new();
    let mut rest = frame;
    while rest.len() > part_bytes {
        let mut end = payload_limit;
        while !rest.is_char_boundary(end) {
            end -= 1;
        }
        parts.push(format!("{}{}", PART_PREFIX, &rest[..end]));
        rest = &rest[end..];
    }
    parts.push(rest.to_owned());
    parts
}

/// 分块重组器：收到带前缀的片段时累积，直到收到不带前缀的最终段。
#[derive(Default, Debug)]
pub struct FrameReassembler {
    buffer: String,
}

impl FrameReassembler {
    pub fn new() -> Self {
        Self::default()
    }

    /// 输入一个 WS message，返回完整的 JSON 帧（若有）。
    /// 分片期间每段都应注入 `{"_tag":"Pong"}` 作为存活帧，避免 liveness 超时。
    pub fn push(&mut self, message: &str) -> Option<String> {
        if let Some(rest) = message.strip_prefix(PART_PREFIX) {
            self.buffer.push_str(rest);
            None
        } else if self.buffer.is_empty() {
            Some(message.to_owned())
        } else {
            self.buffer.push_str(message);
            Some(std::mem::take(&mut self.buffer))
        }
    }
}

/// 从 WS URL 还原 HTTP base URL（`ws_url` 的逆变换），供 `displayUrl` 等展示使用。
pub fn http_base_url(ws: &str) -> String {
    let ws = ws.trim_end_matches('/');
    let path = ws.split('?').next().unwrap_or(ws);
    let path = path.strip_suffix("/ws").unwrap_or(path);
    path.strip_prefix("ws://")
        .map(|rest| format!("http://{rest}"))
        .or_else(|| {
            path.strip_prefix("wss://")
                .map(|rest| format!("https://{rest}"))
        })
        .unwrap_or_else(|| path.to_owned())
}

/// 构造 WS URL：`/ws?orchestrationProtocol=2[&frameParts=1][&ackWindow=N]`。
pub fn ws_url(base: &str, frame_parts: bool, ack_window: u8) -> String {
    let base = base.trim_end_matches('/');
    let base = base
        .strip_prefix("http://")
        .map(|rest| format!("ws://{rest}"))
        .or_else(|| {
            base.strip_prefix("https://")
                .map(|rest| format!("wss://{rest}"))
        })
        .unwrap_or_else(|| base.to_owned());
    let mut url = if base.ends_with("/ws") {
        base
    } else {
        format!("{base}/ws")
    };
    url.push_str(&format!("?orchestrationProtocol={ORCHESTRATION_PROTOCOL}"));
    if frame_parts {
        url.push_str("&frameParts=1");
    }
    let ack_window = ack_window.clamp(1, 4);
    if ack_window != 1 {
        url.push_str(&format!("&ackWindow={ack_window}"));
    }
    url
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn request_round_trip() {
        let msg = FromClient::request(1u64, "server.subscribeConfig", serde_json::json!({}));
        let json = encode_message(&msg).unwrap();
        assert!(json.contains("\"_tag\":\"Request\""));
        assert!(json.contains("\"tag\":\"server.subscribeConfig\""));
        let back: FromClient = serde_json::from_str(&json).unwrap();
        assert_eq!(back, msg);
    }

    #[test]
    fn interrupt_encoding_includes_interruptors() {
        // effect/rpc 的 InterruptEncoded 要求 interruptors 字段，缺失会被 server 当 defect。
        let json = encode_message(&FromClient::interrupt(3u64)).unwrap();
        assert_eq!(
            json,
            r#"{"_tag":"Interrupt","requestId":3,"interruptors":[]}"#
        );
    }

    #[test]
    fn exit_success_and_failure() {
        let ok: FromServer = serde_json::from_str(
            r#"{"_tag":"Exit","requestId":3,"exit":{"_tag":"Success","value":{"ok":true}}}"#,
        )
        .unwrap();
        match ok {
            FromServer::Exit {
                request_id: RequestId::Num(3),
                exit: Exit::Success { value },
            } => {
                assert_eq!(value, serde_json::json!({"ok": true}));
            }
            other => panic!("unexpected: {other:?}"),
        }
        let fail: FromServer = serde_json::from_str(
            r#"{"_tag":"Exit","requestId":"a","exit":{"_tag":"Failure","cause":[{"_tag":"Fail","error":{"_tag":"InvalidHeaders"}}]}}"#,
        )
        .unwrap();
        assert!(matches!(
            fail,
            FromServer::Exit {
                exit: Exit::Failure { .. },
                ..
            }
        ));
    }

    #[test]
    fn chunk_batch_decode() {
        let msgs = decode_frame(
            r#"[{"_tag":"Chunk","requestId":1,"values":[{"_tag":"snapshot"}]},{"_tag":"Pong"}]"#,
        )
        .unwrap();
        assert_eq!(msgs.len(), 2);
    }

    #[test]
    fn frame_split_and_reassemble_utf8() {
        let frame = format!("{}{}{}", "a".repeat(100), "中".repeat(60), "b".repeat(100));
        let parts = split_frame(&frame, 64);
        assert!(parts.len() > 1);
        assert!(
            parts[..parts.len() - 1]
                .iter()
                .all(|p| p.starts_with(PART_PREFIX))
        );
        let mut re = FrameReassembler::new();
        let mut rebuilt = String::new();
        for p in parts {
            if let Some(full) = re.push(&p) {
                rebuilt = full;
            }
        }
        assert_eq!(rebuilt, frame);
    }

    #[test]
    fn ws_url_shapes() {
        assert_eq!(
            ws_url("http://127.0.0.1:9090", false, 1),
            "ws://127.0.0.1:9090/ws?orchestrationProtocol=2"
        );
        assert_eq!(
            ws_url("https://example.com", false, 1),
            "wss://example.com/ws?orchestrationProtocol=2"
        );
        assert_eq!(
            ws_url("ws://host/ws", true, 4),
            "ws://host/ws?orchestrationProtocol=2&frameParts=1&ackWindow=4"
        );
    }

    #[test]
    fn http_base_url_inverts_ws_url() {
        for base in ["http://127.0.0.1:13773", "https://example.com"] {
            let ws = ws_url(base, false, 1);
            assert_eq!(http_base_url(&ws), base);
        }
        assert_eq!(
            http_base_url("ws://127.0.0.1:13773/ws?orchestrationProtocol=2"),
            "http://127.0.0.1:13773"
        );
        assert_eq!(http_base_url("wss://example.com/ws"), "https://example.com");
        assert_eq!(
            http_base_url("http://127.0.0.1:13773"),
            "http://127.0.0.1:13773"
        );
    }
}
