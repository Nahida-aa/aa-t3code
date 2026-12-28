//! 本地连接目录的持久化文档结构，对应 t3code
//! `packages/client-runtime/src/platform/storageDocument.ts`。
//!
//! 纯数据与文档内变更逻辑，不包含文件 IO 与 Rune 依赖；路径解析与读写留在
//! `apps/desktop/src/environments.rs`。

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoredTarget {
    pub environment_id: String,
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub http_base_url: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoredRoutingPermission {
    pub environment_id: String,
    pub connection_key: String,
    pub permission: String,
}

/// 对齐 t3code `ConnectionCatalogDocument`（只保留本客户端实际读写的字段）。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ConnectionCatalogDocument {
    pub schema_version: u8,
    pub targets: Vec<StoredTarget>,
    pub disabled_environment_ids: Vec<String>,
    pub removed_environment_ids: Vec<String>,
    pub pinned_environment_ids: Vec<String>,
    pub github_routing_permissions: Vec<StoredRoutingPermission>,
}

impl Default for ConnectionCatalogDocument {
    fn default() -> Self {
        Self {
            schema_version: 1,
            targets: Vec::new(),
            disabled_environment_ids: Vec::new(),
            removed_environment_ids: Vec::new(),
            pinned_environment_ids: Vec::new(),
            github_routing_permissions: Vec::new(),
        }
    }
}

impl ConnectionCatalogDocument {
    pub fn is_pinned(&self, environment_id: &str) -> bool {
        self.pinned_environment_ids
            .iter()
            .any(|id| id == environment_id)
    }

    pub fn is_enabled(&self, environment_id: &str) -> bool {
        !self
            .disabled_environment_ids
            .iter()
            .any(|id| id == environment_id)
    }

    pub fn set_pinned(&mut self, environment_id: &str, pinned: bool) -> bool {
        let had = self.is_pinned(environment_id);
        if had == pinned {
            return false;
        }
        if pinned {
            self.pinned_environment_ids.push(environment_id.to_owned());
        } else {
            self.pinned_environment_ids
                .retain(|id| id != environment_id);
        }
        true
    }

    pub fn set_enabled(&mut self, environment_id: &str, enabled: bool) -> bool {
        let had = self.is_enabled(environment_id);
        if had == enabled {
            return false;
        }
        if enabled {
            self.disabled_environment_ids
                .retain(|id| id != environment_id);
        } else {
            self.disabled_environment_ids
                .push(environment_id.to_owned());
        }
        true
    }

    pub fn upsert_target(&mut self, target: StoredTarget) {
        self.removed_environment_ids
            .retain(|id| id != &target.environment_id);
        if let Some(existing) = self
            .targets
            .iter_mut()
            .find(|t| t.environment_id == target.environment_id)
        {
            *existing = target;
        } else {
            self.targets.push(target);
        }
    }

    pub fn remove_target(&mut self, environment_id: &str) {
        self.targets.retain(|t| t.environment_id != environment_id);
        self.disabled_environment_ids
            .retain(|id| id != environment_id);
        self.pinned_environment_ids
            .retain(|id| id != environment_id);
        self.github_routing_permissions
            .retain(|p| p.environment_id != environment_id);
        if !self
            .removed_environment_ids
            .iter()
            .any(|id| id == environment_id)
        {
            self.removed_environment_ids.push(environment_id.to_owned());
        }
    }

    /// 对齐 `pullRequestRoutingPermissionFor`：`off` / `read` / `read-write`。
    pub fn pr_permission(&self, environment_id: &str) -> &str {
        self.github_routing_permissions
            .iter()
            .find(|p| p.environment_id == environment_id)
            .map(|p| p.permission.as_str())
            .unwrap_or("off")
    }

    pub fn set_pr_permission(&mut self, environment_id: &str, permission: &str) {
        self.github_routing_permissions
            .retain(|p| p.environment_id != environment_id);
        if permission != "off" {
            self.github_routing_permissions
                .push(StoredRoutingPermission {
                    environment_id: environment_id.to_owned(),
                    connection_key: "pull-request".to_owned(),
                    permission: permission.to_owned(),
                });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_target(id: &str) -> StoredTarget {
        StoredTarget {
            environment_id: id.to_owned(),
            label: "garuda".to_owned(),
            http_base_url: "https://host.example".to_owned(),
        }
    }

    #[test]
    fn default_document_matches_schema_version_one() {
        let doc = ConnectionCatalogDocument::default();
        assert_eq!(doc.schema_version, 1);
        assert!(doc.targets.is_empty());
        assert!(doc.disabled_environment_ids.is_empty());
        assert!(doc.removed_environment_ids.is_empty());
        assert!(doc.pinned_environment_ids.is_empty());
        assert!(doc.github_routing_permissions.is_empty());
    }

    #[test]
    fn catalog_round_trip_and_mutations() {
        let mut doc = ConnectionCatalogDocument::default();
        doc.upsert_target(sample_target("env-1"));
        doc.set_pinned("env-1", true);
        doc.set_enabled("env-1", false);
        assert!(doc.is_pinned("env-1"));
        assert!(!doc.is_enabled("env-1"));

        let raw = serde_json::to_string(&doc).unwrap();
        let loaded: ConnectionCatalogDocument = serde_json::from_str(&raw).unwrap();
        assert_eq!(loaded, doc);

        let mut doc = loaded;
        doc.remove_target("env-1");
        assert!(!doc.is_pinned("env-1"));
        assert!(doc.is_enabled("env-1"));
        assert_eq!(doc.removed_environment_ids, vec!["env-1"]);
    }

    #[test]
    fn upsert_target_revives_removed_and_replaces_existing() {
        let mut doc = ConnectionCatalogDocument::default();
        doc.remove_target("env-1");
        doc.upsert_target(sample_target("env-1"));
        assert!(doc.removed_environment_ids.is_empty());

        let mut replacement = sample_target("env-1");
        replacement.label = "renamed".to_owned();
        doc.upsert_target(replacement);
        assert_eq!(doc.targets.len(), 1);
        assert_eq!(doc.targets[0].label, "renamed");
    }

    #[test]
    fn set_pr_permission_round_trips_and_off_removes_entry() {
        let mut doc = ConnectionCatalogDocument::default();
        assert_eq!(doc.pr_permission("env-1"), "off");
        doc.set_pr_permission("env-1", "read-write");
        assert_eq!(doc.pr_permission("env-1"), "read-write");
        assert_eq!(
            doc.github_routing_permissions[0].connection_key,
            "pull-request"
        );
        doc.set_pr_permission("env-1", "off");
        assert_eq!(doc.pr_permission("env-1"), "off");
        assert!(doc.github_routing_permissions.is_empty());
    }

    #[test]
    fn serde_defaults_missing_fields_for_older_documents() {
        let doc: ConnectionCatalogDocument = serde_json::from_str("{}").unwrap();
        assert_eq!(doc.schema_version, 1);
        assert!(doc.targets.is_empty());
        let doc: ConnectionCatalogDocument =
            serde_json::from_str(r#"{"schema_version":1,"targets":[{"environment_id":"env-1"}]}"#)
                .unwrap();
        assert_eq!(doc.targets[0].label, "");
    }
}
