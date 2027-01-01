//! 终端生命周期调度纯逻辑（对齐 `packages/client-runtime/src/state/terminal.ts`）。
//!
//! - 按 `(environmentId, threadId)` 串行执行 open/clear/close，resize 采用 latest 合并；
//! - `pendingOpens` 门控：attach 等待同 session 尚未应答的 open，避免附着到被替换的会话；
//! - 64 项 LRU 缓存，复用时按 `attachLaunchSignature` 判定 `resume: true`；
//! - 增量游标仅在 `sessionGeneration` 与 `lastSequence` 均存在时携带。

#![forbid(unsafe_code)]

use std::collections::{HashMap, VecDeque};

use crate::terminal::TerminalState;
use t3_contracts::terminal::{
    DEFAULT_MAX_TERMINAL_BUFFER_BYTES, TerminalAttachInput, TerminalObserveInput,
    TerminalSessionStatus,
};

pub const MAX_CACHED_TERMINAL_BUFFERS: usize = 64;

/// 对齐上游 `attachLaunchSignature`：按 cwd / worktreePath / env(排序) / providerInstanceId /
/// stopOnSettle / restartIfNotRunning 生成稳定的启动签名。
pub fn attach_launch_signature(input: &TerminalAttachInput) -> String {
    let mut env_entries: Vec<(&String, &serde_json::Value)> =
        input.env.as_ref().map_or_else(Vec::new, |e| {
            e.as_object().map_or_else(Vec::new, |m| m.iter().collect())
        });
    env_entries.sort_by(|a, b| a.0.cmp(b.0));
    let env = (!env_entries.is_empty()).then_some(env_entries);
    serde_json::json!({
        "cwd": input.cwd,
        "worktreePath": input.worktree_path,
        "env": env,
        "providerInstanceId": input.provider_instance_id,
        "stopOnSettle": input.stop_on_settle,
        "restartIfNotRunning": input.restart_if_not_running,
    })
    .to_string()
}

/// 增量游标二元组；任一缺失时回退全量快照。
pub fn incremental_cursor(
    generation: Option<&str>,
    last_sequence: Option<u64>,
) -> (Option<String>, Option<u64>) {
    match (generation, last_sequence) {
        (Some(g), Some(seq)) => (Some(g.to_owned()), Some(seq)),
        _ => (None, None),
    }
}

/// 依据缓存状态与启动签名构造 `terminal.attach` 输入。
pub fn attach_input_with_resume(
    mut input: TerminalAttachInput,
    cached: Option<&CachedTerminalBuffer>,
    pending_open: bool,
) -> TerminalAttachInput {
    let signature = attach_launch_signature(&input);
    let resumable = cached.filter(|c| c.resumable());
    let replied = resumable.is_some_and(|c| {
        c.attach_signature.as_deref() == Some(signature.as_str())
            && !(input.restart_if_not_running == Some(true)
                && !matches!(
                    c.state.session_ref().map(|s| &s.status),
                    Some(TerminalSessionStatus::Running | TerminalSessionStatus::Starting)
                ))
    });
    let (generation, after_sequence) = resumable.map_or((None, None), |c| {
        incremental_cursor(
            c.state
                .session_ref()
                .and_then(|s| s.session_generation.as_deref()),
            c.state
                .session_ref()
                .and_then(|s| (s.sequence > 0).then_some(s.sequence)),
        )
    });
    input.supports_snapshot_sequence_state = Some(true);
    input.max_history_bytes = Some(DEFAULT_MAX_TERMINAL_BUFFER_BYTES as u64);
    input.session_generation = generation;
    input.after_sequence = after_sequence;
    if replied {
        input.resume = Some(true);
    }
    // 有未应答的 pending open 时不发送 resume，等 open 完成后重新计算。
    if pending_open {
        input.resume = None;
    }
    input
}

/// 依据缓存状态构造 `terminal.observe` 只读输入。
pub fn observe_input_with_cursor(
    mut input: TerminalObserveInput,
    cached: Option<&CachedTerminalBuffer>,
) -> TerminalObserveInput {
    let (generation, after_sequence) = cached.filter(|c| c.resumable()).map_or((None, None), |c| {
        incremental_cursor(
            c.state
                .session_ref()
                .and_then(|s| s.session_generation.as_deref()),
            c.state
                .session_ref()
                .and_then(|s| (s.sequence > 0).then_some(s.sequence)),
        )
    });
    input.supports_snapshot_sequence_state = Some(true);
    input.max_history_bytes = Some(DEFAULT_MAX_TERMINAL_BUFFER_BYTES as u64);
    input.session_generation = generation;
    input.after_sequence = after_sequence;
    input
}

pub struct CachedTerminalBuffer {
    pub state: TerminalState,
    pub attach_signature: Option<String>,
}

impl CachedTerminalBuffer {
    pub fn resumable(&self) -> bool {
        self.state.session_ref().is_some_and(|s| {
            s.snapshot.is_some() && !matches!(s.status, TerminalSessionStatus::Error)
        })
    }
}

/// 调度动作：serial 与 latest 两类。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ScheduleKind {
    /// 按 `(environmentId, threadId)` 串行排队（open / clear / close / attach）。
    Serial,
    /// 同 session 只保留最后一次 resize。
    ResizeLatest,
}

#[derive(Clone, Debug)]
pub struct ScheduledOp {
    pub environment_id: String,
    pub thread_id: String,
    pub terminal_id: Option<String>,
    pub kind: ScheduleKind,
    pub payload: serde_json::Value,
}

/// 纯调度器：按队列排空操作，产出这一轮可发送的 RPC 列表。
#[derive(Default)]
pub struct TerminalScheduler {
    serial: HashMap<(String, String), VecDeque<ScheduledOp>>,
    resize: HashMap<(String, String, Option<String>), ScheduledOp>,
    pending_opens: HashMap<(String, String, Option<String>), usize>,
    cache: HashMap<(String, String, Option<String>), CachedTerminalBuffer>,
    cache_lru: VecDeque<(String, String, Option<String>)>,
}

impl TerminalScheduler {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn enqueue(&mut self, op: ScheduledOp) {
        match op.kind {
            ScheduleKind::Serial => {
                let key = (op.environment_id.clone(), op.thread_id.clone());
                self.serial.entry(key).or_default().push_back(op);
            }
            ScheduleKind::ResizeLatest => {
                let key = (
                    op.environment_id.clone(),
                    op.thread_id.clone(),
                    op.terminal_id.clone(),
                );
                self.resize.insert(key, op);
            }
        }
    }

    /// 记录一次 open 开始/结束，供 attach 门控；返回是否仍有未完成的 open。
    pub fn open_started(&mut self, env: &str, thread: &str, terminal_id: Option<&str>) {
        *self
            .pending_opens
            .entry((
                env.to_owned(),
                thread.to_owned(),
                terminal_id.map(str::to_owned),
            ))
            .or_insert(0) += 1;
    }

    pub fn open_finished(&mut self, env: &str, thread: &str, terminal_id: Option<&str>) {
        let key = (
            env.to_owned(),
            thread.to_owned(),
            terminal_id.map(str::to_owned),
        );
        if let Some(count) = self.pending_opens.get_mut(&key) {
            *count = count.saturating_sub(1);
            if *count == 0 {
                self.pending_opens.remove(&key);
            }
        }
    }

    pub fn has_pending_open(&self, env: &str, thread: &str, terminal_id: Option<&str>) -> bool {
        self.pending_opens.contains_key(&(
            env.to_owned(),
            thread.to_owned(),
            terminal_id.map(str::to_owned),
        ))
    }

    pub fn cache_get(
        &mut self,
        env: &str,
        thread: &str,
        terminal_id: Option<&str>,
    ) -> Option<&CachedTerminalBuffer> {
        let key = (
            env.to_owned(),
            thread.to_owned(),
            terminal_id.map(str::to_owned),
        );
        if !self.cache.contains_key(&key) {
            return None;
        }
        self.cache_lru.retain(|k| k != &key);
        self.cache_lru.push_back(key.clone());
        self.cache.get(&key)
    }

    pub fn cache_put(
        &mut self,
        env: &str,
        thread: &str,
        terminal_id: Option<&str>,
        state: TerminalState,
        signature: Option<String>,
    ) {
        let key = (
            env.to_owned(),
            thread.to_owned(),
            terminal_id.map(str::to_owned),
        );
        self.cache_lru.retain(|k| k != &key);
        self.cache.insert(
            key.clone(),
            CachedTerminalBuffer {
                state,
                attach_signature: signature,
            },
        );
        self.cache_lru.push_back(key);
        while self.cache_lru.len() > MAX_CACHED_TERMINAL_BUFFERS {
            if let Some(oldest) = self.cache_lru.pop_front() {
                self.cache.remove(&oldest);
            }
        }
    }

    /// 排空一轮待发送操作：每个 serial key 取队首，resize key 取最新一条。
    pub fn drain(&mut self) -> Vec<ScheduledOp> {
        let mut out = Vec::new();
        for queue in self.serial.values_mut() {
            if let Some(op) = queue.pop_front() {
                out.push(op);
            }
        }
        out.extend(self.resize.drain().map(|(_, op)| op));
        out
    }

    pub fn is_empty(&self) -> bool {
        self.serial.values().all(VecDeque::is_empty) && self.resize.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn op(kind: ScheduleKind, thread: &str, seq: u64) -> ScheduledOp {
        ScheduledOp {
            environment_id: "env-1".into(),
            thread_id: thread.into(),
            terminal_id: Some("term-1".into()),
            kind,
            payload: json!({"seq": seq}),
        }
    }

    #[test]
    fn serial_queues_preserve_order_per_thread() {
        let mut s = TerminalScheduler::new();
        s.enqueue(op(ScheduleKind::Serial, "t1", 1));
        s.enqueue(op(ScheduleKind::Serial, "t1", 2));
        s.enqueue(op(ScheduleKind::Serial, "t2", 10));
        let first = s.drain();
        assert_eq!(first.len(), 2); // 每个 serial key 每轮取队首
        assert_eq!(first.iter().filter(|o| o.thread_id == "t1").count(), 1);
        assert_eq!(
            first.iter().find(|o| o.thread_id == "t1").unwrap().payload["seq"],
            1
        );
        let second = s.drain();
        assert_eq!(second.len(), 1);
        assert_eq!(second[0].payload["seq"], 2);
        assert!(s.is_empty());
    }

    #[test]
    fn resize_latest_coalesces() {
        let mut s = TerminalScheduler::new();
        s.enqueue(op(ScheduleKind::ResizeLatest, "t1", 1));
        s.enqueue(op(ScheduleKind::ResizeLatest, "t1", 2));
        s.enqueue(op(ScheduleKind::ResizeLatest, "t1", 3));
        let drained = s.drain();
        assert_eq!(drained.len(), 1);
        assert_eq!(drained[0].payload["seq"], 3);
    }

    #[test]
    fn pending_open_gates_attach() {
        let mut s = TerminalScheduler::new();
        s.open_started("env-1", "t1", Some("term-1"));
        assert!(s.has_pending_open("env-1", "t1", Some("term-1")));
        s.open_finished("env-1", "t1", Some("term-1"));
        assert!(!s.has_pending_open("env-1", "t1", Some("term-1")));
    }

    #[test]
    fn attach_resume_uses_cached_signature_and_cursor() {
        let mut state = TerminalState::new();
        state.apply_attach_event(
            serde_json::from_value(json!({
                "type": "snapshot",
                "snapshot": {
                    "threadId": "t1", "terminalId": "term-1", "cwd": "/home/aa",
                    "worktreePath": null, "status": "running", "pid": 42,
                    "history": "", "exitCode": null, "exitSignal": null,
                    "label": "zsh", "updatedAt": "2027-01-01T00:00:00Z",
                    "sequence": 7, "sessionGeneration": "gen-1", "cols": 20, "rows": 5
                }
            }))
            .unwrap(),
            20,
            5,
        );
        let input = TerminalAttachInput {
            thread_id: "t1".into(),
            terminal_id: "term-1".into(),
            cwd: Some("/home/aa".into()),
            supports_snapshot_sequence_state: None,
            max_history_bytes: None,
            after_sequence: None,
            session_generation: None,
            worktree_path: None,
            cols: None,
            rows: None,
            env: None,
            provider_instance_id: None,
            stop_on_settle: None,
            restart_if_not_running: None,
            resume: None,
        };
        let signature = attach_launch_signature(&input);
        let mut scheduler = TerminalScheduler::new();
        scheduler.cache_put(
            "env-1",
            "t1",
            Some("term-1"),
            state,
            Some(signature.clone()),
        );
        let cached = scheduler.cache_get("env-1", "t1", Some("term-1"));
        let resumed = attach_input_with_resume(input.clone(), cached, false);
        assert_eq!(resumed.resume, Some(true));
        assert_eq!(resumed.session_generation.as_deref(), Some("gen-1"));
        assert_eq!(resumed.after_sequence, Some(7));
        assert_eq!(
            resumed.max_history_bytes,
            Some(DEFAULT_MAX_TERMINAL_BUFFER_BYTES as u64)
        );

        let fresh = attach_input_with_resume(input, None, true);
        assert_eq!(fresh.resume, None);
        assert_eq!(fresh.after_sequence, None);
    }

    #[test]
    fn cache_evicts_oldest_at_64() {
        let mut s = TerminalScheduler::new();
        for i in 0..(MAX_CACHED_TERMINAL_BUFFERS + 2) {
            s.cache_put(
                "env-1",
                &format!("t{i}"),
                Some("term-1"),
                TerminalState::new(),
                None,
            );
        }
        assert!(s.cache_get("env-1", "t0", Some("term-1")).is_none());
        assert!(
            s.cache_get(
                "env-1",
                &format!("t{}", MAX_CACHED_TERMINAL_BUFFERS + 1),
                Some("term-1")
            )
            .is_some()
        );
    }
}
