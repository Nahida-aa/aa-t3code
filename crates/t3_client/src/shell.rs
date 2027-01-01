//! Shell 订阅的领域状态：项目/线程列表 + 游标推进 + 增量 reducer。
//!
//! 对齐官方 `packages/client-runtime/src/state/shellReducer.ts`：
//! - 快照是权威的；增量的 `sequence` 小于等于已应用 sequence 时忽略；
//! - `thread.updated` / `thread.patched` 的 `location != "active"`（归档旧协议）只从
//!   活动列表移除，不写入归档缓存；
//! - `thread.removed` 才删除线程（`deleted` 字段不区分显示层处理）；
//! - `thread.patched` 找不到目标时不推进游标并返回 [`ShellApply::MissingThread`]，
//!   调用方可以据此请求刷新（当前视图只忽略缺失行，避免误删已有数据）。

use serde_json::Value;
use t3_contracts::{ShellSnapshot, ShellStreamItem};

/// 一次增量应用的结果。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShellApply {
    /// 已应用并推进 sequence。
    Applied,
    /// 过期或无关事件，状态不变。
    Unchanged,
    /// `thread.patched` 指到当前列表里不存在的线程；sequence 不推进。
    MissingThread,
}

#[derive(Clone, Debug, Default)]
pub struct ShellState {
    pub event_log_id: Option<String>,
    pub sequence: u64,
    pub projects: Vec<Value>,
    pub threads: Vec<Value>,
    pub archived_threads: Vec<Value>,
}

impl ShellState {
    pub fn new() -> Self {
        Self::default()
    }

    /// 应用订阅快照。空白的瞬时快照（无 eventLogId、无 sequence、无项目/线程）
    /// 不覆盖已有内容，避免 HTTP 回退中间态把侧边栏清空。
    pub fn apply_snapshot(&mut self, snapshot: ShellSnapshot) -> ShellApply {
        self.apply_snapshot_with_options(snapshot, None)
    }

    /// 对齐官方 `mergeShellSnapshotProjects` / `environmentShells.ts`：
    /// 带 `resolved_repository_identity_roots` 的快照只是仓库身份元信息增量（只含部分 projects、
    /// 空 threads），不得替换已有线程列表、sequence 或项目结构，只同步已解析的 `repositoryIdentity`。
    fn apply_snapshot_with_options(
        &mut self,
        snapshot: ShellSnapshot,
        enrichment_roots: Option<&[String]>,
    ) -> ShellApply {
        if let Some(roots) = enrichment_roots {
            let resolved: std::collections::HashSet<&str> =
                roots.iter().map(String::as_str).collect();
            let by_id: std::collections::HashMap<&str, &Value> = snapshot
                .projects
                .iter()
                .filter_map(|p| {
                    let id = id_of(p)?;
                    let root = p.get("workspaceRoot")?.as_str()?;
                    resolved.contains(root).then_some((id, p))
                })
                .collect();
            let mut changed = false;
            for project in &mut self.projects {
                let Some(id) = id_of(project) else { continue };
                let Some(root) = project.get("workspaceRoot").and_then(Value::as_str) else {
                    continue;
                };
                if !resolved.contains(root) {
                    continue;
                }
                let candidate = by_id.get(id).copied();
                let next_identity = candidate.and_then(|c| c.get("repositoryIdentity"));
                let current_identity = project.get("repositoryIdentity");
                if next_identity != current_identity
                    && let Some(obj) = project.as_object_mut()
                {
                    match next_identity {
                        Some(identity) => {
                            obj.insert("repositoryIdentity".into(), identity.clone());
                        }
                        None => {
                            obj.remove("repositoryIdentity");
                        }
                    }
                    changed = true;
                }
            }
            return if changed {
                ShellApply::Applied
            } else {
                ShellApply::Unchanged
            };
        }
        let empty_transient = snapshot.event_log_id.is_none()
            && snapshot.snapshot_sequence == 0
            && snapshot.projects.is_empty()
            && snapshot.threads.is_empty()
            && snapshot.archived_threads.is_empty()
            && (self.sequence > 0 || !self.threads.is_empty() || !self.projects.is_empty());
        // HTTP 回退可能拿回一份早于 WS 快照的响应：无 event_log_id、sequence 不前进、
        // 且 threads 为空（server 的 shell 事件日志尚未回放完）。不能用它覆盖已有线程。
        let stale_http_fallback = snapshot.event_log_id.is_none()
            && self.event_log_id.is_some()
            && snapshot.snapshot_sequence <= self.sequence
            && snapshot.threads.is_empty();
        if empty_transient || stale_http_fallback {
            return ShellApply::Unchanged;
        }
        self.event_log_id = snapshot.event_log_id;
        self.sequence = snapshot.snapshot_sequence;
        self.projects = snapshot.projects;
        self.threads = snapshot.threads;
        self.archived_threads = snapshot.archived_threads;
        ShellApply::Applied
    }

    /// 消费一条 shell 流项（snapshot / cursor / 各类增量）。
    pub fn apply_item(&mut self, item: &ShellStreamItem) -> ShellApply {
        match item {
            ShellStreamItem::Snapshot {
                snapshot,
                resolved_repository_identity_roots,
            } => self.apply_snapshot_with_options(
                snapshot.clone(),
                resolved_repository_identity_roots.as_deref(),
            ),
            ShellStreamItem::Synchronized {
                event_log_id,
                through_sequence,
                ..
            } => {
                if let Some(id) = event_log_id {
                    self.event_log_id = Some(id.clone());
                }
                if let Some(seq) = through_sequence
                    && *seq > self.sequence
                {
                    self.sequence = *seq;
                }
                ShellApply::Applied
            }
            ShellStreamItem::Cursor { sequence } => {
                if *sequence > self.sequence {
                    self.sequence = *sequence;
                    ShellApply::Applied
                } else {
                    ShellApply::Unchanged
                }
            }
            ShellStreamItem::ProjectUpdated { sequence, project } => {
                if !self.advance(*sequence) {
                    return ShellApply::Unchanged;
                }
                let Some(id) = id_of(project) else {
                    return ShellApply::Unchanged;
                };
                upsert_by_id(&mut self.projects, id, project.clone());
                ShellApply::Applied
            }
            ShellStreamItem::ProjectRemoved {
                sequence,
                project_id,
            } => {
                if !self.advance(*sequence) {
                    return ShellApply::Unchanged;
                }
                remove_by_id(&mut self.projects, project_id);
                ShellApply::Applied
            }
            ShellStreamItem::ThreadUpdated {
                sequence,
                location,
                thread,
            } => {
                if !self.advance(*sequence) {
                    return ShellApply::Unchanged;
                }
                let Some(id) = id_of(thread).map(str::to_owned) else {
                    return ShellApply::Unchanged;
                };
                if location == "active" {
                    upsert_by_id(&mut self.threads, &id, thread.clone());
                } else {
                    remove_by_id(&mut self.threads, &id);
                }
                // 归档有独立查询/订阅；旧 server 的归档 delta 只从活动列表移除。
                remove_by_id(&mut self.archived_threads, &id);
                ShellApply::Applied
            }
            ShellStreamItem::ThreadPatched {
                sequence,
                location,
                thread_id,
                patch,
            } => {
                if *sequence <= self.sequence {
                    return ShellApply::Unchanged;
                }
                if location != "active" {
                    self.sequence = *sequence;
                    remove_by_id(&mut self.threads, thread_id);
                    remove_by_id(&mut self.archived_threads, thread_id);
                    return ShellApply::Applied;
                }
                let Some(existing) = self
                    .threads
                    .iter_mut()
                    .find(|t| id_of(t) == Some(thread_id))
                else {
                    return ShellApply::MissingThread;
                };
                merge_patch(existing, patch);
                self.sequence = *sequence;
                ShellApply::Applied
            }
            ShellStreamItem::ThreadRemoved {
                sequence,
                thread_id,
                ..
            } => {
                if !self.advance(*sequence) {
                    return ShellApply::Unchanged;
                }
                remove_by_id(&mut self.threads, thread_id);
                remove_by_id(&mut self.archived_threads, thread_id);
                ShellApply::Applied
            }
            ShellStreamItem::SnapshotRequired | ShellStreamItem::Other => ShellApply::Unchanged,
        }
    }

    /// 项目 id → 标题。
    pub fn project_title(&self, project_id: &str) -> Option<&str> {
        self.projects
            .iter()
            .find(|p| id_of(p) == Some(project_id))
            .and_then(|p| p.get("title"))
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
    }

    /// 线程是否仍在活动列表。
    pub fn has_thread(&self, thread_id: &str) -> bool {
        self.threads.iter().any(|t| id_of(t) == Some(thread_id))
    }

    fn advance(&mut self, sequence: u64) -> bool {
        if sequence <= self.sequence {
            return false;
        }
        self.sequence = sequence;
        true
    }
}

fn id_of(value: &Value) -> Option<&str> {
    value
        .get("id")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
}

fn remove_by_id(items: &mut Vec<Value>, id: &str) {
    if let Some(index) = items.iter().position(|v| id_of(v) == Some(id)) {
        items.remove(index);
    }
}

fn upsert_by_id(items: &mut Vec<Value>, id: &str, value: Value) {
    if let Some(existing) = items.iter_mut().find(|v| id_of(v) == Some(id)) {
        *existing = value;
    } else {
        items.push(value);
    }
}

/// 把 patch 对象的顶层字段合并进现有线程对象（官方 `applyShellStreamThreadPatch`）。
fn merge_patch(existing: &mut Value, patch: &Value) {
    let Some(patch_obj) = patch.as_object() else {
        return;
    };
    let Some(existing_obj) = existing.as_object_mut() else {
        return;
    };
    for (key, value) in patch_obj {
        // JSON patch 里 null 是有效值（如 branch/worktreePath 被清空）。
        existing_obj.insert(key.clone(), value.clone());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use t3_contracts::ShellStreamItem;

    fn snapshot(seq: u64, threads: &[(&str, &str)]) -> ShellSnapshot {
        ShellSnapshot {
            event_log_id: Some("log-1".into()),
            snapshot_sequence: seq,
            projects: vec![json!({"id": "p1", "title": "Alpha"})],
            threads: threads
                .iter()
                .map(|(id, title)| json!({"id": id, "projectId": "p1", "title": title}))
                .collect(),
            archived_threads: Vec::new(),
        }
    }

    #[test]
    fn snapshot_then_updated_adds_and_replaces_rows() {
        let mut shell = ShellState::new();
        assert_eq!(
            shell.apply_item(&ShellStreamItem::Snapshot {
                snapshot: snapshot(10, &[("t1", "One")]),
                resolved_repository_identity_roots: None,
            }),
            ShellApply::Applied
        );
        assert_eq!(shell.sequence, 10);

        // 新线程追加；已有线程按 id 替换。
        shell.apply_item(&ShellStreamItem::ThreadUpdated {
            sequence: 11,
            location: "active".into(),
            thread: json!({"id": "t2", "projectId": "p1", "title": "Two", "status": "running"}),
        });
        shell.apply_item(&ShellStreamItem::ThreadUpdated {
            sequence: 12,
            location: "active".into(),
            thread: json!({"id": "t1", "projectId": "p1", "title": "Uno", "status": "failed"}),
        });
        assert_eq!(shell.threads.len(), 2);
        assert_eq!(shell.threads[0]["title"], "Uno");
        assert_eq!(shell.threads[1]["status"], "running");
        assert_eq!(shell.sequence, 12);
    }

    #[test]
    fn stale_delta_is_ignored_and_sequence_never_goes_back() {
        let mut shell = ShellState::new();
        shell.apply_item(&ShellStreamItem::Snapshot {
            snapshot: snapshot(10, &[("t1", "One")]),
            resolved_repository_identity_roots: None,
        });
        let outcome = shell.apply_item(&ShellStreamItem::ThreadUpdated {
            sequence: 10,
            location: "active".into(),
            thread: json!({"id": "t1", "title": "stale"}),
        });
        assert_eq!(outcome, ShellApply::Unchanged);
        assert_eq!(shell.threads[0]["title"], "One");
        assert_eq!(shell.sequence, 10);
        // cursor 心跳也遵守单调递增。
        assert_eq!(
            shell.apply_item(&ShellStreamItem::Cursor { sequence: 9 }),
            ShellApply::Unchanged
        );
        assert_eq!(
            shell.apply_item(&ShellStreamItem::Cursor { sequence: 13 }),
            ShellApply::Applied
        );
        assert_eq!(shell.sequence, 13);
    }

    #[test]
    fn thread_patch_merges_fields_and_missing_target_does_not_advance() {
        let mut shell = ShellState::new();
        shell.apply_item(&ShellStreamItem::Snapshot {
            snapshot: snapshot(10, &[("t1", "One")]),
            resolved_repository_identity_roots: None,
        });
        let outcome = shell.apply_item(&ShellStreamItem::ThreadPatched {
            sequence: 20,
            location: "active".into(),
            thread_id: "missing".into(),
            patch: json!({"title": "Nope"}),
        });
        assert_eq!(outcome, ShellApply::MissingThread);
        assert_eq!(shell.sequence, 10, "missing patch must not advance cursor");

        let outcome = shell.apply_item(&ShellStreamItem::ThreadPatched {
            sequence: 14,
            location: "active".into(),
            thread_id: "t1".into(),
            patch: json!({"title": "Renamed", "status": "completed", "updatedAt": "2026-12-27T21:00:00.000Z"}),
        });
        assert_eq!(outcome, ShellApply::Applied);
        assert_eq!(shell.threads[0]["title"], "Renamed");
        assert_eq!(shell.threads[0]["status"], "completed");
        assert_eq!(shell.threads[0]["projectId"], "p1");
        assert_eq!(shell.sequence, 14);
    }

    #[test]
    fn archive_location_and_removed_delete_threads_and_project_rename_flows_through() {
        let mut shell = ShellState::new();
        shell.apply_item(&ShellStreamItem::Snapshot {
            snapshot: snapshot(10, &[("t1", "One"), ("t2", "Two")]),
            resolved_repository_identity_roots: None,
        });
        // 归档 delta 只从活动列表移除。
        shell.apply_item(&ShellStreamItem::ThreadUpdated {
            sequence: 11,
            location: "archive".into(),
            thread: json!({"id": "t2", "title": "Two"}),
        });
        assert!(!shell.has_thread("t2"));
        shell.apply_item(&ShellStreamItem::ThreadRemoved {
            sequence: 12,
            location: "active".into(),
            thread_id: "t1".into(),
            deleted: Some(true),
        });
        assert!(shell.threads.is_empty());
        shell.apply_item(&ShellStreamItem::ProjectUpdated {
            sequence: 13,
            project: json!({"id": "p1", "title": "Alpha Renamed"}),
        });
        assert_eq!(shell.project_title("p1"), Some("Alpha Renamed"));
        shell.apply_item(&ShellStreamItem::ProjectRemoved {
            sequence: 14,
            project_id: "p1".into(),
        });
        assert!(shell.projects.is_empty());
        assert_eq!(shell.sequence, 14);
    }

    #[test]
    fn transient_empty_snapshot_does_not_wipe_existing_rows() {
        let mut shell = ShellState::new();
        shell.apply_item(&ShellStreamItem::Snapshot {
            snapshot: snapshot(10, &[("t1", "One")]),
            resolved_repository_identity_roots: None,
        });
        assert_eq!(
            shell.apply_item(&ShellStreamItem::Snapshot {
                snapshot: ShellSnapshot::default(),
                resolved_repository_identity_roots: None,
            }),
            ShellApply::Unchanged
        );
        assert_eq!(shell.threads.len(), 1);
        assert_eq!(shell.sequence, 10);
    }

    #[test]
    fn stale_http_snapshot_without_threads_does_not_wipe_ws_snapshot() {
        let mut shell = ShellState::new();
        shell.apply_item(&ShellStreamItem::Snapshot {
            snapshot: snapshot(1536, &[("t1", "One"), ("t2", "Two")]),
            resolved_repository_identity_roots: None,
        });
        let stale = ShellSnapshot {
            event_log_id: None,
            snapshot_sequence: 1536,
            projects: vec![json!({"id": "p1", "title": "Alpha"})],
            threads: Vec::new(),
            archived_threads: Vec::new(),
        };
        assert_eq!(
            shell.apply_item(&ShellStreamItem::Snapshot {
                snapshot: stale,
                resolved_repository_identity_roots: None
            }),
            ShellApply::Unchanged
        );
        assert_eq!(shell.threads.len(), 2);
        assert_eq!(shell.event_log_id.as_deref(), Some("log-1"));
    }

    #[test]
    fn repository_identity_enrichment_snapshot_does_not_wipe_threads() {
        let mut shell = ShellState::new();
        shell.apply_item(&ShellStreamItem::Snapshot {
            snapshot: ShellSnapshot {
                event_log_id: Some("log-1".into()),
                snapshot_sequence: 941285,
                projects: vec![json!({
                    "id": "p1", "title": "Alpha", "workspaceRoot": "/repo/alpha",
                    "repositoryIdentity": null
                })],
                threads: vec![json!({"id": "t1", "projectId": "p1", "title": "One"})],
                archived_threads: Vec::new(),
            },
            resolved_repository_identity_roots: None,
        });

        // 官方 server 的 enrichmentSnapshotItem：同 eventLogId/sequence，仅部分 projects、
        // 空 threads/archivedThreads，并带 resolvedRepositoryIdentityRoots。
        let outcome = shell.apply_item(&ShellStreamItem::Snapshot {
            snapshot: ShellSnapshot {
                event_log_id: Some("log-1".into()),
                snapshot_sequence: 941285,
                projects: vec![json!({
                    "id": "p1", "title": "Alpha", "workspaceRoot": "/repo/alpha",
                    "repositoryIdentity": {"provider": "github", "owner": "acme"}
                })],
                threads: Vec::new(),
                archived_threads: Vec::new(),
            },
            resolved_repository_identity_roots: Some(vec!["/repo/alpha".into()]),
        });
        assert_eq!(outcome, ShellApply::Applied);
        assert_eq!(shell.threads.len(), 1);
        assert_eq!(shell.sequence, 941285);
        assert_eq!(shell.projects.len(), 1);
        assert_eq!(shell.projects[0]["repositoryIdentity"]["owner"], "acme");
        // 再次收到相同 enrichment 不产生重复应用。
        assert_eq!(
            shell.apply_item(&ShellStreamItem::Snapshot {
                snapshot: ShellSnapshot {
                    event_log_id: None,
                    snapshot_sequence: 0,
                    projects: vec![json!({
                        "id": "p1", "workspaceRoot": "/repo/alpha",
                        "repositoryIdentity": {"provider": "github", "owner": "acme"}
                    })],
                    threads: Vec::new(),
                    archived_threads: Vec::new(),
                },
                resolved_repository_identity_roots: Some(vec!["/repo/alpha".into()]),
            }),
            ShellApply::Unchanged
        );
        assert_eq!(shell.threads.len(), 1);
    }
}
