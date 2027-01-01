//! 终端调度器与 `Connection` 之间的协调层。
//!
//! 持有 `TerminalScheduler`，把 `Control::Terminal*` 排入队列，在每轮循环中排空可发送操作，
//! 并在 `terminal.open` 的一元结果返回时释放 `pendingOpens` 门控。这样 attach 不会附着到
//! 正被 open 替换的旧会话（对齐 `packages/client-runtime/src/state/terminal.ts`）。

#![forbid(unsafe_code)]

use std::collections::HashMap;

use t3_protocol::RequestId;

use crate::connection::{ClientEvent, Connection, ConnectionError};
use crate::terminal_scheduler::{TerminalOp, TerminalScheduler};

/// `Connection` 的终端发送面；抽 trait 便于无 socket 单测调度顺序。
pub trait TerminalSender {
    fn send_op(&mut self, op: &TerminalOp) -> Result<Option<RequestId>, String>;
    fn send_write(
        &mut self,
        thread_id: &str,
        terminal_id: &str,
        text: &str,
        bracketed: bool,
    ) -> Result<(), String>;
}

impl TerminalSender for Connection {
    fn send_op(&mut self, op: &TerminalOp) -> Result<Option<RequestId>, String> {
        let map_err = |e: ConnectionError| e.to_string();
        match op {
            TerminalOp::Open(input) => self.terminal_open(input).map(Some).map_err(map_err),
            TerminalOp::Attach(input) => self.terminal_attach(input).map(Some).map_err(map_err),
            TerminalOp::Observe(input) => self.terminal_observe(input).map(Some).map_err(map_err),
            TerminalOp::Resize(input) => self.terminal_resize(input).map(Some).map_err(map_err),
            TerminalOp::Clear(input) => self.terminal_clear(input).map(Some).map_err(map_err),
            TerminalOp::Close(input) => self.terminal_close(input).map(Some).map_err(map_err),
        }
    }

    fn send_write(
        &mut self,
        thread_id: &str,
        terminal_id: &str,
        text: &str,
        bracketed: bool,
    ) -> Result<(), String> {
        self.terminal_write(thread_id, terminal_id, text, bracketed)
            .map(|_| ())
            .map_err(|e| e.to_string())
    }
}

#[derive(Default)]
pub struct TerminalCoordinator {
    scheduler: TerminalScheduler,
    /// 已发出的 `terminal.open` 请求 → 用于结果返回时释放门控。
    open_requests: HashMap<RequestId, (String, String, String)>,
}

impl TerminalCoordinator {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn enqueue(&mut self, environment_id: String, op: TerminalOp) {
        self.scheduler.enqueue(environment_id, op);
    }

    /// 排空一轮可发送操作；返回发送错误列表。
    pub fn drain<S: TerminalSender>(&mut self, env: &str, sender: &mut S) -> Vec<String> {
        let mut errors = Vec::new();
        // open_started 在发送前登记，避免同一轮 drain 里的 attach 抢跑。
        for ready in self.scheduler.drain() {
            if let TerminalOp::Open(input) = &ready.op {
                self.scheduler
                    .open_started(env, &input.thread_id, &input.terminal_id);
            }
            let request_id = match sender.send_op(&ready.op) {
                Ok(id) => id,
                Err(e) => {
                    if matches!(ready.op, TerminalOp::Open(_)) {
                        self.release_open(env, &ready.op);
                    }
                    errors.push(e);
                    continue;
                }
            };
            if let (TerminalOp::Open(input), Some(id)) = (&ready.op, request_id) {
                self.open_requests.insert(
                    id,
                    (
                        env.to_owned(),
                        input.thread_id.clone(),
                        input.terminal_id.clone(),
                    ),
                );
            }
        }
        errors
    }

    /// `terminal.write` 不需要调度排队，直接按块发送。
    pub fn write<S: TerminalSender>(
        &mut self,
        sender: &mut S,
        thread_id: &str,
        terminal_id: &str,
        text: &str,
        bracketed: bool,
    ) -> Result<(), String> {
        sender.send_write(thread_id, terminal_id, text, bracketed)
    }

    fn release_open(&mut self, env: &str, op: &TerminalOp) {
        if let Some(terminal_id) = op.terminal_id() {
            self.scheduler
                .open_finished(env, op.thread_id(), terminal_id);
        }
    }

    /// 消费来自 socket 的事件：刷新缓存/门控，并把终端事件转发给 UI。
    pub fn on_event(&mut self, env: &str, event: &ClientEvent) {
        match event {
            ClientEvent::CommandResult { request_id, .. } => {
                if let Some((open_env, thread, terminal)) = self.open_requests.remove(request_id) {
                    self.scheduler.open_finished(&open_env, &thread, &terminal);
                }
            }
            ClientEvent::TerminalAttach { event } => {
                self.scheduler.apply_attach_event(env, event.clone());
            }
            _ => {}
        }
    }

    /// 重连后服务端请求状态丢失，清空未完成的 open 门控与请求映射，但保留缓存游标。
    pub fn on_reconnect(&mut self) {
        self.open_requests.clear();
        // 已发出的 open 不会有结果返回；释放全部门控。
        self.scheduler.clear_pending_opens();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use t3_contracts::terminal::{TerminalAttachInput, TerminalOpenInput, WS_TERMINAL_OPEN};

    #[derive(Default)]
    struct MockSender {
        sent: Vec<TerminalOp>,
        next_id: u64,
    }

    impl TerminalSender for MockSender {
        fn send_op(&mut self, op: &TerminalOp) -> Result<Option<RequestId>, String> {
            let id = RequestId::Num(self.next_id);
            self.next_id += 1;
            self.sent.push(op.clone());
            Ok(matches!(op, TerminalOp::Open(_)).then_some(id))
        }

        fn send_write(
            &mut self,
            _thread_id: &str,
            _terminal_id: &str,
            _text: &str,
            _bracketed: bool,
        ) -> Result<(), String> {
            Ok(())
        }
    }

    fn open_input() -> TerminalOpenInput {
        TerminalOpenInput {
            thread_id: "t1".into(),
            terminal_id: "term-1".into(),
            cwd: "/home/aa".into(),
            worktree_path: None,
            cols: None,
            rows: None,
            env: None,
            provider_instance_id: None,
            stop_on_settle: None,
        }
    }

    fn attach_input() -> TerminalAttachInput {
        TerminalAttachInput {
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
        }
    }

    #[test]
    fn open_gates_attach_until_command_result() {
        let mut coord = TerminalCoordinator::new();
        let mut sender = MockSender::default();
        coord.enqueue("env-1".into(), TerminalOp::Open(open_input()));
        coord.enqueue("env-1".into(), TerminalOp::Attach(attach_input()));
        assert_eq!(coord.drain("env-1", &mut sender).len(), 0);
        assert_eq!(sender.sent.len(), 1);
        assert!(matches!(sender.sent[0], TerminalOp::Open(_)));
        assert!(coord.drain("env-1", &mut sender).is_empty());

        coord.on_event(
            "env-1",
            &ClientEvent::CommandResult {
                request_id: RequestId::Num(0),
                tag: WS_TERMINAL_OPEN.into(),
                result: Ok(json!({})),
            },
        );
        coord.drain("env-1", &mut sender);
        assert_eq!(sender.sent.len(), 2);
        assert!(matches!(sender.sent[1], TerminalOp::Attach(_)));
    }

    #[test]
    fn reconnect_clears_pending_opens() {
        let mut coord = TerminalCoordinator::new();
        let mut sender = MockSender::default();
        coord.enqueue("env-1".into(), TerminalOp::Open(open_input()));
        coord.enqueue("env-1".into(), TerminalOp::Attach(attach_input()));
        coord.drain("env-1", &mut sender);
        coord.on_reconnect();
        coord.drain("env-1", &mut sender);
        assert_eq!(sender.sent.len(), 2);
    }
}
