//! 监管者的纯状态机（对齐官方 `client-runtime/testkit/story` 的确定性编排）。
//!
//! 这里只处理游标、线程选择与事件投影，不触碰 socket、不 sleep、不轮询。
//! 真实监管者在 [crate::supervisor] 里驱动它；测试用 `FakeHost` 脚本精确推演。

use t3_contracts::{
    HttpShellSnapshotResponse, ShellStreamItem, ThreadHistoryPage, ThreadStreamItem,
};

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
    /// 强制放弃线程游标并重订完整快照（对齐上游 `forceSnapshot`）。
    ResubscribeThread { thread_id: String },
    /// 通过 HTTP history 分页加载更早的线程行。
    FetchThreadHistoryPage { thread_id: String, cursor: String },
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
    /// 全局 shell 游标。线程订阅不能复用它：shell 快照可能领先于尚未加载的线程，
    /// server 会因此只回放增量而不发线程快照（官方客户端也有独立的线程游标）。
    pub cursor: Cursor,
    /// 当前线程流的游标（只有已经拿到该线程快照后才可用于恢复）。
    pub thread_cursor: Cursor,
    /// `thread_cursor` 属于哪个线程；切换线程时重置，重连时保留。
    thread_cursor_thread: Option<String>,
    pub active_thread: Option<String>,
    pub subscribed_thread: Option<String>,
    pub first_thread: Option<String>,
    pub interrupted: bool,
    /// 当前线程连续解码/恢复失败次数；达到上限后停止重试并暴露错误。
    thread_resyncs: u32,
    /// 有界快照的历史游标（仅当前线程；`None` 表示已加载全部历史）。
    pub history_cursor: Option<String>,
    /// 当前历史游标属于哪个线程；切换线程时重置。
    history_cursor_thread: Option<String>,
}

impl SupervisorState {
    /// 上游 `MAX_TEXT_DELTA_RESYNCS` 同量级的保护上限，防止坏快照无限重订。
    const MAX_THREAD_RESYNCS: u32 = 3;

    pub fn new(cursor: Cursor) -> Self {
        Self {
            cursor,
            thread_cursor: Cursor::default(),
            thread_cursor_thread: None,
            active_thread: None,
            subscribed_thread: None,
            first_thread: None,
            interrupted: false,
            thread_resyncs: 0,
            history_cursor: None,
            history_cursor_thread: None,
        }
    }

    /// 给 `subscribeThread` 用的游标：只有当前选中的线程已有快照/流数据时才恢复，
    /// 首次选择线程或切换线程必须省略游标，让 server 发完整快照。
    ///
    /// 若复用 shell 游标，首次订阅会只带回放增量、没有线程快照，时间线会是空的。
    pub fn thread_subscribe_cursor(&self) -> Cursor {
        if self.thread_cursor.sequence.is_none() {
            return Cursor::default();
        }
        Cursor {
            sequence: self.thread_cursor.sequence,
            event_log_id: self
                .thread_cursor
                .event_log_id
                .clone()
                .or_else(|| self.cursor.event_log_id.clone()),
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
        if wanted != self.thread_cursor_thread {
            self.thread_cursor = Cursor::default();
            self.thread_cursor_thread = wanted.clone();
            self.thread_resyncs = 0;
            self.history_cursor = None;
            self.history_cursor_thread = wanted.clone();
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
                self.advance_shell_sequence(sequence);
                Step {
                    actions: Vec::new(),
                    events: Vec::new(),
                }
            }
            ClientEvent::Shell(ShellStreamItem::Snapshot {
                snapshot,
                resolved_repository_identity_roots,
            }) if resolved_repository_identity_roots.is_none() => {
                if snapshot.event_log_id.is_some() {
                    self.cursor.event_log_id = snapshot.event_log_id.clone();
                }
                self.cursor.sequence =
                    (snapshot.snapshot_sequence > 0).then_some(snapshot.snapshot_sequence);
                if self.first_thread.is_none() {
                    self.first_thread = snapshot
                        .threads
                        .first()
                        .and_then(|t| t.get("id").and_then(|v| v.as_str()))
                        .map(str::to_owned);
                }
                Step {
                    actions: Vec::new(),
                    events: vec![ClientEvent::Shell(ShellStreamItem::Snapshot {
                        snapshot,
                        resolved_repository_identity_roots: None,
                    })],
                }
            }
            // shell 增量也要推进游标（官方：每收到一个 delta 就提交 cursor）。
            ClientEvent::Shell(item) => {
                if let Some(sequence) = item.cursor_sequence() {
                    self.advance_shell_sequence(sequence);
                }
                Step {
                    actions: Vec::new(),
                    events: vec![ClientEvent::Shell(item)],
                }
            }
            ClientEvent::Thread { thread_id, item } => {
                if self.thread_cursor_thread.as_deref() == Some(thread_id.as_str()) {
                    match &item {
                        ThreadStreamItem::Snapshot {
                            snapshot_sequence,
                            has_more_history,
                            history_cursor,
                            ..
                        } => {
                            if *snapshot_sequence > 0 {
                                self.thread_cursor.sequence = Some(*snapshot_sequence);
                            }
                            self.history_cursor_thread = Some(thread_id.clone());
                            self.history_cursor = (*has_more_history)
                                .then(|| history_cursor.clone())
                                .flatten();
                        }
                        ThreadStreamItem::Synchronized {
                            event_log_id: Some(id),
                        } => {
                            self.thread_cursor.event_log_id = Some(id.clone());
                        }
                        _ => {
                            if let Some(sequence) = item.cursor_sequence() {
                                self.thread_cursor.sequence = Some(
                                    self.thread_cursor
                                        .sequence
                                        .map_or(sequence, |current| current.max(sequence)),
                                );
                            }
                        }
                    }
                }
                Step {
                    actions: Vec::new(),
                    events: vec![ClientEvent::Thread { thread_id, item }],
                }
            }
            ClientEvent::ThreadDecodeFailed { thread_id, error } => {
                if self.thread_cursor_thread.as_deref() != Some(thread_id.as_str()) {
                    return Step {
                        actions: Vec::new(),
                        events: Vec::new(),
                    };
                }
                self.thread_resyncs += 1;
                if self.thread_resyncs > Self::MAX_THREAD_RESYNCS {
                    return Step {
                        actions: Vec::new(),
                        events: vec![ClientEvent::ThreadSyncError(format!(
                            "线程流解码失败（已重试 {} 次）: {error}",
                            Self::MAX_THREAD_RESYNCS
                        ))],
                    };
                }
                // 对齐上游 `onDefect`：forceSnapshot=true，放弃线程游标并重订完整快照。
                self.thread_cursor = Cursor::default();
                self.history_cursor = None;
                Step {
                    actions: vec![Action::ResubscribeThread { thread_id }],
                    events: vec![ClientEvent::ThreadSyncError(format!(
                        "线程流解码失败，正在重订完整快照: {error}"
                    ))],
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

    fn advance_shell_sequence(&mut self, sequence: u64) {
        self.cursor.sequence = Some(
            self.cursor
                .sequence
                .map_or(sequence, |current| current.max(sequence)),
        );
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
                    snapshot_sequence: 0,
                    projects,
                    threads,
                    archived_threads,
                };
                Step {
                    actions: vec![Action::Reconnect],
                    events: vec![ClientEvent::Shell(ShellStreamItem::Snapshot {
                        snapshot,
                        resolved_repository_identity_roots: None,
                    })],
                }
            }
            HttpShellSnapshotResponse::Resumable { .. } => Step {
                actions: vec![Action::Reconnect],
                events: Vec::new(),
            },
        }
    }

    /// 冷打开 HTTP 线程快照结果：立即渲染 projection，并以快照游标订阅 WS 增量。
    pub fn on_http_thread_snapshot(
        &mut self,
        thread_id: String,
        response: Result<t3_contracts::HttpThreadSnapshot, String>,
    ) -> Step {
        if self.active_thread.as_deref() != Some(thread_id.as_str())
            && self.thread_cursor_thread.as_deref() != Some(thread_id.as_str())
        {
            return Step {
                actions: Vec::new(),
                events: Vec::new(),
            };
        }
        let Ok(snapshot) = response else {
            let err = response.unwrap_err();
            return Step {
                actions: Vec::new(),
                events: vec![ClientEvent::ThreadSyncError(format!(
                    "线程快照加载失败: {err}"
                ))],
            };
        };
        self.thread_cursor = Cursor {
            sequence: (snapshot.snapshot_sequence > 0).then_some(snapshot.snapshot_sequence),
            event_log_id: snapshot.event_log_id.clone(),
        };
        self.thread_cursor_thread = Some(thread_id.clone());
        self.history_cursor_thread = Some(thread_id.clone());
        self.history_cursor = snapshot
            .has_more_history
            .then(|| snapshot.history_cursor.clone())
            .flatten();
        Step {
            actions: vec![Action::SubscribeThread(thread_id.clone())],
            events: vec![ClientEvent::Thread {
                thread_id,
                item: ThreadStreamItem::Snapshot {
                    snapshot_sequence: snapshot.snapshot_sequence,
                    projection: snapshot.projection,
                    history_cursor: snapshot.history_cursor,
                    has_more_history: snapshot.has_more_history,
                    latest_local_turn_ordinal: snapshot.latest_local_turn_ordinal,
                    history_gap_cursor: snapshot.history_gap_cursor,
                    turn_items_omit_local_visible: snapshot.turn_items_omit_local_visible,
                },
            }],
        }
    }

    /// UI 触发「加载更早的对话」：只有当前线程有未消耗的历史游标才发请求。
    pub fn request_thread_history(&mut self) -> Step {
        let (Some(thread_id), Some(cursor)) =
            (self.active_thread.clone(), self.history_cursor.clone())
        else {
            return Step {
                actions: Vec::new(),
                events: Vec::new(),
            };
        };
        if self.history_cursor_thread.as_deref() != Some(thread_id.as_str()) {
            return Step {
                actions: Vec::new(),
                events: Vec::new(),
            };
        }
        Step {
            actions: vec![Action::FetchThreadHistoryPage { thread_id, cursor }],
            events: Vec::new(),
        }
    }

    /// history 分页结果：仅当游标仍有效（未被新快照替换）时推进游标并交给 UI 拼接。
    pub fn on_thread_history_page(
        &mut self,
        thread_id: String,
        cursor: String,
        page: Result<ThreadHistoryPage, String>,
    ) -> Step {
        if self.active_thread.as_deref() != Some(thread_id.as_str())
            || self.history_cursor_thread.as_deref() != Some(thread_id.as_str())
            || self.history_cursor.as_deref() != Some(cursor.as_str())
        {
            return Step {
                actions: Vec::new(),
                events: Vec::new(),
            };
        }
        let Ok(page) = page else {
            let err = page.unwrap_err();
            return Step {
                actions: Vec::new(),
                events: vec![ClientEvent::ThreadSyncError(format!(
                    "加载更早消息失败: {err}"
                ))],
            };
        };
        self.history_cursor = page
            .has_more_history
            .then(|| page.next_cursor.clone())
            .flatten();
        Step {
            actions: Vec::new(),
            events: vec![ClientEvent::ThreadHistoryPage { thread_id, page }],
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
                snapshot_sequence: 0,
                projects: Vec::new(),
                threads,
                archived_threads: Vec::new(),
            },
            resolved_repository_identity_roots: None,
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
            ClientEvent::Shell(ShellStreamItem::Snapshot {
                snapshot,
                resolved_repository_identity_roots: None,
            }) => {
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

    #[test]
    fn shell_snapshot_and_deltas_advance_cursor_monotonically() {
        let mut state = SupervisorState::new(Cursor::default());
        state.on_event(ClientEvent::Shell(ShellStreamItem::Snapshot {
            snapshot: t3_contracts::ShellSnapshot {
                event_log_id: Some("log-1".into()),
                snapshot_sequence: 355,
                projects: Vec::new(),
                threads: Vec::new(),
                archived_threads: Vec::new(),
            },
            resolved_repository_identity_roots: None,
        }));
        assert_eq!(state.cursor.sequence, Some(355));

        // 真实 server 的线程事件与 shell 事件会共用 sequence；较旧的 delta 不倒退游标。
        let step = state.on_event(ClientEvent::Shell(ShellStreamItem::ThreadUpdated {
            sequence: 355,
            location: "active".into(),
            thread: json!({"id": "t1"}),
        }));
        assert_eq!(state.cursor.sequence, Some(355));
        assert_eq!(step.events.len(), 1);

        state.on_event(ClientEvent::Shell(ShellStreamItem::ThreadPatched {
            sequence: 358,
            location: "active".into(),
            thread_id: "t1".into(),
            patch: json!({"status": "failed"}),
        }));
        assert_eq!(state.cursor.sequence, Some(358));
        state.on_event(ClientEvent::Shell(ShellStreamItem::Cursor {
            sequence: 360,
        }));
        state.on_event(ClientEvent::Shell(ShellStreamItem::ThreadRemoved {
            sequence: 359,
            location: "active".into(),
            thread_id: "t1".into(),
            deleted: Some(true),
        }));
        assert_eq!(state.cursor.sequence, Some(360));
    }

    #[test]
    fn thread_subscribe_uses_thread_cursor_only_after_snapshot_and_resets_on_switch() {
        let mut state = SupervisorState::new(Cursor {
            sequence: Some(355),
            event_log_id: Some("log-1".into()),
        });
        state.first_thread = Some("t1".into());
        let step = state.reconcile();
        assert_eq!(step.actions, vec![Action::SubscribeThread("t1".into())]);
        // 只有 shell 游标、尚未拿到线程快照：不能带 afterSequence，否则只回放增量看不到历史。
        assert_eq!(state.thread_subscribe_cursor(), Cursor::default());

        state.on_event(ClientEvent::Thread {
            thread_id: "t1".into(),
            item: ThreadStreamItem::Snapshot {
                snapshot_sequence: 120,
                projection: t3_contracts::ThreadProjection::default(),
                history_cursor: None,
                has_more_history: false,
                latest_local_turn_ordinal: None,
                history_gap_cursor: None,
                turn_items_omit_local_visible: false,
            },
        });
        assert_eq!(
            state.thread_subscribe_cursor(),
            Cursor {
                sequence: Some(120),
                event_log_id: Some("log-1".into()),
            }
        );

        // 重连保留线程游标，可以走增量恢复。
        state.on_reconnect();
        assert_eq!(
            state.reconcile().actions,
            vec![Action::SubscribeThread("t1".into())]
        );
        assert_eq!(state.thread_subscribe_cursor().sequence, Some(120));

        // 切到另一个线程：重置线程游标，回到完整快照。
        state.active_thread = Some("t2".into());
        assert_eq!(
            state.reconcile().actions,
            vec![
                Action::InterruptThread,
                Action::SubscribeThread("t2".into())
            ]
        );
        assert_eq!(state.thread_subscribe_cursor(), Cursor::default());

        // 旧线程的迟到事件不写入当前线程游标。
        state.on_event(ClientEvent::Thread {
            thread_id: "t1".into(),
            item: ThreadStreamItem::Synchronized {
                event_log_id: Some("log-old".into()),
            },
        });
        assert_eq!(state.thread_cursor.sequence, None);
        assert_eq!(state.thread_subscribe_cursor(), Cursor::default());

        // 当前线程的 synchronized 携带自己确认的 eventLogId；
        // 即使 shell 游标换了日志，线程恢复也优先使用线程游标里的 eventLogId。
        state.active_thread = Some("t2".into());
        state.reconcile();
        state.on_event(ClientEvent::Thread {
            thread_id: "t2".into(),
            item: ThreadStreamItem::Snapshot {
                snapshot_sequence: 200,
                projection: t3_contracts::ThreadProjection::default(),
                history_cursor: None,
                has_more_history: false,
                latest_local_turn_ordinal: None,
                history_gap_cursor: None,
                turn_items_omit_local_visible: false,
            },
        });
        state.on_event(ClientEvent::Thread {
            thread_id: "t2".into(),
            item: ThreadStreamItem::Synchronized {
                event_log_id: Some("log-thread".into()),
            },
        });
        assert_eq!(
            state.thread_subscribe_cursor(),
            Cursor {
                sequence: Some(200),
                event_log_id: Some("log-thread".into()),
            }
        );
    }

    #[test]
    fn cold_open_http_thread_snapshot_advances_cursor_and_subscribes() {
        let mut state = SupervisorState::new(Cursor::default());
        state.active_thread = Some("t1".into());
        let step = state.reconcile();
        assert_eq!(step.actions, vec![Action::SubscribeThread("t1".into())]);
        assert_eq!(state.subscribed_thread.as_deref(), Some("t1"));

        let step = state.on_http_thread_snapshot(
            "t1".into(),
            Ok(t3_contracts::HttpThreadSnapshot {
                snapshot_sequence: 42,
                event_log_id: Some("log-t1".into()),
                projection: t3_contracts::ThreadProjection::default(),
                history_cursor: Some("before-42".into()),
                has_more_history: true,
                latest_local_turn_ordinal: None,
                history_gap_cursor: None,
                turn_items_omit_local_visible: false,
            }),
        );
        assert_eq!(step.actions, vec![Action::SubscribeThread("t1".into())]);
        assert_eq!(step.events.len(), 1);
        assert_eq!(
            state.thread_subscribe_cursor(),
            Cursor {
                sequence: Some(42),
                event_log_id: Some("log-t1".into()),
            }
        );
        assert_eq!(state.history_cursor.as_deref(), Some("before-42"));
        let step = state.request_thread_history();
        assert_eq!(
            step.actions,
            vec![Action::FetchThreadHistoryPage {
                thread_id: "t1".into(),
                cursor: "before-42".into()
            }]
        );
        let step = state.on_thread_history_page(
            "t1".into(),
            "before-42".into(),
            Ok(t3_contracts::ThreadHistoryPage {
                snapshot_sequence: 42,
                items: vec![],
                next_cursor: Some("before-10".into()),
                has_more_history: true,
                subagents: vec![],
                messages: vec![],
            }),
        );
        assert_eq!(state.history_cursor.as_deref(), Some("before-10"));
        assert!(matches!(
            step.events.as_slice(),
            [ClientEvent::ThreadHistoryPage { .. }]
        ));
    }

    #[test]
    fn decode_failure_forces_full_resubscribe_and_caps_retries() {
        let mut state = SupervisorState::new(Cursor::default());
        state.active_thread = Some("t1".into());
        state.reconcile();
        state.on_event(ClientEvent::Thread {
            thread_id: "t1".into(),
            item: ThreadStreamItem::Snapshot {
                snapshot_sequence: 42,
                projection: t3_contracts::ThreadProjection::default(),
                history_cursor: None,
                has_more_history: false,
                latest_local_turn_ordinal: None,
                history_gap_cursor: None,
                turn_items_omit_local_visible: false,
            },
        });

        for _ in 0..SupervisorState::MAX_THREAD_RESYNCS {
            let step = state.on_event(ClientEvent::ThreadDecodeFailed {
                thread_id: "t1".into(),
                error: "invalid type: null".into(),
            });
            assert_eq!(
                step.actions,
                vec![Action::ResubscribeThread {
                    thread_id: "t1".into()
                }]
            );
            assert_eq!(state.thread_cursor, Cursor::default());
        }
        let step = state.on_event(ClientEvent::ThreadDecodeFailed {
            thread_id: "t1".into(),
            error: "invalid type: null".into(),
        });
        assert!(step.actions.is_empty());
        assert!(matches!(
            step.events.as_slice(),
            [ClientEvent::ThreadSyncError(msg)] if msg.contains("已重试")
        ));
    }
}
