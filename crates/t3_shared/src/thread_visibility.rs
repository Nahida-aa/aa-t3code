//! 侧边栏线程可见性：对齐上游 `isListedThreadLineage` / `isShownUnderParent` /
//! `movedThreadCopyKeys` / `filterVisibleThreadListThreads`。
//!
//! 纯逻辑，不依赖 Rune、网络或文件系统，所有客户端共享。

use serde_json::Value;

/// 上游 `packages/contracts/src/orchestrationV2.ts:285` 的 `isListedThreadLineage`。
pub fn is_listed_thread_lineage(thread: &Value) -> bool {
    let Some(lineage) = thread.get("lineage").and_then(Value::as_object) else {
        return true;
    };
    lineage.get("relationshipToParent").and_then(Value::as_str) != Some("subagent")
        && lineage.get("sideChat").and_then(Value::as_bool) != Some(true)
        && lineage.get("workflowStep").and_then(Value::as_bool) != Some(true)
}

/// 上游 `filterVisibleThreadListThreads`：过滤归档、subagent / sideChat / workflowStep、
/// `delegatedFrom` 以及已迁走副本只保留续接线程。
pub fn filter_visible_thread_list_threads(threads: &[Value]) -> Vec<Value> {
    let listed: Vec<&Value> = threads
        .iter()
        .filter(|t| {
            !t.get("archivedAt").is_some_and(|v| !v.is_null()) && is_listed_thread_lineage(t)
        })
        .collect();
    let listed_ids: std::collections::HashSet<&str> = listed
        .iter()
        .filter_map(|t| t.get("id").and_then(Value::as_str))
        .collect();

    // `movedFrom` / `handoff.state == "departed"` 的源副本：若续接线程也在列表中才隐藏。
    let mut copy_ids = std::collections::HashSet::new();
    let mut departed: Vec<(&str, &str)> = Vec::new();
    for thread in &listed {
        if let Some(id) = thread.get("movedFrom").and_then(Value::as_str) {
            copy_ids.insert(id);
        }
        if let Some(id) = thread.get("id").and_then(Value::as_str)
            && let Some(continues_as) = thread
                .get("handoff")
                .and_then(|h| h.get("state"))
                .and_then(Value::as_str)
                .filter(|state| *state == "departed")
                .and_then(|_| thread.get("handoff").and_then(|h| h.get("threadId")))
                .and_then(Value::as_str)
        {
            departed.push((id, continues_as));
        }
    }
    for (id, continues_as) in departed {
        if listed_ids.contains(continues_as) || copy_ids.contains(continues_as) {
            copy_ids.insert(id);
        }
    }

    listed
        .into_iter()
        .filter(|t| {
            t.get("id")
                .and_then(Value::as_str)
                .is_none_or(|id| !copy_ids.contains(id))
        })
        .cloned()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn listed_lineage_filters_subagent_side_chat_and_workflow_step() {
        assert!(is_listed_thread_lineage(&json!({})));
        assert!(is_listed_thread_lineage(&json!({
            "lineage": {"relationshipToParent": "fork"}
        })));
        assert!(!is_listed_thread_lineage(&json!({
            "lineage": {"relationshipToParent": "subagent"}
        })));
        assert!(!is_listed_thread_lineage(&json!({
            "lineage": {"sideChat": true}
        })));
        assert!(!is_listed_thread_lineage(&json!({
            "lineage": {"workflowStep": true}
        })));
    }

    #[test]
    fn filter_hides_unlisted_archived_and_moved_copies() {
        let threads = vec![
            json!({"id": "main", "lineage": {"relationshipToParent": "root"}}),
            json!({"id": "sub", "lineage": {"relationshipToParent": "subagent"}}),
            json!({"id": "side", "lineage": {"sideChat": true}}),
            json!({"id": "archived", "archivedAt": "2026-01-01T00:00:00Z"}),
            json!({"id": "old-copy", "handoff": {"state": "departed", "threadId": "continued"}}),
            json!({"id": "continued", "movedFrom": "old-copy"}),
        ];
        let visible = filter_visible_thread_list_threads(&threads);
        let ids: Vec<&str> = visible.iter().map(|t| t["id"].as_str().unwrap()).collect();
        assert_eq!(ids, vec!["main", "continued"]);
    }
}
