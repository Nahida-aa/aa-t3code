//! 时间线行派生（对齐 t3code `MessagesTimeline.logic.ts` 的最小核心）。
//!
//! 把运行时投影出的 `ProjectedTurnItem` 归一化为带稳定 id 与行类型的视图行：
//! - 行类型决定时间线行组件与样式（用户/助手消息、思考、计划、工具工作项、错误等）；
//! - 稳定 id 用于列表 key，避免流式条目重排导致整行重建；
//! - 连续用户消息标记 `grouped_with_previous/next`，供 UI 收紧行间距。

use std::collections::HashSet;

use t3_contracts::{ProjectedTurnItem, TurnItem};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TimelineRowKind {
    UserMessage,
    AssistantMessage,
    Reasoning,
    ProposedPlan,
    TodoList,
    FileChange,
    CommandExecution,
    Notification,
    SystemNotice,
    Error,
    Other,
}

impl TimelineRowKind {
    pub fn from_item(item: &TurnItem) -> Self {
        match item {
            TurnItem::UserMessage { .. } => Self::UserMessage,
            TurnItem::AssistantMessage { .. } => Self::AssistantMessage,
            TurnItem::Reasoning { .. } => Self::Reasoning,
            TurnItem::ProposedPlan { .. } => Self::ProposedPlan,
            TurnItem::TodoList { .. } => Self::TodoList,
            TurnItem::FileChange { .. } => Self::FileChange,
            TurnItem::CommandExecution { .. } => Self::CommandExecution,
            TurnItem::Notification { .. } => Self::Notification,
            TurnItem::SystemNotice { .. } => Self::SystemNotice,
            TurnItem::Error { .. } => Self::Error,
            TurnItem::Other => Self::Other,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::UserMessage => "You",
            Self::AssistantMessage => "Assistant",
            Self::Reasoning => "Thought",
            Self::ProposedPlan => "Plan",
            Self::TodoList => "Todo",
            Self::FileChange => "File change",
            Self::CommandExecution => "Command",
            Self::Notification => "Notice",
            Self::SystemNotice => "System",
            Self::Error => "Error",
            Self::Other => "Item",
        }
    }

    /// 工具过程类行（思考/待办/文件变更/命令），后续可折叠为 work group。
    pub fn is_work(self) -> bool {
        matches!(
            self,
            Self::Reasoning | Self::TodoList | Self::FileChange | Self::CommandExecution
        )
    }

    pub fn is_message(self) -> bool {
        matches!(self, Self::UserMessage | Self::AssistantMessage)
    }
}

#[derive(Clone, Debug)]
pub struct TimelineRow {
    /// 稳定行 id（UI key 使用 `turn-item-{id}`）。
    pub id: String,
    pub position: u64,
    pub kind: TimelineRowKind,
    pub item: TurnItem,
    pub streaming: bool,
    pub grouped_with_previous: bool,
    pub grouped_with_next: bool,
}

impl TimelineRow {
    pub fn label(&self) -> &'static str {
        self.kind.label()
    }

    pub fn markdown(&self) -> String {
        self.item.markdown()
    }

    /// 渲染层稳定 key：统一带 `turn-item-` 前缀，并去掉 source id 自带的同义前缀，
    /// 避免出现 `turn-item-turn-item:...`。
    pub fn dom_key(&self) -> String {
        let stripped = self
            .id
            .strip_prefix("turn-item:")
            .or_else(|| self.id.strip_prefix("turn-item-"))
            .unwrap_or(self.id.as_str());
        format!("turn-item-{stripped}")
    }
}

pub fn derive_timeline_rows(items: &[ProjectedTurnItem]) -> Vec<TimelineRow> {
    let mut seen = HashSet::new();
    let mut rows: Vec<TimelineRow> = items
        .iter()
        .enumerate()
        .map(|(idx, projected)| {
            let base = if projected.source_item_id.is_empty() {
                format!("{}-{idx}", projected.position)
            } else {
                projected.source_item_id.clone()
            };
            let mut id = base.clone();
            let mut suffix = 1;
            while !seen.insert(id.clone()) {
                id = format!("{base}-{suffix}");
                suffix += 1;
            }
            TimelineRow {
                id,
                position: projected.position,
                kind: TimelineRowKind::from_item(&projected.item),
                streaming: is_streaming(&projected.item),
                item: projected.item.clone(),
                grouped_with_previous: false,
                grouped_with_next: false,
            }
        })
        .collect();

    for idx in 1..rows.len() {
        if rows[idx].kind == TimelineRowKind::UserMessage
            && rows[idx - 1].kind == TimelineRowKind::UserMessage
        {
            rows[idx].grouped_with_previous = true;
            rows[idx - 1].grouped_with_next = true;
        }
    }
    rows
}

fn is_streaming(item: &TurnItem) -> bool {
    matches!(
        item,
        TurnItem::AssistantMessage {
            streaming: true,
            ..
        } | TurnItem::Reasoning {
            streaming: true,
            ..
        } | TurnItem::ProposedPlan {
            streaming: true,
            ..
        }
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn projected(id: &str, position: u64, item: TurnItem) -> ProjectedTurnItem {
        ProjectedTurnItem {
            position,
            visibility: "local".into(),
            source_item_id: id.into(),
            item,
        }
    }

    #[test]
    fn classifies_every_turn_item_kind_and_label() {
        let items = vec![
            projected("u", 0, TurnItem::UserMessage { text: "hi".into() }),
            projected(
                "a",
                1,
                TurnItem::AssistantMessage {
                    message_id: "m".into(),
                    text: "hello".into(),
                    streaming: true,
                },
            ),
            projected(
                "r",
                2,
                TurnItem::Reasoning {
                    text: "thinking".into(),
                    streaming: false,
                },
            ),
            projected(
                "p",
                3,
                TurnItem::ProposedPlan {
                    plan_id: "plan".into(),
                    markdown: "- step".into(),
                    streaming: false,
                },
            ),
            projected("t", 4, TurnItem::TodoList { steps: vec![] }),
            projected(
                "f",
                5,
                TurnItem::FileChange {
                    file_name: "a.rs".into(),
                    additions: Some(1),
                    deletions: Some(0),
                    diff_str: None,
                },
            ),
            projected(
                "c",
                6,
                TurnItem::CommandExecution {
                    input: "cargo test".into(),
                },
            ),
            projected(
                "n",
                7,
                TurnItem::Notification {
                    title: "T".into(),
                    body: "B".into(),
                },
            ),
            projected(
                "s",
                8,
                TurnItem::SystemNotice {
                    message: "sys".into(),
                    level: "info".into(),
                },
            ),
            projected(
                "e",
                9,
                TurnItem::Error {
                    title: "Err".into(),
                    message: "broken".into(),
                    failure: serde_json::Value::Null,
                },
            ),
            projected("o", 10, TurnItem::Other),
        ];
        let rows = derive_timeline_rows(&items);
        let kinds: Vec<_> = rows.iter().map(|r| r.kind).collect();
        assert_eq!(
            kinds,
            vec![
                TimelineRowKind::UserMessage,
                TimelineRowKind::AssistantMessage,
                TimelineRowKind::Reasoning,
                TimelineRowKind::ProposedPlan,
                TimelineRowKind::TodoList,
                TimelineRowKind::FileChange,
                TimelineRowKind::CommandExecution,
                TimelineRowKind::Notification,
                TimelineRowKind::SystemNotice,
                TimelineRowKind::Error,
                TimelineRowKind::Other,
            ]
        );
        assert_eq!(rows[0].label(), "You");
        assert_eq!(rows[1].label(), "Assistant");
        assert!(rows[2].kind.is_work());
        assert!(rows[0].kind.is_message());
        assert!(rows[1].streaming);
        assert!(!rows[2].streaming);
    }

    #[test]
    fn keeps_stable_ids_and_dedupes_missing_or_duplicate_source_ids() {
        let items = vec![
            projected("same", 0, TurnItem::UserMessage { text: "a".into() }),
            projected("", 4, TurnItem::UserMessage { text: "b".into() }),
            projected("same", 2, TurnItem::UserMessage { text: "c".into() }),
        ];
        let rows = derive_timeline_rows(&items);
        assert_eq!(rows[0].id, "same");
        assert_eq!(rows[0].dom_key(), "turn-item-same");
        assert_eq!(rows[1].id, "4-1");
        assert_eq!(rows[2].id, "same-1");
    }

    #[test]
    fn dom_key_strips_duplicate_turn_item_prefix() {
        let items = vec![
            projected(
                "turn-item:message:abc",
                0,
                TurnItem::UserMessage { text: "a".into() },
            ),
            projected(
                "turn-item-demo",
                1,
                TurnItem::UserMessage { text: "b".into() },
            ),
        ];
        let rows = derive_timeline_rows(&items);
        assert_eq!(rows[0].dom_key(), "turn-item-message:abc");
        assert_eq!(rows[1].dom_key(), "turn-item-demo");
    }

    #[test]
    fn marks_consecutive_user_messages_as_grouped() {
        let items = vec![
            projected("u1", 0, TurnItem::UserMessage { text: "a".into() }),
            projected("u2", 1, TurnItem::UserMessage { text: "b".into() }),
            projected(
                "a",
                2,
                TurnItem::AssistantMessage {
                    message_id: "m".into(),
                    text: "ok".into(),
                    streaming: false,
                },
            ),
            projected("u3", 3, TurnItem::UserMessage { text: "c".into() }),
        ];
        let rows = derive_timeline_rows(&items);
        assert!(rows[0].grouped_with_next);
        assert!(rows[1].grouped_with_previous);
        assert!(!rows[1].grouped_with_next);
        assert!(!rows[3].grouped_with_previous);
    }
}
