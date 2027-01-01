//! 终端生命周期调度纯逻辑（对齐 `packages/client-runtime/src/state/terminal.ts`）。
//!
//! - 按 `(environmentId, threadId)` 串行执行 open/clear/close，resize 采用 latest 合并；
//! - `pendingOpens` 门控：attach 等待同 session 尚未应答的 open，避免附着到被替换的会话；
//! - 64 项 LRU 缓存，复用时按 `attachLaunchSignature` 判定 `resume: true`；
//! - 增量游标仅在 `sessionGeneration` 与 `lastSequence` 均存在时携带；
//! - 每个流事件都会刷新对应会话的缓存，保证下一次 attach/observe 游标最新。

#![forbid(unsafe_code)]

use std::collections::{HashMap, VecDeque};

use crate::terminal::TerminalState;
use t3_contracts::terminal::{
    DEFAULT_MAX_TERMINAL_BUFFER_BYTES, TerminalAttachInput, TerminalAttachStreamEvent,
    TerminalCloseInput, TerminalObserveInput, TerminalOpenInput, TerminalResizeInput,
    TerminalSessionInput, TerminalSessionStatus,
};

pub const MAX_CACHED_TERMINAL_BUFFERS: usize = 64;
pub const DEFAULT_TERMINAL_COLS: u16 = 80;
pub const DEFAULT_TERMINAL_ROWS: u16 = 24;

type SessionKey = (String, String, Option<String>);
type ThreadKey = (String, String);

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
) -> TerminalAttachInput {
    let signature = attach_launch_signature(&input);
    let resumable = cached.filter(|c| c.resumable());
    let replied = resumable.is_some_and(|c| {
        c.attach_signature.as_deref() == Some(signature.as_str())
            && !(input.restart_if_not_running == Some(true)
                && !matches!(
                    c.state
                        .session(&input.thread_id, &input.terminal_id)
                        .map(|s| &s.status),
                    Some(TerminalSessionStatus::Running | TerminalSessionStatus::Starting)
                ))
    });
    let session = resumable.and_then(|c| c.state.session(&input.thread_id, &input.terminal_id));
    let (generation, after_sequence) = session.map_or((None, None), |s| {
        incremental_cursor(
            s.session_generation.as_deref(),
            (s.sequence > 0).then_some(s.sequence),
        )
    });
    input.supports_snapshot_sequence_state = Some(true);
    input.max_history_bytes = Some(DEFAULT_MAX_TERMINAL_BUFFER_BYTES as u64);
    input.session_generation = generation;
    input.after_sequence = after_sequence;
    if replied {
        input.resume = Some(true);
    }
    input
}

/// 依据缓存状态构造 `terminal.observe` 只读输入。
pub fn observe_input_with_cursor(
    mut input: TerminalObserveInput,
    cached: Option<&CachedTerminalBuffer>,
) -> TerminalObserveInput {
    let session = cached
        .filter(|c| c.resumable())
        .and_then(|c| c.state.session(&input.thread_id, &input.terminal_id));
    let (generation, after_sequence) = session.map_or((None, None), |s| {
        incremental_cursor(
            s.session_generation.as_deref(),
            (s.sequence > 0).then_some(s.sequence),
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
        self.state.has_resumable_session()
    }
}

/// 调度动作：serial 与 latest 两类。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScheduleKind {
    /// 按 `(environmentId, threadId)` 串行排队（open / clear / close / attach / observe）。
    Serial,
    /// 同 session 只保留最后一次 resize。
    ResizeLatest,
}

/// 待发送的终端操作；`Supervisor` 只负责把 `ReadyOp` 翻译成 socket RPC。
#[derive(Clone, Debug)]
pub enum TerminalOp {
    Open(TerminalOpenInput),
    Attach(TerminalAttachInput),
    Observe(TerminalObserveInput),
    Resize(TerminalResizeInput),
    Clear(TerminalSessionInput),
    Close(TerminalCloseInput),
}

impl TerminalOp {
    pub fn kind(&self) -> ScheduleKind {
        match self {
            Self::Resize(_) => ScheduleKind::ResizeLatest,
            _ => ScheduleKind::Serial,
        }
    }

    pub fn thread_id(&self) -> &str {
        match self {
            Self::Open(i) => &i.thread_id,
            Self::Attach(i) => &i.thread_id,
            Self::Observe(i) => &i.thread_id,
            Self::Resize(i) => &i.thread_id,
            Self::Clear(i) => &i.thread_id,
            Self::Close(i) => &i.thread_id,
        }
    }

    pub fn terminal_id(&self) -> Option<&str> {
        match self {
            Self::Open(i) => Some(&i.terminal_id),
            Self::Attach(i) => Some(&i.terminal_id),
            Self::Observe(i) => Some(&i.terminal_id),
            Self::Resize(i) => Some(&i.terminal_id),
            Self::Clear(i) => Some(&i.terminal_id),
            Self::Close(i) => i.terminal_id.as_deref(),
        }
    }
}

#[derive(Clone, Debug)]
pub struct ScheduledOp {
    pub environment_id: String,
    pub op: TerminalOp,
}

#[derive(Clone, Debug)]
pub struct ReadyOp {
    pub environment_id: String,
    pub op: TerminalOp,
}

/// 纯调度器：管理串行/合并队列、pending open 门控与终端缓冲 LRU 缓存。
#[derive(Default)]
pub struct TerminalScheduler {
    serial: HashMap<ThreadKey, VecDeque<ScheduledOp>>,
    resize: HashMap<SessionKey, ScheduledOp>,
    pending_opens: HashMap<SessionKey, usize>,
    cache: HashMap<SessionKey, CachedTerminalBuffer>,
    cache_lru: VecDeque<SessionKey>,
}

impl TerminalScheduler {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn enqueue(&mut self, environment_id: String, op: TerminalOp) {
        let item = ScheduledOp { environment_id, op };
        match item.op.kind() {
            ScheduleKind::Serial => {
                let key = (item.environment_id.clone(), item.op.thread_id().to_owned());
                self.serial.entry(key).or_default().push_back(item);
            }
            ScheduleKind::ResizeLatest => {
                let key = (
                    item.environment_id.clone(),
                    item.op.thread_id().to_owned(),
                    item.op.terminal_id().map(str::to_owned),
                );
                self.resize.insert(key, item);
            }
        }
    }

    /// 记录一次 open 开始/结束，供 attach 门控。
    pub fn open_started(&mut self, env: &str, thread: &str, terminal_id: &str) {
        *self
            .pending_opens
            .entry((
                env.to_owned(),
                thread.to_owned(),
                Some(terminal_id.to_owned()),
            ))
            .or_insert(0) += 1;
    }

    pub fn open_finished(&mut self, env: &str, thread: &str, terminal_id: &str) {
        let key = (
            env.to_owned(),
            thread.to_owned(),
            Some(terminal_id.to_owned()),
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

    /// 重连后清空全部门控（服务端应答不再到达）。
    pub fn clear_pending_opens(&mut self) {
        self.pending_opens.clear();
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

    pub fn cache_get_mut(
        &mut self,
        env: &str,
        thread: &str,
        terminal_id: &str,
    ) -> &mut CachedTerminalBuffer {
        let key = (
            env.to_owned(),
            thread.to_owned(),
            Some(terminal_id.to_owned()),
        );
        self.cache_lru.retain(|k| k != &key);
        self.cache_lru.push_back(key.clone());
        self.cache
            .entry(key)
            .or_insert_with(|| CachedTerminalBuffer {
                state: TerminalState::new(),
                attach_signature: None,
            })
    }

    pub fn cache_put(
        &mut self,
        env: &str,
        thread: &str,
        terminal_id: &str,
        state: TerminalState,
        signature: Option<String>,
    ) {
        let key = (
            env.to_owned(),
            thread.to_owned(),
            Some(terminal_id.to_owned()),
        );
        let signature = signature.or_else(|| {
            self.cache
                .get(&key)
                .and_then(|existing| existing.attach_signature.clone())
        });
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

    pub fn cache_remove(&mut self, env: &str, thread: &str, terminal_id: Option<&str>) {
        let key = (
            env.to_owned(),
            thread.to_owned(),
            terminal_id.map(str::to_owned),
        );
        self.cache.remove(&key);
        self.cache_lru.retain(|k| k != &key);
    }

    /// 用流事件刷新缓存；返回该会话是否有新的可渲染帧。
    pub fn apply_attach_event(
        &mut self,
        env: &str,
        event: TerminalAttachStreamEvent,
    ) -> Option<(String, String, bool)> {
        let (thread_id, terminal_id, is_close, version_zero) = match &event {
            TerminalAttachStreamEvent::Snapshot { snapshot } => (
                snapshot.thread_id.clone(),
                snapshot.terminal_id.clone(),
                snapshot.status == TerminalSessionStatus::Error,
                snapshot.sequence.unwrap_or(0) == 0 && snapshot.history.is_empty(),
            ),
            TerminalAttachStreamEvent::Closed {
                thread_id,
                terminal_id,
                ..
            }
            | TerminalAttachStreamEvent::Error {
                thread_id,
                terminal_id,
                ..
            } => (thread_id.clone(), terminal_id.clone(), true, false),
            other => {
                let ids = event_ids(other)?;
                (ids.0, ids.1, false, false)
            }
        };
        if is_close {
            self.cache_remove(env, &thread_id, Some(&terminal_id));
            return None;
        }
        let cached = self.cache_get_mut(env, &thread_id, &terminal_id);
        let result =
            cached
                .state
                .apply_attach_event(event, DEFAULT_TERMINAL_COLS, DEFAULT_TERMINAL_ROWS);
        if version_zero {
            self.cache_remove(env, &thread_id, Some(&terminal_id));
        }
        result
    }

    /// 排空一轮可发送操作。
    ///
    /// 每个 serial key 取队首；若队首是 attach 且同 session 有未应答的 open，
    /// 则整条队列暂停（保留顺序，等 open 完成后再取）。resize 按 session 合并取最新。
    /// attach/observe 的增量游标和 resume 在此刻按最新缓存计算。
    pub fn drain(&mut self) -> Vec<ReadyOp> {
        let mut out = Vec::new();
        let keys: Vec<ThreadKey> = self
            .serial
            .iter()
            .filter(|(_, q)| !q.is_empty())
            .map(|(k, _)| k.clone())
            .collect();
        for key in keys {
            let env = key.0.clone();
            let gate = self.serial[&key]
                .front()
                .is_some_and(|op| self.awaits_pending_open(&env, &op.op));
            if gate {
                continue;
            }
            if let Some(op) = self.serial.get_mut(&key).and_then(|q| q.pop_front()) {
                out.push(self.finalize(env, op.op));
            }
        }
        let resize_items: Vec<ScheduledOp> = self.resize.drain().map(|(_, op)| op).collect();
        for item in resize_items {
            let env = item.environment_id.clone();
            out.push(self.finalize(env, item.op));
        }
        out
    }

    fn awaits_pending_open(&self, env: &str, op: &TerminalOp) -> bool {
        matches!(op, TerminalOp::Attach(_))
            && self.has_pending_open(env, op.thread_id(), op.terminal_id())
    }

    fn finalize(&mut self, env: String, op: TerminalOp) -> ReadyOp {
        let op = match op {
            TerminalOp::Attach(input) => {
                let signature = attach_launch_signature(&input);
                let resolved = {
                    let cached = self.cache_get(&env, &input.thread_id, Some(&input.terminal_id));
                    attach_input_with_resume(input, cached)
                };
                let cached = self.cache_get_mut(&env, &resolved.thread_id, &resolved.terminal_id);
                cached.attach_signature = Some(signature);
                TerminalOp::Attach(resolved)
            }
            TerminalOp::Observe(input) => {
                let cached = self.cache_get(&env, &input.thread_id, Some(&input.terminal_id));
                TerminalOp::Observe(observe_input_with_cursor(input, cached))
            }
            other => other,
        };
        ReadyOp {
            environment_id: env,
            op,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.serial.values().all(VecDeque::is_empty) && self.resize.is_empty()
    }
}

fn event_ids(event: &TerminalAttachStreamEvent) -> Option<(String, String)> {
    match event {
        TerminalAttachStreamEvent::Snapshot { snapshot } => {
            Some((snapshot.thread_id.clone(), snapshot.terminal_id.clone()))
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
        } => Some((thread_id.clone(), terminal_id.clone())),
        TerminalAttachStreamEvent::Other => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use t3_contracts::terminal::TerminalAttachStreamEvent;

    fn attach_input(thread: &str) -> TerminalAttachInput {
        TerminalAttachInput {
            thread_id: thread.into(),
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
        }
    }

    fn resize_input(thread: &str, cols: u16) -> TerminalResizeInput {
        TerminalResizeInput {
            thread_id: thread.into(),
            terminal_id: "term-1".into(),
            cols,
            rows: 24,
        }
    }

    fn clear_input(thread: &str) -> TerminalSessionInput {
        TerminalSessionInput {
            thread_id: thread.into(),
            terminal_id: "term-1".into(),
        }
    }

    #[test]
    fn serial_queues_preserve_order_per_thread() {
        let mut s = TerminalScheduler::new();
        s.enqueue("env-1".into(), TerminalOp::Clear(clear_input("t1")));
        s.enqueue("env-1".into(), TerminalOp::Clear(clear_input("t1")));
        s.enqueue("env-1".into(), TerminalOp::Clear(clear_input("t2")));
        let first = s.drain();
        assert_eq!(first.len(), 2); // 每个 serial key 每轮取队首
        assert_eq!(first.iter().filter(|o| o.op.thread_id() == "t1").count(), 1);
        let second = s.drain();
        assert_eq!(second.len(), 1);
        assert_eq!(second[0].op.thread_id(), "t1");
        assert!(s.is_empty());
    }

    #[test]
    fn resize_latest_coalesces() {
        let mut s = TerminalScheduler::new();
        for cols in 1..=3 {
            s.enqueue("env-1".into(), TerminalOp::Resize(resize_input("t1", cols)));
        }
        let drained = s.drain();
        assert_eq!(drained.len(), 1);
        match &drained[0].op {
            TerminalOp::Resize(i) => assert_eq!(i.cols, 3),
            other => panic!("expected resize, got {other:?}"),
        }
    }

    #[test]
    fn pending_open_gates_attach_until_finished() {
        let mut s = TerminalScheduler::new();
        s.open_started("env-1", "t1", "term-1");
        s.enqueue("env-1".into(), TerminalOp::Attach(attach_input("t1")));
        assert!(s.drain().is_empty(), "attach must wait for pending open");
        s.open_finished("env-1", "t1", "term-1");
        let ready = s.drain();
        assert_eq!(ready.len(), 1);
        assert!(matches!(ready[0].op, TerminalOp::Attach(_)));
    }

    #[test]
    fn attach_resume_uses_cached_signature_and_cursor() {
        let mut state = TerminalState::new();
        let snap: TerminalAttachStreamEvent = serde_json::from_value(json!({
            "type": "snapshot",
            "snapshot": {
                "threadId": "t1", "terminalId": "term-1", "cwd": "/home/aa",
                "worktreePath": null, "status": "running", "pid": 42,
                "history": "", "exitCode": null, "exitSignal": null,
                "label": "zsh", "updatedAt": "2027-01-01T00:00:00Z",
                "sequence": 7, "sessionGeneration": "gen-1", "cols": 20, "rows": 5
            }
        }))
        .unwrap();
        state.apply_attach_event(snap, 80, 24);
        let input = attach_input("t1");
        let signature = attach_launch_signature(&input);
        let mut scheduler = TerminalScheduler::new();
        scheduler.cache_put("env-1", "t1", "term-1", state, Some(signature.clone()));
        let cached = scheduler.cache_get("env-1", "t1", Some("term-1"));
        let resumed = attach_input_with_resume(input.clone(), cached);
        assert_eq!(resumed.resume, Some(true));
        assert_eq!(resumed.session_generation.as_deref(), Some("gen-1"));
        assert_eq!(resumed.after_sequence, Some(7));
        assert_eq!(
            resumed.max_history_bytes,
            Some(DEFAULT_MAX_TERMINAL_BUFFER_BYTES as u64)
        );

        let fresh = attach_input_with_resume(input, None);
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
                "term-1",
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

    #[test]
    fn apply_attach_event_updates_cache_for_incremental_resume() {
        let mut s = TerminalScheduler::new();
        s.enqueue("env-1".into(), TerminalOp::Attach(attach_input("t1")));
        s.drain();
        let snap: TerminalAttachStreamEvent = serde_json::from_value(json!({
            "type": "snapshot",
            "snapshot": {
                "threadId": "t1", "terminalId": "term-1", "cwd": "/home/aa",
                "worktreePath": null, "status": "running", "pid": 42,
                "history": "hello\r\n", "exitCode": null, "exitSignal": null,
                "label": "zsh", "updatedAt": "2027-01-01T00:00:00Z",
                "sequence": 7, "sessionGeneration": "gen-1", "cols": 80, "rows": 24
            }
        }))
        .unwrap();
        assert!(s.apply_attach_event("env-1", snap).unwrap().2);
        s.enqueue("env-1".into(), TerminalOp::Attach(attach_input("t1")));
        let ready = s.drain();
        match &ready[0].op {
            TerminalOp::Attach(i) => {
                assert_eq!(i.resume, Some(true));
                assert_eq!(i.session_generation.as_deref(), Some("gen-1"));
                assert_eq!(i.after_sequence, Some(7));
            }
            other => panic!("expected attach, got {other:?}"),
        }
    }
}
