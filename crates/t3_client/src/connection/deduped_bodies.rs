//! 对齐上游 `packages/shared/src/orchestrationV2DedupedBodies.ts` 的
//! `restoreSnapshotBodies`：客户端 opt-in `acceptDedupedBodies` 后，server 会把与
//! `projection.messages` / `checkpoints` / `subagents` 重复的正文字段清空并加 `*Omitted`
//! 标记；解码前按记录索引恢复，保证时间线拿到完整正文。

use serde_json::{Map, Value};

fn restore_from(
    item: &mut Map<String, Value>,
    omit_flag: &str,
    value_key: &str,
    id_key: &str,
    index: &std::collections::HashMap<String, Value>,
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
    if value.is_null() {
        return;
    }
    item.insert(value_key.to_owned(), value.clone());
    item.remove(omit_flag);
}

/// 原地恢复 `snapshot` 中被去重省略的正文；无 `*Omitted` 标记时零开销返回。
pub fn restore_snapshot_bodies(value: &mut Value) {
    // WS `ThreadStreamItem::snapshot` 直接带 `projection`；HTTP 线程详情快照带
    // `snapshot.projection`。统一在解码前恢复。
    let container = if value.get("projection").is_some() {
        value
    } else {
        let Some(snapshot) = value.get_mut("snapshot") else {
            return;
        };
        snapshot
    };
    let Some(projection) = container
        .get_mut("projection")
        .and_then(Value::as_object_mut)
    else {
        return;
    };
    let thread_id = projection
        .get("thread")
        .and_then(|t| t.get("id"))
        .and_then(Value::as_str)
        .map(str::to_owned);

    let mut messages = std::collections::HashMap::new();
    if let Some(records) = projection.get("messages").and_then(Value::as_array) {
        for record in records {
            if let (Some(id), Some(text)) = (
                record.get("id").and_then(Value::as_str),
                record.get("text").cloned(),
            ) {
                messages.insert(id.to_owned(), text);
            }
        }
    }
    let mut checkpoints = std::collections::HashMap::new();
    if let Some(records) = projection.get("checkpoints").and_then(Value::as_array) {
        for record in records {
            if let (Some(id), Some(files)) = (
                record.get("id").and_then(Value::as_str),
                record.get("files").cloned(),
            ) {
                checkpoints.insert(id.to_owned(), files);
            }
        }
    }
    let mut subagent_prompts = std::collections::HashMap::new();
    let mut subagent_results = std::collections::HashMap::new();
    if let Some(records) = projection.get("subagents").and_then(Value::as_array) {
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
    if messages.is_empty()
        && checkpoints.is_empty()
        && subagent_prompts.is_empty()
        && subagent_results.is_empty()
    {
        return;
    }

    let Some(rows) = projection
        .get_mut("visibleTurnItems")
        .and_then(Value::as_array_mut)
    else {
        return;
    };
    for row in rows.iter_mut() {
        let local = row.get("visibility").and_then(Value::as_str) == Some("local")
            || thread_id
                .as_deref()
                .is_some_and(|id| row.get("sourceThreadId").and_then(Value::as_str) == Some(id));
        if !local {
            continue;
        }
        let Some(item) = row.get_mut("item").and_then(Value::as_object_mut) else {
            continue;
        };
        restore_from(item, "textOmitted", "text", "messageId", &messages);
        restore_from(item, "filesOmitted", "files", "checkpointId", &checkpoints);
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
    fn restores_text_files_and_subagent_bodies_from_records() {
        let mut value = json!({
            "kind": "snapshot",
            "snapshotSequence": 10,
            "projection": {
                "thread": {"id": "t1"},
                "messages": [{"id": "m1", "text": "hello world"}],
                "checkpoints": [{"id": "c1", "files": [{"path": "a.rs"}]}],
                "subagents": [{"id": "s1", "prompt": "do it", "result": "done"}],
                "visibleTurnItems": [
                    {"visibility": "local", "item": {
                        "type": "assistant_message", "messageId": "m1",
                        "text": "", "textOmitted": true
                    }},
                    {"visibility": "local", "item": {
                        "type": "checkpoint", "checkpointId": "c1",
                        "files": [], "filesOmitted": true
                    }},
                    {"visibility": "local", "item": {
                        "type": "subagent", "subagentId": "s1",
                        "prompt": "", "promptOmitted": true,
                        "result": null, "resultOmitted": true
                    }}
                ]
            }
        });
        restore_snapshot_bodies(&mut value);
        let items = &value["projection"]["visibleTurnItems"];
        assert_eq!(items[0]["item"]["text"], "hello world");
        assert!(items[0]["item"].get("textOmitted").is_none());
        assert_eq!(items[1]["item"]["files"][0]["path"], "a.rs");
        assert!(items[1]["item"].get("filesOmitted").is_none());
        assert_eq!(items[2]["item"]["prompt"], "do it");
        assert_eq!(items[2]["item"]["result"], "done");
    }
}
