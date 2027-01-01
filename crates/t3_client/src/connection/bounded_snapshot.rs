//! 对齐上游 `packages/shared/src/orchestrationV2BoundedSnapshot.ts` 与
//! `orchestrationV2DedupedBodies.ts` 的 `boundedSnapshotProjection` /
//! `restoreHistoryPageBodies`：解码前恢复 `turnItemsOmitLocalVisible` 省略的
//! 本地可见 turnItems，以及 history 分页中被去重省略的正文。

use std::collections::HashMap;

use serde_json::{Map, Value};

fn is_local_timeline_row(thread_id: Option<&str>, row: &Map<String, Value>) -> bool {
    row.get("visibility").and_then(Value::as_str) == Some("local")
        || thread_id.is_some_and(|id| row.get("sourceThreadId").and_then(Value::as_str) == Some(id))
}

/// 与上游 `restoreLocalVisibleTurnItems` 一致：把 `visibleTurnItems` 中本地行的
/// `item` 按顺序放回 `projection.turnItems` 头部。
pub fn restore_local_visible_turn_items(projection: &mut Map<String, Value>) {
    let Some(thread_id) = projection
        .get("thread")
        .and_then(|t| t.get("id"))
        .and_then(Value::as_str)
        .map(str::to_owned)
    else {
        return;
    };
    let Some(rows) = projection
        .get("visibleTurnItems")
        .and_then(Value::as_array)
        .cloned()
    else {
        return;
    };
    let Some(turn_items) = projection
        .get_mut("turnItems")
        .and_then(Value::as_array_mut)
    else {
        return;
    };
    let local: Vec<Value> = rows
        .iter()
        .filter_map(|row| row.as_object())
        .filter(|row| is_local_timeline_row(Some(&thread_id), row))
        .filter_map(|row| row.get("item").cloned())
        .collect();
    if local.is_empty() {
        return;
    }
    let mut restored = local;
    restored.append(turn_items);
    *turn_items = restored;
}

fn restore_from(
    item: &mut Map<String, Value>,
    omit_flag: &str,
    value_key: &str,
    id_key: &str,
    index: &HashMap<String, Value>,
) {
    if item.get(omit_flag).and_then(Value::as_bool) != Some(true) {
        return;
    }
    let Some(id) = item.get(id_key).and_then(Value::as_str) else {
        return;
    };
    let Some(value) = index.get(id) else {
        return;
    };
    item.insert(value_key.to_owned(), value.clone());
    item.remove(omit_flag);
}

/// 原地恢复有界快照中 `turnItemsOmitLocalVisible` 省略的 turnItems 及去重正文。
pub fn restore_bounded_snapshot(value: &mut Value) {
    // 上游 `boundedSnapshotProjection` 依赖对象 identity：先恢复本地可见 turnItems，
    // 再 restoreSnapshotBodies 会同时更新被前置到 turnItems 的同一对象。Rust 的
    // Value 无 identity，因此先恢复 `visibleTurnItems` 的正文，再前置其副本，结果等价。
    crate::connection::deduped_bodies::restore_snapshot_bodies(value);
    let has_top_level_projection = value.get("projection").is_some();
    let container = if has_top_level_projection {
        &mut *value
    } else {
        let Some(snapshot) = value.get_mut("snapshot") else {
            return;
        };
        snapshot
    };
    if container
        .get("turnItemsOmitLocalVisible")
        .and_then(Value::as_bool)
        == Some(true)
    {
        if let Some(projection) = container
            .get_mut("projection")
            .and_then(Value::as_object_mut)
        {
            restore_local_visible_turn_items(projection);
        }
        container
            .as_object_mut()
            .map(|obj| obj.remove("turnItemsOmitLocalVisible"));
    }
}

/// 对齐上游 `restoreHistoryPageBodies`：history 分页的 `items[].item` 正文可能
/// 被去重省略，按同页的 `messages` / `subagents` 记录恢复。
pub fn restore_history_page_bodies(value: &mut Value) {
    let Some(page) = value.as_object_mut() else {
        return;
    };
    let mut messages = HashMap::new();
    if let Some(records) = page.get("messages").and_then(Value::as_array) {
        for record in records {
            if let (Some(id), Some(text)) = (
                record.get("id").and_then(Value::as_str),
                record.get("text").cloned(),
            ) {
                messages.insert(id.to_owned(), text);
            }
        }
    }
    let mut subagent_prompts = HashMap::new();
    let mut subagent_results = HashMap::new();
    if let Some(records) = page.get("subagents").and_then(Value::as_array) {
        for record in records {
            if let Some(id) = record.get("id").and_then(Value::as_str) {
                if let Some(prompt) = record.get("prompt").cloned() {
                    subagent_prompts.insert(id.to_owned(), prompt);
                }
                if let Some(result) = record.get("result").cloned() {
                    subagent_results.insert(id.to_owned(), result);
                }
            }
        }
    }
    if messages.is_empty() && subagent_prompts.is_empty() && subagent_results.is_empty() {
        return;
    }
    let Some(rows) = page.get_mut("items").and_then(Value::as_array_mut) else {
        return;
    };
    for row in rows.iter_mut() {
        let Some(item) = row.get_mut("item").and_then(Value::as_object_mut) else {
            continue;
        };
        restore_from(item, "textOmitted", "text", "messageId", &messages);
        restore_from(
            item,
            "promptOmitted",
            "prompt",
            "subagentId",
            &subagent_prompts,
        );
        restore_from(
            item,
            "resultOmitted",
            "result",
            "subagentId",
            &subagent_results,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn restores_local_visible_turn_items_before_deduped_bodies() {
        let mut value = json!({
            "kind": "snapshot",
            "snapshotSequence": 12,
            "turnItemsOmitLocalVisible": true,
            "projection": {
                "thread": {"id": "t1"},
                "messages": [{"id": "m1", "text": "restored body"}],
                "visibleTurnItems": [
                    {"visibility": "local", "sourceItemId": "i1", "item": {
                        "type": "assistant_message", "messageId": "m1",
                        "text": "", "textOmitted": true
                    }},
                    {"visibility": "inherited", "sourceItemId": "i2", "item": {
                        "type": "user_message", "text": "inherited"
                    }}
                ],
                "turnItems": [
                    {"type": "user_message", "text": "older"}
                ]
            }
        });
        restore_bounded_snapshot(&mut value);
        let items = value["projection"]["turnItems"].as_array().unwrap();
        assert_eq!(items.len(), 2);
        assert_eq!(items[0]["text"], "restored body");
        assert!(items[0].get("textOmitted").is_none());
        assert_eq!(items[1]["text"], "older");
    }

    /// 生产 3773 server 真实有界快照形态：紧凑 ID 表 + `turnItemsOmitLocalVisible`
    /// + 去重正文 + `notification.title: null`。三步解码必须产出完整可见时间线。
    #[test]
    fn production_compact_bounded_snapshot_decodes_into_timeline() {
        let mut value = json!({
            "kind": "snapshot",
            "snapshotSequence": 1778,
            "hasMoreHistory": true,
            "historyCursor": "eyJ2IjoxfQ",
            "turnItemsOmitLocalVisible": true,
            "ids": ["thread:subagent:1", "msg:1", "item:1", "item:2"],
            "projection": {
                "thread": {"id": 0},
                "messages": [{"id": 1, "text": "hello from production"}],
                "visibleTurnItems": [
                    {"position": 0, "visibility": "local", "sourceThreadId": 0, "sourceItemId": 2,
                     "item": {"id": 2, "type": "assistant_message", "messageId": 1,
                              "textOmitted": true, "text": ""}},
                    {"position": 1, "visibility": "local", "sourceThreadId": 0, "sourceItemId": 3,
                     "item": {"id": 3, "type": "notification", "summary": "done", "title": null}}
                ],
                "turnItems": []
            }
        });
        crate::connection::id_table::expand_record_ids(&mut value);
        restore_bounded_snapshot(&mut value);
        let item: t3_contracts::ThreadStreamItem =
            serde_json::from_value(value).expect("bounded snapshot decodes");
        let t3_contracts::ThreadStreamItem::Snapshot {
            projection,
            has_more_history,
            history_cursor,
            ..
        } = item
        else {
            panic!("expected snapshot");
        };
        assert!(has_more_history);
        assert_eq!(history_cursor.as_deref(), Some("eyJ2IjoxfQ"));
        assert_eq!(projection.visible_turn_items.len(), 2);
        assert_eq!(
            projection.visible_turn_items[0].item.body(),
            "hello from production"
        );
        assert_eq!(projection.visible_turn_items[1].item.body(), "done");
    }

    #[test]
    fn restores_history_page_bodies_from_page_records() {
        let mut value = json!({
            "snapshotSequence": 12,
            "items": [
                {"item": {"type": "assistant_message", "messageId": "m1", "textOmitted": true, "text": ""}},
                {"item": {"type": "subagent", "subagentId": "s1", "promptOmitted": true, "prompt": "", "resultOmitted": true, "result": null}},
                {"item": {"type": "user_message", "text": "plain"}}
            ],
            "messages": [{"id": "m1", "text": "hello"}],
            "subagents": [{"id": "s1", "prompt": "do", "result": "done"}],
            "nextCursor": null,
            "hasMoreHistory": false
        });
        restore_history_page_bodies(&mut value);
        assert_eq!(value["items"][0]["item"]["text"], "hello");
        assert_eq!(value["items"][1]["item"]["prompt"], "do");
        assert_eq!(value["items"][1]["item"]["result"], "done");
        assert_eq!(value["items"][2]["item"]["text"], "plain");
    }
}
