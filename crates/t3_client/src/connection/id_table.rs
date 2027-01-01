//! 对齐上游 `packages/contracts/src/orchestrationV2IdTable.ts` 的 `expandRecordIds`。
//!
//! 当客户端在 `subscribeThread` 中 opt-in `acceptCompactIds` 时，server 把快照中
//! 每条记录里 `id` / `*Id` / `*Ids` 字段的字符串值替换成外层 `ids` 表的下标；
//! 客户端在解码前按同一规则原地展开。

use serde_json::{Map, Value};

fn is_id_key(key: &str) -> bool {
    key == "id" || key.ends_with("Id")
}

fn is_id_list_key(key: &str) -> bool {
    key.ends_with("Ids")
}

fn expand_record(record: &mut Map<String, Value>, ids: &[Value]) {
    for (key, value) in record.iter_mut() {
        if let Some(index) = value.as_u64() {
            if is_id_key(key) {
                if let Some(id) = ids.get(index as usize) {
                    *value = id.clone();
                }
            }
        } else if let Some(entries) = value.as_array_mut() {
            if is_id_list_key(key) {
                for entry in entries.iter_mut() {
                    if let Some(index) = entry.as_u64()
                        && let Some(id) = ids.get(index as usize)
                    {
                        *entry = id.clone();
                    }
                }
            } else {
                for entry in entries.iter_mut() {
                    if let Some(map) = entry.as_object_mut() {
                        expand_record(map, ids);
                    }
                }
            }
        } else if let Some(nested) = value.as_object_mut() {
            expand_record(nested, ids);
        }
    }
}

/// 若顶层带 `ids` 数组，则把容器中的记录 ID 下标展开并移除 `ids`。
/// 与上游不同：这里接收已解析的 `Value`，以保证解码前展开。
pub fn expand_record_ids(value: &mut Value) {
    let Some(obj) = value.as_object_mut() else {
        return;
    };
    let Some(ids) = obj.remove("ids").and_then(|v| v.as_array().cloned()) else {
        return;
    };
    expand_record(obj, &ids);
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn expands_snapshot_id_table_like_upstream() {
        let mut value = json!({
            "kind": "snapshot",
            "snapshotSequence": 12,
            "projection": {
                "visibleTurnItems": [{
                    "position": 0,
                    "sourceItemId": 1,
                    "item": {"type": "user_message", "messageId": 2, "text": "hi", "parentItemId": 1}
                }]
            },
            "ids": ["item-1", "source-1", "msg-1"]
        });
        expand_record_ids(&mut value);
        assert!(value.get("ids").is_none());
        let item = &value["projection"]["visibleTurnItems"][0];
        assert_eq!(item["sourceItemId"], "source-1");
        assert_eq!(item["item"]["messageId"], "msg-1");
        assert_eq!(item["item"]["parentItemId"], "source-1");
        assert_eq!(item["item"]["text"], "hi");
    }
}
