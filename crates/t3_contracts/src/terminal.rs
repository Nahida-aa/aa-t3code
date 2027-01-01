//! `packages/contracts/src/terminal.ts` 的 Rust 契约子集。
//!
//! 仅声明客户端消费的字段；未知字段忽略以兼容 server 演进。
//! 解析器状态机与写分块纯逻辑对齐上游，供截断快照安全重放。

#![forbid(unsafe_code)]

use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const DEFAULT_TERMINAL_ID: &str = "term-1";
pub const DEFAULT_MAX_TERMINAL_BUFFER_BYTES: usize = 512 * 1024;
/// Longest `data` one `terminal.write` carries, in UTF-16 code units.
pub const TERMINAL_WRITE_MAX_LENGTH: usize = 65_536;
pub const TERMINAL_BRACKETED_PASTE_START: &str = "\x1b[200~";
pub const TERMINAL_BRACKETED_PASTE_END: &str = "\x1b[201~";

pub const TERMINAL_SEQUENCE_GROUND: i64 = 0;
const SEQUENCE_ESCAPE: i64 = 1;
const SEQUENCE_ESCAPE_INTERMEDIATE: i64 = 2;
const SEQUENCE_CSI: i64 = 3;
const SEQUENCE_DCS: i64 = 4;
const SEQUENCE_SOS_PM_APC: i64 = 5;
const SEQUENCE_OSC: i64 = 6;

pub const WS_TERMINAL_OPEN: &str = "terminal.open";
pub const WS_TERMINAL_ATTACH: &str = "terminal.attach";
pub const WS_TERMINAL_OBSERVE: &str = "terminal.observe";
pub const WS_TERMINAL_WRITE: &str = "terminal.write";
pub const WS_TERMINAL_RESIZE: &str = "terminal.resize";
pub const WS_TERMINAL_CLEAR: &str = "terminal.clear";
pub const WS_TERMINAL_CLOSE: &str = "terminal.close";
pub const WS_SUBSCRIBE_TERMINAL_METADATA: &str = "subscribeTerminalMetadata";

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TerminalOpenInput {
    pub thread_id: String,
    pub terminal_id: String,
    pub cwd: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub worktree_path: Option<Option<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cols: Option<u16>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rows: Option<u16>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub env: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub provider_instance_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stop_on_settle: Option<bool>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TerminalObserveInput {
    pub thread_id: String,
    pub terminal_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub supports_snapshot_sequence_state: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_history_bytes: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub after_sequence: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub session_generation: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TerminalAttachInput {
    pub thread_id: String,
    pub terminal_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub supports_snapshot_sequence_state: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_history_bytes: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub after_sequence: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub session_generation: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cwd: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub worktree_path: Option<Option<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cols: Option<u16>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rows: Option<u16>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub env: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub provider_instance_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stop_on_settle: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub restart_if_not_running: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub resume: Option<bool>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TerminalWriteInput {
    pub thread_id: String,
    pub terminal_id: String,
    pub data: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bracketed_paste: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub plain_write: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub binary: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reply: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expected_pid: Option<i64>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TerminalResizeInput {
    pub thread_id: String,
    pub terminal_id: String,
    pub cols: u16,
    pub rows: u16,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TerminalSessionInput {
    pub thread_id: String,
    pub terminal_id: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TerminalCloseInput {
    pub thread_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub terminal_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub delete_history: Option<bool>,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum TerminalSessionStatus {
    #[default]
    Starting,
    Running,
    Exited,
    Error,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TerminalSessionSnapshot {
    pub thread_id: String,
    pub terminal_id: String,
    pub cwd: String,
    pub worktree_path: Option<String>,
    pub status: TerminalSessionStatus,
    pub pid: Option<i64>,
    #[serde(default)]
    pub supports_conditional_writes: Option<bool>,
    #[serde(default)]
    pub history: String,
    /// Parser state of an unfinished prefix omitted after the replayable history.
    #[serde(default)]
    pub history_sequence_state: Option<i64>,
    pub exit_code: Option<i64>,
    pub exit_signal: Option<i64>,
    #[serde(default)]
    pub label: String,
    pub updated_at: String,
    #[serde(default)]
    pub sequence: Option<u64>,
    #[serde(default)]
    pub session_generation: Option<String>,
    #[serde(default)]
    pub incremental: Option<bool>,
    #[serde(default)]
    pub cols: Option<u16>,
    #[serde(default)]
    pub rows: Option<u16>,
    #[serde(default)]
    pub error: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TerminalSummary {
    pub thread_id: String,
    pub terminal_id: String,
    pub cwd: String,
    pub worktree_path: Option<String>,
    pub status: TerminalSessionStatus,
    pub pid: Option<i64>,
    pub exit_code: Option<i64>,
    pub exit_signal: Option<i64>,
    pub has_running_subprocess: bool,
    pub label: String,
    pub updated_at: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum TerminalMetadataStreamEvent {
    Snapshot {
        #[serde(default)]
        terminals: Vec<TerminalSummary>,
        #[serde(default)]
        manager_id: Option<String>,
    },
    Upsert {
        terminal: TerminalSummary,
    },
    Remove {
        thread_id: String,
        terminal_id: String,
    },
    #[serde(other)]
    Other,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum TerminalEvent {
    Started {
        thread_id: String,
        terminal_id: String,
        #[serde(default)]
        sequence: Option<u64>,
        snapshot: TerminalSessionSnapshot,
    },
    Output {
        thread_id: String,
        terminal_id: String,
        #[serde(default)]
        sequence: Option<u64>,
        data: String,
    },
    Exited {
        thread_id: String,
        terminal_id: String,
        #[serde(default)]
        sequence: Option<u64>,
        exit_code: Option<i64>,
        exit_signal: Option<i64>,
    },
    Closed {
        thread_id: String,
        terminal_id: String,
        #[serde(default)]
        sequence: Option<u64>,
    },
    Error {
        thread_id: String,
        terminal_id: String,
        #[serde(default)]
        sequence: Option<u64>,
        message: String,
    },
    Cleared {
        thread_id: String,
        terminal_id: String,
        #[serde(default)]
        sequence: Option<u64>,
        pending_control_sequence: Option<String>,
    },
    Restarted {
        thread_id: String,
        terminal_id: String,
        #[serde(default)]
        sequence: Option<u64>,
        snapshot: TerminalSessionSnapshot,
    },
    Activity {
        thread_id: String,
        terminal_id: String,
        #[serde(default)]
        sequence: Option<u64>,
        has_running_subprocess: bool,
        label: String,
        #[serde(default)]
        cols: Option<u16>,
        #[serde(default)]
        rows: Option<u16>,
    },
    #[serde(other)]
    Other,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum TerminalAttachStreamEvent {
    Snapshot {
        snapshot: TerminalSessionSnapshot,
    },
    Output {
        thread_id: String,
        terminal_id: String,
        #[serde(default)]
        sequence: Option<u64>,
        data: String,
    },
    Exited {
        thread_id: String,
        terminal_id: String,
        #[serde(default)]
        sequence: Option<u64>,
        exit_code: Option<i64>,
        exit_signal: Option<i64>,
    },
    Closed {
        thread_id: String,
        terminal_id: String,
        #[serde(default)]
        sequence: Option<u64>,
    },
    Error {
        thread_id: String,
        terminal_id: String,
        #[serde(default)]
        sequence: Option<u64>,
        message: String,
    },
    Cleared {
        thread_id: String,
        terminal_id: String,
        #[serde(default)]
        sequence: Option<u64>,
        pending_control_sequence: Option<String>,
    },
    Restarted {
        thread_id: String,
        terminal_id: String,
        #[serde(default)]
        sequence: Option<u64>,
        snapshot: TerminalSessionSnapshot,
    },
    Activity {
        thread_id: String,
        terminal_id: String,
        #[serde(default)]
        sequence: Option<u64>,
        has_running_subprocess: bool,
        label: String,
        #[serde(default)]
        cols: Option<u16>,
        #[serde(default)]
        rows: Option<u16>,
    },
    #[serde(other)]
    Other,
}

/// libghostty-vt 解析器在消费 `text[start..end]` 后的状态（对齐 `terminalSequenceStateAfter`）。
pub fn terminal_sequence_state_after(state: i64, text: &str, start: usize, end: usize) -> i64 {
    if end <= start {
        return state;
    }
    let units: Vec<u16> = text.encode_utf16().collect();
    let start = start.min(units.len());
    let end = end.min(units.len());
    if end <= start {
        return state;
    }
    if let Some(escape) = units[start..end].iter().rposition(|&u| u == 0x1b) {
        let esc_at = start + escape;
        return advance_state(SEQUENCE_ESCAPE, &units[esc_at + 1..end]);
    }
    if state == TERMINAL_SEQUENCE_GROUND {
        return state;
    }
    advance_state(state, &units[start..end])
}

/// 返回 `text` 中解析器首次回到 ground 的 UTF-16 单元下标。
pub fn terminal_sequence_end(state: i64, text: &str) -> usize {
    if state == TERMINAL_SEQUENCE_GROUND {
        return 0;
    }
    let units: Vec<u16> = text.encode_utf16().collect();
    let mut state = state;
    for (idx, &unit) in units.iter().enumerate() {
        state = next_terminal_sequence_state(state, unit, &mut |_, _| {});
        if state == TERMINAL_SEQUENCE_GROUND {
            return idx + 1;
        }
    }
    units.len()
}

fn advance_state(mut state: i64, units: &[u16]) -> i64 {
    for &unit in units {
        if state == TERMINAL_SEQUENCE_GROUND {
            break;
        }
        state = next_terminal_sequence_state(state, unit, &mut |_, _| {});
    }
    state
}

fn next_terminal_sequence_state(
    state: i64,
    unit: u16,
    on_c1_return_to_ground: &mut impl FnMut(u32, u32),
) -> i64 {
    if unit == 0x1b {
        return SEQUENCE_ESCAPE;
    }
    if state == TERMINAL_SEQUENCE_GROUND || unit == 0x18 || unit == 0x1a {
        return TERMINAL_SEQUENCE_GROUND;
    }
    let mut mode = state & 7;
    if unit < 0x80 {
        return match mode {
            SEQUENCE_ESCAPE => {
                if unit < 0x20 || unit == 0x7f {
                    mode
                } else if unit < 0x30 {
                    SEQUENCE_ESCAPE_INTERMEDIATE
                } else if unit == 0x5b {
                    SEQUENCE_CSI
                } else if unit == 0x5d {
                    SEQUENCE_OSC
                } else if unit == 0x50 {
                    SEQUENCE_DCS
                } else if unit == 0x58 || unit == 0x5e || unit == 0x5f {
                    SEQUENCE_SOS_PM_APC
                } else {
                    TERMINAL_SEQUENCE_GROUND
                }
            }
            SEQUENCE_ESCAPE_INTERMEDIATE => {
                if unit >= 0x30 && unit != 0x7f {
                    TERMINAL_SEQUENCE_GROUND
                } else {
                    mode
                }
            }
            SEQUENCE_CSI => {
                if unit >= 0x40 && unit != 0x7f {
                    TERMINAL_SEQUENCE_GROUND
                } else {
                    mode
                }
            }
            SEQUENCE_OSC => {
                if unit == 0x07 {
                    TERMINAL_SEQUENCE_GROUND
                } else {
                    mode
                }
            }
            _ => mode,
        };
    }
    if mode == SEQUENCE_OSC {
        return mode;
    }
    if (0xd800..=0xdbff).contains(&unit) {
        return mode | ((unit as i64) << 3);
    }
    let mut code_point = unit as u32;
    if (0xdc00..=0xdfff).contains(&unit) {
        if state < 8 {
            return mode;
        }
        code_point = 0x10000 + ((((state >> 3) - 0xd800) as u32) << 10) + (unit as u32 - 0xdc00);
    }
    let shift_max = if code_point > 0xffff {
        12
    } else if code_point > 0x7ff {
        6
    } else {
        0
    };
    let mut shift = shift_max;
    loop {
        let byte = 0x80 | ((code_point >> shift) & 0x3f);
        if byte >= 0xa0 {
            // continue
        } else if byte == 0x9d {
            return SEQUENCE_OSC;
        } else if byte == 0x90 {
            mode = SEQUENCE_DCS;
        } else if byte == 0x9b {
            mode = SEQUENCE_CSI;
        } else if byte == 0x98 || byte >= 0x9e {
            mode = SEQUENCE_SOS_PM_APC;
        } else {
            on_c1_return_to_ground(byte, (shift / 6) as u32);
            return TERMINAL_SEQUENCE_GROUND;
        }
        if shift == 0 {
            break;
        }
        shift -= 6;
    }
    mode
}

/// 把 `data` 切成不超过 `TERMINAL_WRITE_MAX_LENGTH` 的 UTF-16 块，绝不拆开代理对。
pub fn chunk_terminal_write(data: &str) -> Vec<String> {
    let units: Vec<u16> = data.encode_utf16().collect();
    let mut chunks = Vec::new();
    let mut start = 0;
    while start < units.len() {
        let mut end = (start + TERMINAL_WRITE_MAX_LENGTH).min(units.len());
        if end < units.len() && (0xd800..=0xdbff).contains(&units[end - 1]) {
            end -= 1;
        }
        chunks.push(String::from_utf16_lossy(&units[start..end]));
        start = end;
    }
    chunks
}

/// 多块写的 `bracketedPaste` / `plainWrite` 阶段标签。
pub fn terminal_write_phase(index: usize, count: usize) -> Option<&'static str> {
    if count <= 1 {
        return None;
    }
    if index == 0 {
        Some("start")
    } else if index == count - 1 {
        Some("end")
    } else {
        Some("continue")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chunk_write_never_splits_surrogate_pair() {
        let mut s = "a".repeat(TERMINAL_WRITE_MAX_LENGTH - 1);
        s.push('\u{1f600}'); // surrogate pair straddling the boundary
        s.push('b');
        let chunks = chunk_terminal_write(&s);
        assert_eq!(chunks.len(), 2);
        assert_eq!(
            chunks[0].encode_utf16().count(),
            TERMINAL_WRITE_MAX_LENGTH - 1
        );
        assert!(chunks[1].contains('\u{1f600}'));
        assert_eq!(chunks.concat(), s);
        assert_eq!(terminal_write_phase(0, 2), Some("start"));
        assert_eq!(terminal_write_phase(1, 2), Some("end"));
        assert_eq!(terminal_write_phase(0, 1), None);
    }

    #[test]
    fn sequence_state_tracks_escape_and_osc() {
        assert_eq!(
            terminal_sequence_state_after(0, "\x1b[31m", 0, 5),
            TERMINAL_SEQUENCE_GROUND
        );
        assert_eq!(
            terminal_sequence_state_after(0, "\x1b[31", 0, 4),
            SEQUENCE_CSI
        );
        assert_eq!(
            terminal_sequence_state_after(0, "\x1b]0;title\x07", 0, 10),
            TERMINAL_SEQUENCE_GROUND
        );
        assert_eq!(
            terminal_sequence_state_after(0, "\x1b]0;title", 0, 9),
            SEQUENCE_OSC
        );
        assert_eq!(terminal_sequence_end(SEQUENCE_CSI, "31mok"), 3);
        assert_eq!(terminal_sequence_end(TERMINAL_SEQUENCE_GROUND, "abc"), 0);
    }

    #[test]
    fn attach_stream_event_parses() {
        let event: TerminalAttachStreamEvent = serde_json::from_value(serde_json::json!({
            "type": "snapshot",
            "snapshot": {
                "threadId": "t1", "terminalId": "term-1", "cwd": "/home/aa",
                "worktreePath": null, "status": "running", "pid": 123,
                "history": "hello", "exitCode": null, "exitSignal": null,
                "label": "zsh", "updatedAt": "2027-01-01T00:00:00Z",
                "sequence": 5, "sessionGeneration": "g1"
            }
        }))
        .unwrap();
        match event {
            TerminalAttachStreamEvent::Snapshot { snapshot } => {
                assert_eq!(snapshot.history, "hello");
                assert_eq!(snapshot.sequence, Some(5));
                assert_eq!(snapshot.status, TerminalSessionStatus::Running);
            }
            other => panic!("unexpected: {other:?}"),
        }
        let metadata: TerminalMetadataStreamEvent = serde_json::from_value(serde_json::json!({
            "type": "remove", "threadId": "t1", "terminalId": "term-1"
        }))
        .unwrap();
        assert!(matches!(
            metadata,
            TerminalMetadataStreamEvent::Remove { .. }
        ));
    }
}
