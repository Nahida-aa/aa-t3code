//! 终端会话状态机（`packages/client-runtime/src/state/terminal.ts` 的 Rust 对应）。
//!
//! 服务端持有 PTY；这里消费 `terminal.attach` / `terminal.observe` 流与元数据订阅，
//! 把原始输出字节喂给 `t3_terminal::VtCore` 并维护增量游标。纯 Rust，不依赖 Rune。

#![forbid(unsafe_code)]

use std::collections::HashMap;

use serde_json::{Value, to_value};
use t3_contracts::terminal::{
    DEFAULT_MAX_TERMINAL_BUFFER_BYTES, DEFAULT_TERMINAL_ID, TerminalAttachInput,
    TerminalAttachStreamEvent, TerminalCloseInput, TerminalMetadataStreamEvent,
    TerminalObserveInput, TerminalOpenInput, TerminalResizeInput, TerminalSessionSnapshot,
    TerminalSessionStatus, TerminalSummary, TerminalWriteInput, WS_SUBSCRIBE_TERMINAL_METADATA,
    WS_TERMINAL_ATTACH, WS_TERMINAL_CLEAR, WS_TERMINAL_CLOSE, WS_TERMINAL_OBSERVE,
    WS_TERMINAL_OPEN, WS_TERMINAL_RESIZE, WS_TERMINAL_WRITE, chunk_terminal_write,
    terminal_write_phase,
};
use t3_terminal::TerminalSnapshot;

/// 单个终端的会话状态与 VT 网格。
pub struct TerminalSessionState {
    pub key: (String, String),
    pub snapshot: Option<TerminalSessionSnapshot>,
    pub status: TerminalSessionStatus,
    pub sequence: u64,
    pub session_generation: Option<String>,
    pub title: String,
    pub label: String,
    pub vt: Option<t3_terminal::VtCore>,
    pub frame: Option<TerminalSnapshot>,
    pub error: Option<String>,
}

impl TerminalSessionState {
    pub fn new(thread_id: &str, terminal_id: &str, cols: u16, rows: u16) -> Self {
        let vt = t3_terminal::VtCore::new(cols, rows, t3_terminal::DEFAULT_SCROLLBACK_LINES).ok();
        Self {
            key: (thread_id.to_owned(), terminal_id.to_owned()),
            snapshot: None,
            status: TerminalSessionStatus::Starting,
            sequence: 0,
            session_generation: None,
            title: String::new(),
            label: String::new(),
            vt,
            frame: None,
            error: None,
        }
    }

    /// 消费 attach/observe 流事件；返回是否产生了新的可渲染帧。
    pub fn apply(&mut self, event: TerminalAttachStreamEvent) -> bool {
        match event {
            TerminalAttachStreamEvent::Snapshot { snapshot } => {
                self.apply_snapshot(snapshot);
                true
            }
            TerminalAttachStreamEvent::Output { data, sequence, .. } => {
                self.advance_sequence(sequence);
                if let Some(vt) = self.vt.as_mut() {
                    vt.feed(data.as_bytes());
                }
                self.refresh_frame();
                true
            }
            TerminalAttachStreamEvent::Exited {
                exit_code,
                exit_signal,
                ..
            } => {
                self.status = TerminalSessionStatus::Exited;
                if let Some(s) = self.snapshot.as_mut() {
                    s.exit_code = exit_code;
                    s.exit_signal = exit_signal;
                    s.status = TerminalSessionStatus::Exited;
                }
                false
            }
            TerminalAttachStreamEvent::Closed { .. } => {
                self.status = TerminalSessionStatus::Exited;
                false
            }
            TerminalAttachStreamEvent::Error { message, .. } => {
                self.status = TerminalSessionStatus::Error;
                self.error = Some(message);
                false
            }
            TerminalAttachStreamEvent::Cleared { .. } => {
                if let Some(vt) = self.vt.as_mut() {
                    vt.reset();
                }
                self.refresh_frame();
                true
            }
            TerminalAttachStreamEvent::Restarted { snapshot, .. } => {
                self.apply_snapshot(snapshot);
                true
            }
            TerminalAttachStreamEvent::Activity {
                label, cols, rows, ..
            } => {
                self.label = label;
                if let (Some(cols), Some(rows)) = (cols, rows)
                    && let Some(vt) = self.vt.as_mut()
                {
                    let _ = vt.resize(cols, rows, 0, 0);
                }
                self.refresh_frame()
            }
            TerminalAttachStreamEvent::Other => false,
        }
    }

    fn advance_sequence(&mut self, sequence: Option<u64>) {
        if let Some(seq) = sequence {
            self.sequence = self.sequence.max(seq);
        }
    }

    fn apply_snapshot(&mut self, snapshot: TerminalSessionSnapshot) {
        self.advance_sequence(snapshot.sequence);
        self.status = snapshot.status.clone();
        self.session_generation = snapshot.session_generation.clone();
        self.label = snapshot.label.clone();
        self.error = snapshot.error.clone();
        if !snapshot.incremental.unwrap_or(false) {
            if let (Some(cols), Some(rows)) = (snapshot.cols, snapshot.rows)
                && let Some(vt) = self.vt.as_mut()
            {
                let _ = vt.resize(cols, rows, 0, 0);
            }
            if let Some(vt) = self.vt.as_mut() {
                vt.reset();
                vt.feed(snapshot.history.as_bytes());
            }
        } else if let Some(vt) = self.vt.as_mut() {
            vt.feed(snapshot.history.as_bytes());
        }
        self.snapshot = Some(snapshot);
        self.refresh_frame();
    }

    fn refresh_frame(&mut self) -> bool {
        if let Some(vt) = self.vt.as_mut() {
            self.frame = Some(vt.snapshot());
            self.title = self
                .frame
                .as_ref()
                .map_or_else(String::new, |f| f.title.clone());
            true
        } else {
            false
        }
    }
}

/// 全部终端会话与元数据摘要的纯状态机。
#[derive(Default)]
pub struct TerminalState {
    sessions: HashMap<(String, String), TerminalSessionState>,
    summaries: HashMap<(String, String), TerminalSummary>,
}

impl TerminalState {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn session(&self, thread_id: &str, terminal_id: &str) -> Option<&TerminalSessionState> {
        self.sessions
            .get(&(thread_id.to_owned(), terminal_id.to_owned()))
    }

    /// 缓存中是否存在可恢复的会话（已有快照且未处于错误态）。
    pub fn has_resumable_session(&self) -> bool {
        self.sessions.values().any(|s| {
            s.snapshot.is_some()
                && !matches!(s.status, TerminalSessionStatus::Error)
                && !matches!(s.status, TerminalSessionStatus::Exited)
        })
    }

    pub fn session_mut(
        &mut self,
        thread_id: &str,
        terminal_id: &str,
        cols: u16,
        rows: u16,
    ) -> &mut TerminalSessionState {
        self.sessions
            .entry((thread_id.to_owned(), terminal_id.to_owned()))
            .or_insert_with(|| TerminalSessionState::new(thread_id, terminal_id, cols, rows))
    }

    pub fn remove(&mut self, thread_id: &str, terminal_id: &str) {
        let key = (thread_id.to_owned(), terminal_id.to_owned());
        self.sessions.remove(&key);
        self.summaries.remove(&key);
    }

    pub fn summaries(&self) -> impl Iterator<Item = &TerminalSummary> {
        self.summaries.values()
    }

    /// 消费流事件；返回 `(thread_id, terminal_id, 是否有新帧)`。
    pub fn apply_attach_event(
        &mut self,
        event: TerminalAttachStreamEvent,
        cols: u16,
        rows: u16,
    ) -> Option<(String, String, bool)> {
        let (thread_id, terminal_id) = match &event {
            TerminalAttachStreamEvent::Snapshot { snapshot } => {
                (snapshot.thread_id.clone(), snapshot.terminal_id.clone())
            }
            TerminalAttachStreamEvent::Output {
                thread_id,
                terminal_id,
                ..
            }
            | TerminalAttachStreamEvent::Exited {
                thread_id,
                terminal_id,
                ..
            }
            | TerminalAttachStreamEvent::Closed {
                thread_id,
                terminal_id,
                ..
            }
            | TerminalAttachStreamEvent::Error {
                thread_id,
                terminal_id,
                ..
            }
            | TerminalAttachStreamEvent::Cleared {
                thread_id,
                terminal_id,
                ..
            }
            | TerminalAttachStreamEvent::Restarted {
                thread_id,
                terminal_id,
                ..
            }
            | TerminalAttachStreamEvent::Activity {
                thread_id,
                terminal_id,
                ..
            } => (thread_id.clone(), terminal_id.clone()),
            TerminalAttachStreamEvent::Other => return None,
        };
        let changed = self
            .session_mut(&thread_id, &terminal_id, cols, rows)
            .apply(event);
        Some((thread_id, terminal_id, changed))
    }

    pub fn apply_metadata(&mut self, event: TerminalMetadataStreamEvent) -> bool {
        match event {
            TerminalMetadataStreamEvent::Snapshot { terminals, .. } => {
                self.summaries.clear();
                for summary in terminals {
                    self.summaries.insert(
                        (summary.thread_id.clone(), summary.terminal_id.clone()),
                        summary,
                    );
                }
                true
            }
            TerminalMetadataStreamEvent::Upsert { terminal } => {
                self.summaries.insert(
                    (terminal.thread_id.clone(), terminal.terminal_id.clone()),
                    terminal,
                );
                true
            }
            TerminalMetadataStreamEvent::Remove {
                thread_id,
                terminal_id,
            } => {
                self.summaries.remove(&(thread_id, terminal_id));
                true
            }
            TerminalMetadataStreamEvent::Other => false,
        }
    }
}

/// RPC payload 构造器（对齐 `packages/contracts/src/terminal.ts`）。
pub fn open_payload(input: &TerminalOpenInput) -> Result<Value, String> {
    to_value(input).map_err(|e| e.to_string())
}

pub fn observe_payload(input: &TerminalObserveInput) -> Result<Value, String> {
    to_value(input).map_err(|e| e.to_string())
}

pub fn attach_payload(input: &TerminalAttachInput) -> Result<Value, String> {
    to_value(input).map_err(|e| e.to_string())
}

pub fn resize_payload(input: &TerminalResizeInput) -> Result<Value, String> {
    to_value(input).map_err(|e| e.to_string())
}

pub fn close_payload(input: &TerminalCloseInput) -> Result<Value, String> {
    to_value(input).map_err(|e| e.to_string())
}

/// 把一次写入切成符合 `TERMINAL_WRITE_MAX_LENGTH` 的 payload 列表，附括号粘贴阶段。
pub fn write_payloads(
    thread_id: &str,
    terminal_id: &str,
    text: &str,
    bracketed: bool,
) -> Result<Vec<Value>, String> {
    let body = if bracketed {
        format!(
            "{}{}{}",
            t3_contracts::terminal::TERMINAL_BRACKETED_PASTE_START,
            text,
            t3_contracts::terminal::TERMINAL_BRACKETED_PASTE_END
        )
    } else {
        text.to_owned()
    };
    let chunks = chunk_terminal_write(&body);
    let count = chunks.len();
    chunks
        .into_iter()
        .enumerate()
        .map(|(i, data)| {
            to_value(TerminalWriteInput {
                thread_id: thread_id.to_owned(),
                terminal_id: terminal_id.to_owned(),
                data,
                bracketed_paste: bracketed
                    .then(|| terminal_write_phase(i, count).unwrap_or("start").to_owned()),
                plain_write: (!bracketed)
                    .then(|| terminal_write_phase(i, count).unwrap_or("start").to_owned()),
                binary: None,
                reply: None,
                expected_pid: None,
            })
            .map_err(|e| e.to_string())
        })
        .collect()
}

pub const RPC_TAGS: [&str; 8] = [
    WS_TERMINAL_OPEN,
    WS_TERMINAL_ATTACH,
    WS_TERMINAL_OBSERVE,
    WS_TERMINAL_WRITE,
    WS_TERMINAL_RESIZE,
    WS_TERMINAL_CLEAR,
    WS_TERMINAL_CLOSE,
    WS_SUBSCRIBE_TERMINAL_METADATA,
];

pub fn default_terminal_id() -> String {
    DEFAULT_TERMINAL_ID.to_owned()
}

pub fn default_max_history_bytes() -> u64 {
    DEFAULT_MAX_TERMINAL_BUFFER_BYTES as u64
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn attach_stream_updates_vt_frame_and_cursor() {
        let mut state = TerminalState::new();
        let snap: TerminalAttachStreamEvent = serde_json::from_value(json!({
            "type": "snapshot",
            "snapshot": {
                "threadId": "t1", "terminalId": "term-1", "cwd": "/home/aa",
                "worktreePath": null, "status": "running", "pid": 42,
                "history": "hello\r\n", "exitCode": null, "exitSignal": null,
                "label": "zsh", "updatedAt": "2027-01-01T00:00:00Z",
                "sequence": 3, "cols": 20, "rows": 5
            }
        }))
        .unwrap();
        let (thread, id, changed) = state.apply_attach_event(snap, 20, 5).unwrap();
        assert!(changed);
        assert_eq!((thread.as_str(), id.as_str()), ("t1", "term-1"));
        let session = state.session("t1", "term-1").unwrap();
        assert_eq!(session.sequence, 3);
        assert_eq!(session.status, TerminalSessionStatus::Running);
        let text: String = session.frame.as_ref().unwrap().cells[0]
            .cells
            .iter()
            .map(|c| c.grapheme.as_str())
            .collect();
        assert!(text.starts_with("hello"));

        let output: TerminalAttachStreamEvent = serde_json::from_value(json!({
            "type": "output", "threadId": "t1", "terminalId": "term-1",
            "sequence": 4, "data": "world"
        }))
        .unwrap();
        assert!(state.apply_attach_event(output, 20, 5).unwrap().2);
        assert_eq!(state.session("t1", "term-1").unwrap().sequence, 4);
    }

    #[test]
    fn metadata_events_manage_summaries() {
        let mut state = TerminalState::new();
        let snap: TerminalMetadataStreamEvent = serde_json::from_value(json!({
            "type": "snapshot",
            "terminals": [{
                "threadId": "t1", "terminalId": "term-1", "cwd": "/home/aa",
                "worktreePath": null, "status": "running", "pid": 42,
                "exitCode": null, "exitSignal": null, "hasRunningSubprocess": true,
                "label": "zsh", "updatedAt": "2027-01-01T00:00:00Z"
            }]
        }))
        .unwrap();
        assert!(state.apply_metadata(snap));
        assert_eq!(state.summaries().count(), 1);
        let remove: TerminalMetadataStreamEvent = serde_json::from_value(json!({
            "type": "remove", "threadId": "t1", "terminalId": "term-1"
        }))
        .unwrap();
        assert!(state.apply_metadata(remove));
        assert_eq!(state.summaries().count(), 0);
    }

    #[test]
    fn write_payloads_split_and_bracket() {
        let payloads = write_payloads("t1", "term-1", "abc", true).unwrap();
        assert_eq!(payloads.len(), 1);
        assert_eq!(payloads[0]["data"], "\x1b[200~abc\x1b[201~");
        assert_eq!(payloads[0]["bracketedPaste"], "start");
        let payloads = write_payloads("t1", "term-1", "abc", false).unwrap();
        assert_eq!(payloads[0]["plainWrite"], "start");
        assert_eq!(RPC_TAGS.len(), 8);
    }
}
