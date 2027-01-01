//! 线程时间线的领域状态：消费 `subscribeThread` 快照、事件与文本增量。
//!
//! 对齐官方 `orchestrationV2Projection.ts` 的最小子集：
//! - 快照直接替换 `visibleTurnItems`；
//! - `turn-item.updated` 按 `sourceItemId` 做 upsert（实时出现新消息/错误卡片）；
//! - `text-delta` 只在 `offset` 与当前 UTF-16 长度一致时追加（与 server 的 JS
//!   `string.length` 对齐），`done: true` 结束 streaming；不匹配则忽略该增量，避免破坏文本；
//! - 未知/无关事件不进入时间线。

use serde_json::Value;
use t3_contracts::{ProjectedTurnItem, ThreadStreamItem, TurnItem};

#[derive(Clone, Debug, Default)]
pub struct TimelineState {
    pub items: Vec<ProjectedTurnItem>,
}

impl TimelineState {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn reset(&mut self, items: Vec<ProjectedTurnItem>) {
        self.items = items;
    }

    pub fn clear(&mut self) {
        self.items.clear();
    }

    /// 将 history 分页中的更旧行按 `position` 升序拼接到时间线头部并去重。
    pub fn prepend_history_page(&mut self, page: &t3_contracts::ThreadHistoryPage) -> bool {
        let mut seen: std::collections::HashSet<String> = self
            .items
            .iter()
            .map(|row| row.source_item_id.clone())
            .collect();
        let mut older: Vec<ProjectedTurnItem> = page
            .items
            .iter()
            .filter(|row| seen.insert(row.source_item_id.clone()))
            .cloned()
            .collect();
        if older.is_empty() {
            return false;
        }
        older.sort_by_key(|row| row.position);
        older.append(&mut self.items);
        self.items = older;
        true
    }

    /// 消费一条线程流项；返回是否改动了可见时间线。
    pub fn apply_stream_item(&mut self, item: &ThreadStreamItem) -> bool {
        match item {
            ThreadStreamItem::Snapshot { projection, .. } => {
                self.items = projection.visible_turn_items.clone();
                true
            }
            ThreadStreamItem::Event { event, .. } => self.apply_event(event),
            ThreadStreamItem::TextDelta {
                target,
                id,
                mirror_item_id,
                offset,
                chunk,
                done,
                ..
            } => self.apply_text_delta(
                target,
                id,
                mirror_item_id.as_deref(),
                *offset,
                chunk,
                done == &Some(true),
            ),
            ThreadStreamItem::Synchronized { .. }
            | ThreadStreamItem::Cursor { .. }
            | ThreadStreamItem::SnapshotRequired
            | ThreadStreamItem::Other => false,
        }
    }

    /// 处理 domain event；当前只处理会改变时间线的 `turn-item.updated`。
    pub fn apply_event(&mut self, event: &Value) -> bool {
        if event.get("type").and_then(Value::as_str) != Some("turn-item.updated") {
            return false;
        }
        let Some(payload) = event.get("payload") else {
            return false;
        };
        self.upsert_payload(payload)
    }

    fn upsert_payload(&mut self, payload: &Value) -> bool {
        let Some(id) = payload
            .get("id")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
        else {
            return false;
        };
        let Ok(item) = serde_json::from_value::<TurnItem>(payload.clone()) else {
            return false;
        };
        if !item.is_known() {
            return false;
        }
        if let Some(existing) = self.items.iter_mut().find(|e| e.source_item_id == id) {
            existing.item = item;
            return true;
        }
        let position = self
            .items
            .iter()
            .map(|e| e.position)
            .max()
            .map_or(0, |p| p + 1);
        self.items.push(ProjectedTurnItem {
            position,
            visibility: "local".into(),
            source_item_id: id.to_owned(),
            created_at_ms: None,
            item,
        });
        true
    }

    fn apply_text_delta(
        &mut self,
        target: &str,
        id: &str,
        mirror_item_id: Option<&str>,
        offset: usize,
        chunk: &str,
        done: bool,
    ) -> bool {
        let index = match target {
            "turn-item" => self.items.iter().position(|e| e.source_item_id == id),
            "message" => mirror_item_id
                .and_then(|mid| self.items.iter().position(|e| e.source_item_id == mid))
                .or_else(|| {
                    self.items.iter().position(|e| {
                        matches!(
                            &e.item,
                            TurnItem::AssistantMessage { message_id, .. } if message_id == id
                        )
                    })
                }),
            "plan" => mirror_item_id
                .and_then(|mid| self.items.iter().position(|e| e.source_item_id == mid))
                .or_else(|| {
                    self.items.iter().position(|e| {
                        matches!(
                            &e.item,
                            TurnItem::ProposedPlan { plan_id, .. } if plan_id == id
                        )
                    })
                }),
            _ => None,
        };
        let Some(index) = index else {
            return false;
        };
        let item = &mut self.items[index].item;
        let text = match item {
            TurnItem::AssistantMessage { text, .. } | TurnItem::Reasoning { text, .. } => text,
            TurnItem::ProposedPlan { markdown, .. } => markdown,
            _ => return false,
        };
        // server 的 offset 是 JS 字符串长度（UTF-16 code units），不是字节数。
        if text.encode_utf16().count() != offset {
            return false;
        }
        text.push_str(chunk);
        if done {
            item.stop_streaming();
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use t3_contracts::ThreadProjection;

    fn item(id: &str, item: Value) -> ProjectedTurnItem {
        ProjectedTurnItem {
            position: 0,
            visibility: "local".into(),
            source_item_id: id.into(),
            created_at_ms: None,
            item: serde_json::from_value(item).unwrap(),
        }
    }

    #[test]
    fn snapshot_replaces_visible_items_and_turn_item_updated_upserts() {
        let mut timeline = TimelineState::new();
        timeline.apply_stream_item(&ThreadStreamItem::Snapshot {
            snapshot_sequence: 3,
            projection: ThreadProjection {
                thread: json!({"id": "t1"}),
                visible_turn_items: vec![item("i1", json!({"type": "user_message", "text": "hi"}))],
                turn_items: Vec::new(),
            },
            history_cursor: None,
            has_more_history: false,
            latest_local_turn_ordinal: None,
            history_gap_cursor: None,
            turn_items_omit_local_visible: false,
        });
        assert_eq!(timeline.items.len(), 1);

        // 实时收到用户消息（真实 server 事件 payload 形如 turn-item:message:...）。
        let changed = timeline.apply_event(&json!({
            "type": "turn-item.updated",
            "payload": {
                "id": "i2",
                "ordinal": 15000001,
                "status": "completed",
                "type": "user_message",
                "text": "real time"
            }
        }));
        assert!(changed);
        assert_eq!(timeline.items.len(), 2);
        assert_eq!(timeline.items[1].source_item_id, "i2");
        assert_eq!(timeline.items[1].item.body(), "real time");

        // 同一 id 的事件替换而不是重复追加。
        timeline.apply_event(&json!({
            "type": "turn-item.updated",
            "payload": {"id": "i2", "type": "user_message", "text": "edited"}
        }));
        assert_eq!(timeline.items.len(), 2);
        assert_eq!(timeline.items[1].item.body(), "edited");

        // 非 turn-item 事件与未知 item 类型不进时间线。
        assert!(!timeline.apply_event(&json!({"type": "run.updated", "payload": {}})));
        assert!(!timeline.apply_event(&json!({
            "type": "turn-item.updated",
            "payload": {"id": "i3", "type": "future_unknown"}
        })));
        assert_eq!(timeline.items.len(), 2);
    }

    #[test]
    fn text_delta_appends_at_utf16_offset_and_finishes_streaming() {
        let mut timeline = TimelineState::new();
        timeline.reset(vec![item(
            "i1",
            json!({"type": "assistant_message", "messageId": "m1", "text": "", "streaming": true}),
        )]);

        // target=turn-item：UTF-16 offset 对中文/emoji 也要匹配。
        assert!(timeline.apply_stream_item(&ThreadStreamItem::TextDelta {
            sequence: 1,
            target: "turn-item".into(),
            id: "i1".into(),
            mirror_item_id: None,
            offset: 0,
            chunk: "你好".into(),
            done: None,
        }));
        assert_eq!(timeline.items[0].item.body(), "你好");

        // offset 不匹配的 delta 被忽略，不破坏现有文本。
        assert!(!timeline.apply_stream_item(&ThreadStreamItem::TextDelta {
            sequence: 2,
            target: "turn-item".into(),
            id: "i1".into(),
            mirror_item_id: None,
            offset: 1,
            chunk: "X".into(),
            done: None,
        }));
        assert_eq!(timeline.items[0].item.body(), "你好");

        // message target 通过 mirrorItemId 找到镜像 turn item，done 结束 streaming。
        assert!(timeline.apply_stream_item(&ThreadStreamItem::TextDelta {
            sequence: 3,
            target: "message".into(),
            id: "m1".into(),
            mirror_item_id: Some("i1".into()),
            offset: 2,
            chunk: "!".into(),
            done: Some(true),
        }));
        assert_eq!(timeline.items[0].item.body(), "你好!");
        match &timeline.items[0].item {
            TurnItem::AssistantMessage { streaming, .. } => assert!(!*streaming),
            other => panic!("unexpected item: {other:?}"),
        }
    }
}
