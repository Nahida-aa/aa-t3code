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

/// 时间线左侧轮次导航条的一个条目（一个用户消息/轮次）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TimelineMinimapItem {
    /// 用户消息行的稳定 key（与 `TimelineRow::dom_key()` 一致）。
    pub id: String,
    /// 在 `TimelineRow` 列表中的索引，用于跳转。
    pub row_index: usize,
    pub user_text: String,
    /// 该轮最后一个非空助手回复的文本，供悬停/无障碍预览。
    pub assistant_text: Option<String>,
}

/// 对齐 t3code `deriveTimelineMinimapItems`：
/// 只为用户消息行生成导航标记，并收集该轮最后一个非空助手回复。
pub fn derive_timeline_minimap_items(rows: &[TimelineRow]) -> Vec<TimelineMinimapItem> {
    let mut items = Vec::new();
    for (row_index, row) in rows.iter().enumerate() {
        if row.kind != TimelineRowKind::UserMessage {
            continue;
        }
        let user_text = match &row.item {
            TurnItem::UserMessage { text } => text.clone(),
            _ => String::new(),
        };
        let mut assistant_text = None;
        for next in rows.iter().skip(row_index + 1) {
            if next.kind == TimelineRowKind::UserMessage {
                break;
            }
            if next.kind == TimelineRowKind::AssistantMessage
                && let TurnItem::AssistantMessage { text, .. } = &next.item
                && !text.trim().is_empty()
            {
                assistant_text = Some(text.clone());
            }
        }
        items.push(TimelineMinimapItem {
            id: row.dom_key(),
            row_index,
            user_text,
            assistant_text,
        });
    }
    items
}

/// t3code `TIMELINE_MINIMAP_ITEM_SPACING`：相邻导航标记间距 8pt。
pub const TIMELINE_MINIMAP_ITEM_SPACING: f32 = 8.0;
/// 导航条最大高度（t3code 为 `max(4rem, calc(100% - 14.75rem))`，这里取固定上限）。
pub const TIMELINE_MINIMAP_MAX_HEIGHT: f32 = 360.0;

/// 对齐 t3code `resolveTimelineMinimapHeightStyle`：`max(1, (n-1)*8)`，并限制最大高度。
pub fn timeline_minimap_rail_height(item_count: usize) -> f32 {
    if item_count == 0 {
        return 0.0;
    }
    (((item_count - 1) as f32) * TIMELINE_MINIMAP_ITEM_SPACING)
        .clamp(1.0, TIMELINE_MINIMAP_MAX_HEIGHT)
}

/// 对齐 t3code `resolveTimelineMinimapTopPercent`：返回标记在 rail 内的顶部偏移（0..=rail_height）。
pub fn timeline_minimap_mark_top(index: usize, item_count: usize, rail_height: f32) -> f32 {
    if item_count <= 1 {
        return 0.0;
    }
    let clamped = index.min(item_count - 1) as f32;
    clamped / (item_count - 1) as f32 * rail_height
}

/// t3code `TimelineMinimap.tsx` 的 `w-6`（24pt 基础条宽）。
pub const TIMELINE_MINIMAP_STRIP_WIDTH: f32 = 24.0;

/// 未悬停时 `activeIndex = null` → `activeDistance = null`，所有条落到
/// `scale-x-[0.333]`（上游 `TimelineMinimap.tsx:370-376`），即 7.992pt 最小宽度。
pub const TIMELINE_MINIMAP_IDLE_STRIP_WIDTH: f32 =
    TIMELINE_MINIMAP_STRIP_WIDTH * TIMELINE_MINIMAP_STRIP_SCALE_FAR;

const TIMELINE_MINIMAP_STRIP_SCALE_FAR: f32 = 0.333;

/// 对齐 `TimelineMinimap.tsx:376-384` 的 fisheye 宽度比例：
/// 激活条 1.0，相邻 0.667，次相邻 0.417，其余 0.333。
fn timeline_minimap_strip_scale(active_distance: usize) -> f32 {
    match active_distance {
        0 => 1.0,
        1 => 0.667,
        2 => 0.417,
        _ => TIMELINE_MINIMAP_STRIP_SCALE_FAR,
    }
}

/// 对齐 `TimelineMinimap.tsx:376-384` 的 fisheye 宽度：
/// 激活条 24pt，相邻 16pt（0.667），次相邻 10pt（0.417），其余 8pt（0.333）。
pub fn timeline_minimap_strip_width(active_distance: usize) -> f32 {
    TIMELINE_MINIMAP_STRIP_WIDTH * timeline_minimap_strip_scale(active_distance)
}

/// 高亮程度随条宽线性递进：上游激活条 `muted/60`、其余 `muted/25`，
/// 以最小宽度比例 0.333 为下界、1.0 为上界线性插值，使相邻条平滑过渡。
pub fn timeline_minimap_strip_alpha(active_distance: usize) -> f32 {
    let scale = timeline_minimap_strip_scale(active_distance);
    let t = ((scale - 0.333) / (1.0 - 0.333)).clamp(0.0, 1.0);
    0.25 + t * (0.60 - 0.25)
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

    #[test]
    fn minimap_marks_only_user_turns_and_tracks_final_assistant_reply() {
        let items = vec![
            projected(
                "u1",
                0,
                TurnItem::UserMessage {
                    text: "first".into(),
                },
            ),
            projected(
                "a1",
                1,
                TurnItem::AssistantMessage {
                    message_id: "m1".into(),
                    text: "draft".into(),
                    streaming: false,
                },
            ),
            projected(
                "a2",
                2,
                TurnItem::AssistantMessage {
                    message_id: "m2".into(),
                    text: "final".into(),
                    streaming: false,
                },
            ),
            projected(
                "u2",
                3,
                TurnItem::UserMessage {
                    text: "second".into(),
                },
            ),
        ];
        let rows = derive_timeline_rows(&items);
        let marks = derive_timeline_minimap_items(&rows);
        assert_eq!(marks.len(), 2);
        assert_eq!(marks[0].id, "turn-item-u1");
        assert_eq!(marks[0].row_index, 0);
        assert_eq!(marks[0].user_text, "first");
        assert_eq!(marks[0].assistant_text.as_deref(), Some("final"));
        assert_eq!(marks[1].row_index, 3);
        assert_eq!(marks[1].assistant_text, None);
    }

    #[test]
    fn minimap_rail_height_and_mark_positions_follow_spacing() {
        assert_eq!(timeline_minimap_rail_height(0), 0.0);
        assert_eq!(timeline_minimap_rail_height(1), 1.0);
        assert_eq!(timeline_minimap_rail_height(2), 8.0);
        assert_eq!(timeline_minimap_rail_height(10), 72.0);
        assert_eq!(timeline_minimap_mark_top(0, 1, 1.0), 0.0);
        assert_eq!(timeline_minimap_mark_top(0, 3, 16.0), 0.0);
        assert_eq!(timeline_minimap_mark_top(1, 3, 16.0), 8.0);
        assert_eq!(timeline_minimap_mark_top(2, 3, 16.0), 16.0);
    }

    #[test]
    fn minimap_strip_width_narrows_with_distance_from_active() {
        let widths: Vec<f32> = (0..5).map(timeline_minimap_strip_width).collect();
        for (actual, expected) in widths.iter().zip([24.0, 16.008, 10.008, 7.992, 7.992]) {
            assert!((actual - expected).abs() < 0.001, "{actual} vs {expected}");
        }
    }

    #[test]
    fn minimap_strip_alpha_ramps_with_width() {
        let alphas: Vec<f32> = (0..5).map(timeline_minimap_strip_alpha).collect();
        assert!((alphas[0] - 0.60).abs() < 0.001);
        assert!((alphas[1] - 0.425).abs() < 0.001);
        assert!((alphas[2] - 0.294).abs() < 0.001);
        assert!((alphas[3] - 0.25).abs() < 0.001);
        assert!(alphas[0] > alphas[1] && alphas[1] > alphas[2] && alphas[2] > alphas[3]);
        assert_eq!(alphas[3], alphas[4]);
    }

    #[test]
    fn minimap_idle_strip_width_is_minimum_scale() {
        assert!((TIMELINE_MINIMAP_IDLE_STRIP_WIDTH - 7.992).abs() < 0.001);
        assert!(
            (TIMELINE_MINIMAP_IDLE_STRIP_WIDTH - timeline_minimap_strip_width(3)).abs() < 0.001
        );
    }
}
