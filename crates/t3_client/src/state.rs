//! 监管者的纯状态机（对齐官方 `client-runtime/testkit/story` 的确定性编排）。
//!
//! 这里只处理游标、线程选择与事件投影，不触碰 socket、不 sleep、不轮询。
//! 真实监管者在 [crate::supervisor] 里驱动它；测试用 `FakeHost` 脚本精确推演。

use t3_contracts::{HttpShellSnapshotResponse, ShellStreamItem};

use crate::connection::{ClientEvent, Cursor, RpcState};

/// 状态机对外的动作：由真实监管者翻译成 socket 操作。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    /// 发 `orchestration.subscribeThread` 订阅指定线程。
    SubscribeThread(String),
    /// 发 `Interrupt` 取消旧订阅（request id 由监管者分配）。
    InterruptThread,
    /// 重连（带当前游标重新订阅）。
    Reconnect,
    /// 用 HTTP 快照回退。
    HttpSnapshot {
        event_log_id: Option<String>,
        resume_from: Option<u64>,
    },
    /// 终止监管者。
    Stop,
}

/// 一次事件输入后的状态变化与产生的 UI 事件/动作。
#[derive(Clone, Debug)]
pub struct Step {
    pub actions: Vec<Action>,
    pub events: Vec<ClientEvent>,
}

/// 纯状态机：`(sequence, eventLogId)` 成对维护，取消不推进游标，
/// 并且始终只有一个 active thread 持有 live stream。
#[derive(Clone, Debug)]
pub struct SupervisorState {
    pub cursor: Cursor,
    pub active_thread: Option<String>,
    pub subscribed_thread: Option<String>,
    pub first_thread: Option<String>,
    pub interrupted: bool,
}

impl SupervisorState {
    pub fn new(cursor: Cursor) -> Self {
        Self {
            cursor,
            active_thread: None,
            subscribed_thread: None,
            first_thread: None,
            interrupted: false,
        }
    }

    /// 重连新 socket 时重置订阅记录（游标保留）。
    pub fn on_reconnect(&mut self) {
        self.subscribed_thread = None;
        self.interrupted = false;
    }

    /// 排空控制消息后，计算是否要切换线程订阅。
    pub fn reconcile(&mut self) -> Step {
        let wanted = self
            .active_thread
            .clone()
            .or_else(|| self.first_thread.clone());
        if wanted == self.subscribed_thread {
            return Step {
                actions: Vec::new(),
                events: Vec::new(),
            };
        }
        let mut actions = Vec::new();
        if self.subscribed_thread.take().is_some() {
            actions.push(Action::InterruptThread);
            self.interrupted = true;
        }
        if let Some(id) = wanted.clone() {
            actions.push(Action::SubscribeThread(id));
        }
        self.subscribed_thread = wanted;
        Step {
            actions,
            events: Vec::new(),
        }
    }

    /// 消费一条来自连接层的事件，更新游标/投影状态并给出后续动作。
    pub fn on_event(&mut self, event: ClientEvent) -> Step {
        match event {
            ClientEvent::Cancelled { .. } => Step {
                actions: Vec::new(),
                events: Vec::new(),
            },
            ClientEvent::SnapshotRequired => Step {
                actions: vec![Action::HttpSnapshot {
                    event_log_id: self.cursor.event_log_id.clone(),
                    resume_from: self.cursor.sequence,
                }],
                events: Vec::new(),
            },
            ClientEvent::Shell(ShellStreamItem::Cursor { sequence }) => {
                self.cursor.sequence = Some(sequence);
                Step {
                    actions: Vec::new(),
                    events: Vec::new(),
                }
            }
            ClientEvent::Shell(ShellStreamItem::Snapshot { snapshot }) => {
                if snapshot.event_log_id.is_some() {
                    self.cursor.event_log_id = snapshot.event_log_id.clone();
                }
                self.cursor.sequence = None;
                if self.first_thread.is_none() {
                    self.first_thread = snapshot
                        .threads
                        .first()
                        .and_then(|t| t.get("id").and_then(|v| v.as_str()))
                        .map(str::to_owned);
                }
                Step {
                    actions: Vec::new(),
                    events: vec![ClientEvent::Shell(ShellStreamItem::Snapshot { snapshot })],
                }
            }
            ClientEvent::State(RpcState::Failed(_)) => Step {
                actions: vec![Action::Stop],
                events: vec![event],
            },
            other => Step {
                actions: Vec::new(),
                events: vec![other],
            },
        }
    }

    /// `snapshot-required` 的 HTTP 回退结果：快照与游标原子提交，然后重连。
    pub fn on_http_snapshot(&mut self, response: HttpShellSnapshotResponse) -> Step {
        match response {
            HttpShellSnapshotResponse::Snapshot {
                event_log_id,
                projects,
                threads,
                archived_threads,
                ..
            } => {
                self.cursor = Cursor {
                    sequence: None,
                    event_log_id: event_log_id.clone(),
                };
                self.first_thread = None;
                let snapshot = t3_contracts::ShellSnapshot {
                    event_log_id,
                    projects,
                    threads,
                    archived_threads,
                };
                Step {
                    actions: vec![Action::Reconnect],
                    events: vec![ClientEvent::Shell(ShellStreamItem::Snapshot { snapshot })],
                }
            }
            HttpShellSnapshotResponse::Resumable { .. } => Step {
                actions: vec![Action::Reconnect],
                events: Vec::new(),
            },
        }
    }

    /// IO/协议故障：保留游标，触发重连；只有不可恢复错误才停止。
    pub fn on_transport_error(&mut self, recoverable: bool) -> Step {
        Step {
            actions: vec![if recoverable {
                Action::Reconnect
            } else {
                Action::Stop
            }],
            events: Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn shell_snapshot(event_log_id: Option<&str>, thread_ids: &[&str]) -> ClientEvent {
        let threads = thread_ids
            .iter()
            .map(|id| json!({ "id": id, "title": "New thread" }))
            .collect();
        ClientEvent::Shell(ShellStreamItem::Snapshot {
            snapshot: t3_contracts::ShellSnapshot {
                event_log_id: event_log_id.map(str::to_owned),
                projects: Vec::new(),
                threads,
                archived_threads: Vec::new(),
            },
        })
    }

    /// 确定性「故事」：脚本化事件序列，无 sleep、无轮询、无网络。
    #[test]
    fn story_snapshot_required_commits_cursor_and_reconnects() {
        let mut state = SupervisorState::new(Cursor {
            sequence: Some(7),
            event_log_id: Some("log-old".into()),
        });
        let step = state.on_event(ClientEvent::SnapshotRequired);
        assert_eq!(
            step.actions,
            vec![Action::HttpSnapshot {
                event_log_id: Some("log-old".into()),
                resume_from: Some(7),
            }]
        );

        let http = HttpShellSnapshotResponse::Snapshot {
            event_log_id: Some("log-new".into()),
            projects: Vec::new(),
            threads: vec![json!({"id": "t1"})],
            archived_threads: Vec::new(),
            project_identities: None,
        };
        let step = state.on_http_snapshot(http);
        assert_eq!(step.actions, vec![Action::Reconnect]);
        assert_eq!(step.events.len(), 1);
        match &step.events[0] {
            ClientEvent::Shell(ShellStreamItem::Snapshot { snapshot }) => {
                assert_eq!(snapshot.event_log_id.as_deref(), Some("log-new"));
                assert_eq!(snapshot.threads.len(), 1);
            }
            other => panic!("unexpected event: {other:?}"),
        }
        assert_eq!(
            state.cursor,
            Cursor {
                sequence: None,
                event_log_id: Some("log-new".into()),
            }
        );
    }

    #[test]
    fn story_resumable_keeps_cursor() {
        let mut state = SupervisorState::new(Cursor {
            sequence: Some(11),
            event_log_id: Some("log-1".into()),
        });
        let step = state.on_event(ClientEvent::SnapshotRequired);
        assert_eq!(step.actions.len(), 1);
        let step = state.on_http_snapshot(HttpShellSnapshotResponse::Resumable { resumable: true });
        assert_eq!(step.actions, vec![Action::Reconnect]);
        assert!(step.events.is_empty());
        assert_eq!(state.cursor.sequence, Some(11));
    }

    #[test]
    fn story_single_active_subscriber_and_interrupt_on_switch() {
        let mut state = SupervisorState::new(Cursor::default());
        state.on_event(shell_snapshot(Some("log-1"), &["t1", "t2"]));
        let step = state.reconcile();
        assert_eq!(step.actions, vec![Action::SubscribeThread("t1".into())]);
        assert_eq!(state.subscribed_thread.as_deref(), Some("t1"));

        // 同一线程重复 reconcile 不产生额外订阅。
        assert!(state.reconcile().actions.is_empty());

        state.active_thread = Some("t2".into());
        let step = state.reconcile();
        assert_eq!(
            step.actions,
            vec![
                Action::InterruptThread,
                Action::SubscribeThread("t2".into())
            ]
        );
        assert!(state.interrupted);
        assert_eq!(state.subscribed_thread.as_deref(), Some("t2"));
        assert_eq!(state.cursor.event_log_id.as_deref(), Some("log-1"));
        assert_eq!(state.cursor.sequence, None);
    }

    #[test]
    fn story_reconnect_preserves_cursor_and_resubscribes_active_thread() {
        let mut state = SupervisorState::new(Cursor {
            sequence: None,
            event_log_id: Some("log-1".into()),
        });
        state.on_event(shell_snapshot(Some("log-1"), &["t1", "t2"]));
        assert_eq!(
            state.reconcile().actions,
            vec![Action::SubscribeThread("t1".into())]
        );
        state.active_thread = Some("t2".into());
        assert_eq!(
            state.reconcile().actions,
            vec![
                Action::InterruptThread,
                Action::SubscribeThread("t2".into())
            ]
        );
        state.on_event(ClientEvent::Shell(ShellStreamItem::Cursor { sequence: 9 }));
        assert_eq!(state.cursor.sequence, Some(9));

        // 传输故障重连：保留 (sequence, eventLogId)，订阅从干净状态重建。
        assert_eq!(
            state.on_transport_error(true).actions,
            vec![Action::Reconnect]
        );
        state.on_reconnect();
        assert_eq!(
            state.reconcile().actions,
            vec![Action::SubscribeThread("t2".into())]
        );
        assert_eq!(
            state.cursor,
            Cursor {
                sequence: Some(9),
                event_log_id: Some("log-1".into()),
            }
        );
    }

    #[test]
    fn story_cancel_event_is_ignored_and_cursor_never_advances() {
        let mut state = SupervisorState::new(Cursor {
            sequence: Some(4),
            event_log_id: Some("log-1".into()),
        });
        let step = state.on_event(ClientEvent::Cancelled {
            request_id: t3_protocol::RequestId::Num(3),
        });
        assert!(step.actions.is_empty());
        assert!(step.events.is_empty());
        assert_eq!(state.cursor.sequence, Some(4));
    }
}
