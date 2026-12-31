//! 本地连接目录的持久化文档结构，对应 t3code
//! `packages/client-runtime/src/platform/storageDocument.ts`。
//!
//! 纯数据与文档内变更逻辑，不包含文件 IO 与 Rune 依赖；路径解析与读写留在
//! `apps/desktop/src/environments.rs`。

use serde::{Deserialize, Serialize};

use crate::connection::catalog::{
    ConnectionCatalogEntry, ConnectionCredential, ConnectionProfile, ConnectionRegistration,
    ConnectionRoute,
};
use crate::connection::model::ConnectionTarget;
use crate::connection::pull_request_routing::{
    PullRequestRoutingPermission, StoredPullRequestRoutingPermission,
    pull_request_routing_connection_key, pull_request_routing_permission_for,
};
use crate::connection::routes::{
    RELAY_ROUTE_ID, connection_route_id, routes_after_removing, routes_after_sign_out,
};

/// `StoredConnectionCredential`：`{ connectionId, credential }`。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoredConnectionCredential {
    pub connection_id: String,
    pub credential: ConnectionCredential,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoredLastConnectedRoute {
    pub environment_id: String,
    pub route_id: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RemoteDpopEndpoint {
    pub http_base_url: String,
    pub ws_base_url: String,
    pub provider_kind: String,
}

/// `RemoteDpopAccessToken`（`authorization/tokenStore.ts:10`）。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RemoteDpopAccessToken {
    pub environment_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub account_id: Option<String>,
    pub label: String,
    pub endpoint: RemoteDpopEndpoint,
    pub access_token: String,
    pub expires_at_epoch_ms: i64,
    pub dpop_thumbprint: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tunnel_failed: Option<bool>,
}

/// 对齐 t3code `ConnectionCatalogDocument`（`schemaVersion: 1`）。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ConnectionCatalogDocument {
    pub schema_version: u8,
    pub targets: Vec<ConnectionTarget>,
    pub profiles: Vec<ConnectionProfile>,
    pub credentials: Vec<StoredConnectionCredential>,
    pub remote_dpop_tokens: Vec<RemoteDpopAccessToken>,
    /// Pull request routing grants。字段名是历史名称，保持与新旧客户端共用同一文档。
    pub github_routing_permissions: Vec<StoredPullRequestRoutingPermission>,
    pub disabled_environment_ids: Vec<String>,
    pub removed_environment_ids: Vec<String>,
    /// T3 Connect 账号不再列出的环境：保留数据、登出时清空。
    pub unlisted_environment_ids: Vec<String>,
    pub pinned_environment_ids: Vec<String>,
    pub last_connected_routes: Vec<StoredLastConnectedRoute>,
}

impl Default for ConnectionCatalogDocument {
    fn default() -> Self {
        Self {
            schema_version: 1,
            targets: Vec::new(),
            profiles: Vec::new(),
            credentials: Vec::new(),
            remote_dpop_tokens: Vec::new(),
            github_routing_permissions: Vec::new(),
            disabled_environment_ids: Vec::new(),
            removed_environment_ids: Vec::new(),
            unlisted_environment_ids: Vec::new(),
            pinned_environment_ids: Vec::new(),
            last_connected_routes: Vec::new(),
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct RemoveConnectionOptions {
    pub preserve_pin: bool,
    pub connect_only: bool,
}

fn route_key(target: &ConnectionTarget) -> String {
    target
        .connection_id()
        .map(str::to_owned)
        .unwrap_or_else(|| connection_target_tag(target).to_owned())
}

fn connection_target_tag(target: &ConnectionTarget) -> &'static str {
    match target {
        ConnectionTarget::PrimaryConnectionTarget { .. } => "PrimaryConnectionTarget",
        ConnectionTarget::BearerConnectionTarget { .. } => "BearerConnectionTarget",
        ConnectionTarget::RelayConnectionTarget { .. } => "RelayConnectionTarget",
        ConnectionTarget::SshConnectionTarget { .. } => "SshConnectionTarget",
    }
}

fn replace_by_key<T>(values: &mut Vec<T>, key: impl Fn(&T) -> String, next: T) {
    let next_key = key(&next);
    values.retain(|value| key(value) != next_key);
    values.push(next);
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

    /// `setConnectionEnabledInCatalog`：只有已注册环境才会进入 disabled 列表。
    pub fn set_enabled(&mut self, environment_id: &str, enabled: bool) -> bool {
        let had = self.is_enabled(environment_id);
        if had == enabled {
            return false;
        }
        let registered = self
            .targets
            .iter()
            .any(|target| target.environment_id() == environment_id);
        self.disabled_environment_ids
            .retain(|id| id != environment_id);
        if registered && !enabled {
            self.disabled_environment_ids
                .push(environment_id.to_owned());
        }
        true
    }

    pub fn profile_for(&self, connection_id: &str) -> Option<ConnectionProfile> {
        self.profiles
            .iter()
            .find(|profile| profile.connection_id() == connection_id)
            .cloned()
    }

    pub fn credential_for(&self, connection_id: &str) -> Option<&StoredConnectionCredential> {
        self.credentials
            .iter()
            .find(|stored| stored.connection_id == connection_id)
    }

    /// `catalogRoutes(document, environmentId)`。
    pub fn catalog_routes(&self, environment_id: &str) -> Vec<ConnectionTarget> {
        self.targets
            .iter()
            .filter(|target| target.environment_id() == environment_id)
            .cloned()
            .collect()
    }

    /// 把该环境的已保存 routes 转为 `ConnectionCatalogEntry`。
    pub fn entry_for(&self, environment_id: &str) -> Option<ConnectionCatalogEntry> {
        let targets = self.catalog_routes(environment_id);
        let (first, rest) = targets.split_first()?;
        let profile = first.connection_id().and_then(|id| self.profile_for(id));
        let alternate_routes = rest
            .iter()
            .map(|target| ConnectionRoute {
                profile: target.connection_id().and_then(|id| self.profile_for(id)),
                target: target.clone(),
            })
            .collect();
        Some(ConnectionCatalogEntry {
            target: first.clone(),
            profile,
            alternate_routes,
            enabled: self.is_enabled(environment_id),
            pinned: self.is_pinned(environment_id),
            unsupported_reason: None,
            server_update_required: false,
        })
    }

    /// 同步某环境所有 route target/profile 的 label（server 报告新名称时调用）。
    pub fn set_environment_label(&mut self, environment_id: &str, label: &str) -> bool {
        let mut changed = false;
        for target in &mut self.targets {
            if target.environment_id() == environment_id && target.label() != label {
                target.set_label(label);
                changed = true;
            }
        }
        for profile in &mut self.profiles {
            if profile.environment_id() == environment_id && profile.label() != label {
                profile.set_label(label);
                changed = true;
            }
        }
        changed
    }

    /// 按 target 首次出现顺序返回每个环境的 entry。
    pub fn entries(&self) -> Vec<ConnectionCatalogEntry> {
        let mut seen = Vec::new();
        let mut entries = Vec::new();
        for target in &self.targets {
            let env_id = target.environment_id();
            if seen.iter().any(|id: &String| id == env_id) {
                continue;
            }
            seen.push(env_id.to_owned());
            if let Some(entry) = self.entry_for(env_id) {
                entries.push(entry);
            }
        }
        entries
    }

    fn remove_route_metadata(&mut self, removed: &[ConnectionTarget]) {
        let connection_ids: Vec<String> = removed
            .iter()
            .filter_map(|target| target.connection_id().map(str::to_owned))
            .collect();
        let relay_removed = removed.iter().any(ConnectionTarget::is_relay);
        let environment_ids: Vec<String> = removed
            .iter()
            .map(|target| target.environment_id().to_owned())
            .collect();
        self.profiles.retain(|profile| {
            !connection_ids
                .iter()
                .any(|id| id == profile.connection_id())
        });
        self.credentials
            .retain(|stored| !connection_ids.iter().any(|id| id == &stored.connection_id));
        if relay_removed {
            self.remote_dpop_tokens
                .retain(|token| !environment_ids.iter().any(|id| id == &token.environment_id));
        }
    }

    /// `setRoutesInCatalog`：替换某环境的 routes，保留它在 targets 中的位置；
    /// 被丢弃 route 的 profile/credential/dpop token 一并清理。
    pub fn set_routes(&mut self, environment_id: &str, routes: Vec<ConnectionTarget>) {
        let kept: Vec<String> = routes.iter().map(route_key).collect();
        let dropped: Vec<ConnectionTarget> = self
            .catalog_routes(environment_id)
            .into_iter()
            .filter(|target| !kept.contains(&route_key(target)))
            .collect();
        let first_index = self
            .targets
            .iter()
            .position(|target| target.environment_id() == environment_id);
        let mut others: Vec<ConnectionTarget> = self
            .targets
            .iter()
            .filter(|target| target.environment_id() != environment_id)
            .cloned()
            .collect();
        let insert_at = match first_index {
            None => others.len(),
            Some(index) => self.targets[..index]
                .iter()
                .filter(|target| target.environment_id() != environment_id)
                .count(),
        };
        let kept_route_ids: Vec<String> = routes.iter().map(connection_route_id).collect();
        self.last_connected_routes.retain(|entry| {
            entry.environment_id != environment_id || kept_route_ids.contains(&entry.route_id)
        });
        self.remove_route_metadata(&dropped);
        let tail = others.split_off(insert_at);
        others.extend(routes);
        others.extend(tail);
        self.targets = others;
    }

    /// `registerConnectionInCatalog`：一次注册写入 target(s)、profile、credential，
    /// 并清除 removed/unlisted 标记。
    pub fn register_connection(&mut self, registration: &ConnectionRegistration) {
        self.register_connection_with_routes(registration, vec![registration.target().clone()]);
    }

    pub fn register_connection_with_routes(
        &mut self,
        registration: &ConnectionRegistration,
        routes: Vec<ConnectionTarget>,
    ) {
        let environment_id = registration.target().environment_id().to_owned();
        self.set_routes(&environment_id, routes);
        self.removed_environment_ids
            .retain(|id| id != &environment_id);
        self.unlisted_environment_ids
            .retain(|id| id != &environment_id);
        match registration {
            ConnectionRegistration::RelayConnectionRegistration { .. } => {}
            ConnectionRegistration::BearerConnectionRegistration {
                target,
                profile,
                credential,
            }
            | ConnectionRegistration::SshConnectionRegistration {
                target,
                profile,
                credential,
            } => {
                let connection_id = target
                    .connection_id()
                    .expect("Bearer/Ssh registration target must carry connectionId")
                    .to_owned();
                replace_by_key(
                    &mut self.profiles,
                    |profile| profile.connection_id().to_owned(),
                    profile.clone(),
                );
                replace_by_key(
                    &mut self.credentials,
                    |stored| stored.connection_id.clone(),
                    StoredConnectionCredential {
                        connection_id,
                        credential: credential.clone(),
                    },
                );
            }
        }
    }

    /// 删除某 route 及其借用的 learned route；不删除整个环境。
    pub fn remove_route(&mut self, environment_id: &str, route_id: &str) -> bool {
        let Some(entry) = self.entry_for(environment_id) else {
            return false;
        };
        let routes = crate::connection::routes::connection_routes(&entry);
        let remaining = routes_after_removing(&routes, route_id);
        if remaining.len() == routes.len() {
            return false;
        }
        let targets = remaining.into_iter().map(|route| route.target).collect();
        self.set_routes(environment_id, targets);
        true
    }

    /// `EnvironmentRegistry.reorderRoutes`：routeIds 必须覆盖当前环境的每条 route 且无重复；
    /// 重排后清除 lastConnectedRoute，避免保留已失效的选中路线。
    pub fn reorder_routes(&mut self, environment_id: &str, route_ids: &[String]) -> bool {
        let Some(entry) = self.entry_for(environment_id) else {
            return false;
        };
        let routes = crate::connection::routes::connection_routes(&entry);
        if route_ids.len() != routes.len()
            || route_ids
                .iter()
                .collect::<std::collections::HashSet<_>>()
                .len()
                != route_ids.len()
        {
            return false;
        }
        let by_id: std::collections::HashMap<String, ConnectionTarget> = routes
            .into_iter()
            .map(|route| (connection_route_id(&route.target), route.target))
            .collect();
        let Some(reordered) = route_ids
            .iter()
            .map(|id| by_id.get(id).cloned())
            .collect::<Option<Vec<_>>>()
        else {
            return false;
        };
        self.set_last_connected_route(environment_id, None);
        self.set_routes(environment_id, reordered);
        true
    }

    /// 把一次新配对作为该环境的附加 route 注册（对齐上游 `pairRouteDirectly` /
    /// `Add route`：同 id 或同地址替换，否则按 kind 顺序插入）。
    pub fn add_route_from_registration(
        &mut self,
        environment_id: &str,
        registration: &ConnectionRegistration,
    ) -> bool {
        let Some(entry) = self.entry_for(environment_id) else {
            return false;
        };
        let ConnectionRegistration::BearerConnectionRegistration {
            target, profile, ..
        } = registration
        else {
            return false;
        };
        let existing = crate::connection::routes::connection_routes(&entry);
        let incoming_id = crate::connection::routes::connection_route_id(target);
        if existing.iter().any(|route| {
            crate::connection::routes::connection_route_id(&route.target) == incoming_id
        }) && let Some(current) = self.profile_for(&incoming_id)
            && current == *profile
        {
            return false;
        }
        let mut next = crate::connection::routes::upsert_route_on_address(
            &existing,
            ConnectionRoute::new(target.clone(), Some(profile.clone())),
        );
        if let Some(first) = next.first_mut() {
            first.target.set_label(entry.target.label());
        }
        self.register_connection_with_routes(
            registration,
            next.into_iter().map(|route| route.target).collect(),
        );
        true
    }

    /// 将某条 route 在当前顺序中上移一位（对齐上游拖拽重排）。
    pub fn reorder_routes_up(&mut self, environment_id: &str, route_id: &str) -> bool {
        let ids = self
            .entry_for(environment_id)
            .map(|entry| {
                crate::connection::routes::connection_routes(&entry)
                    .into_iter()
                    .map(|route| connection_route_id(&route.target))
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        let Some(pos) = ids.iter().position(|id| id == route_id) else {
            return false;
        };
        if pos == 0 {
            return false;
        }
        let mut next = ids;
        next.swap(pos, pos - 1);
        self.reorder_routes(environment_id, &next)
    }

    /// 将某条 route 在当前顺序中下移一位。
    pub fn reorder_routes_down(&mut self, environment_id: &str, route_id: &str) -> bool {
        let ids = self
            .entry_for(environment_id)
            .map(|entry| {
                crate::connection::routes::connection_routes(&entry)
                    .into_iter()
                    .map(|route| connection_route_id(&route.target))
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        let Some(pos) = ids.iter().position(|id| id == route_id) else {
            return false;
        };
        if pos + 1 >= ids.len() {
            return false;
        }
        let mut next = ids;
        next.swap(pos, pos + 1);
        self.reorder_routes(environment_id, &next)
    }

    /// `removeConnectionFromCatalog`。
    pub fn remove_connection(&mut self, environment_id: &str, options: RemoveConnectionOptions) {
        if options.connect_only {
            let Some(entry) = self.entry_for(environment_id) else {
                return;
            };
            let routes =
                routes_after_sign_out(&crate::connection::routes::connection_routes(&entry));
            let targets: Vec<ConnectionTarget> =
                routes.into_iter().map(|route| route.target).collect();
            self.set_routes(environment_id, targets);
            if !self.catalog_routes(environment_id).is_empty() {
                return;
            }
            self.set_enabled(environment_id, true);
            self.set_pinned(environment_id, false);
            self.unlisted_environment_ids
                .retain(|id| id != environment_id);
            self.unlisted_environment_ids
                .push(environment_id.to_owned());
            return;
        }
        self.set_routes(environment_id, Vec::new());
        self.removed_environment_ids
            .retain(|id| id != environment_id);
        self.removed_environment_ids.push(environment_id.to_owned());
        self.remote_dpop_tokens
            .retain(|token| token.environment_id != environment_id);
        self.disabled_environment_ids
            .retain(|id| id != environment_id);
        if !options.preserve_pin {
            self.pinned_environment_ids
                .retain(|id| id != environment_id);
        }
        self.github_routing_permissions
            .retain(|permission| permission.environment_id != environment_id);
    }

    /// `forgetRemovedConnectionsInCatalog`。
    pub fn forget_removed_connections(&mut self) {
        self.removed_environment_ids.clear();
        self.unlisted_environment_ids.clear();
    }

    pub fn last_connected_routes_map(&self) -> Vec<(String, String)> {
        self.last_connected_routes
            .iter()
            .map(|entry| (entry.environment_id.clone(), entry.route_id.clone()))
            .collect()
    }

    /// `setLastConnectedRouteInCatalog`：routeId 为 `None` 删除；不存在的 route 忽略。
    pub fn set_last_connected_route(&mut self, environment_id: &str, route_id: Option<&str>) {
        let current = self
            .last_connected_routes
            .iter()
            .find(|entry| entry.environment_id == environment_id)
            .map(|entry| entry.route_id.clone());
        if current.as_deref() == route_id {
            return;
        }
        match route_id {
            None => self
                .last_connected_routes
                .retain(|entry| entry.environment_id != environment_id),
            Some(route_id) => {
                let has_route = self.targets.iter().any(|target| {
                    target.environment_id() == environment_id
                        && connection_route_id(target) == route_id
                });
                if !has_route {
                    return;
                }
                replace_by_key(
                    &mut self.last_connected_routes,
                    |entry| entry.environment_id.clone(),
                    StoredLastConnectedRoute {
                        environment_id: environment_id.to_owned(),
                        route_id: route_id.to_owned(),
                    },
                );
            }
        }
    }

    pub fn mark_dpop_tunnel_failed(&mut self, environment_id: &str, tunnel_url: &str) {
        for token in &mut self.remote_dpop_tokens {
            if token.environment_id == environment_id && token.endpoint.http_base_url == tunnel_url
            {
                token.tunnel_failed = Some(true);
            }
        }
    }

    /// `putRemoteDpopTokenInCatalog`：仅已注册 Relay target 的环境才写入。
    pub fn put_remote_dpop_token(&mut self, token: RemoteDpopAccessToken) {
        let registered = self
            .targets
            .iter()
            .any(|target| target.is_relay() && target.environment_id() == token.environment_id);
        if !registered {
            return;
        }
        replace_by_key(
            &mut self.remote_dpop_tokens,
            |value| value.environment_id.clone(),
            token,
        );
    }

    pub fn pr_permission_for(
        &self,
        entry: &ConnectionCatalogEntry,
    ) -> PullRequestRoutingPermission {
        pull_request_routing_permission_for(entry, &self.github_routing_permissions)
    }

    /// 按 connectionKey 写入 PR routing 权限；环境无有效端点时返回 `Err`。
    pub fn set_pr_permission_for(
        &mut self,
        entry: &ConnectionCatalogEntry,
        permission: PullRequestRoutingPermission,
    ) -> Result<(), &'static str> {
        let Some(connection_key) = pull_request_routing_connection_key(entry) else {
            return Err("This environment does not have a saved connection endpoint.");
        };
        let environment_id = entry.target.environment_id();
        self.github_routing_permissions
            .retain(|value| value.environment_id != environment_id);
        if permission != PullRequestRoutingPermission::Off {
            self.github_routing_permissions
                .push(StoredPullRequestRoutingPermission {
                    environment_id: environment_id.to_owned(),
                    connection_key,
                    permission,
                });
        }
        Ok(())
    }

    /// 某环境剩余的不含 T3 Connect 的 routes（`routesWithoutConnect`）。
    pub fn routes_without_connect(&self, environment_id: &str) -> Vec<ConnectionTarget> {
        let routes = self.catalog_routes(environment_id);
        let targets: Vec<ConnectionTarget> = routes;
        let kept_ids: Vec<String> = {
            let all_routes: Vec<ConnectionRoute> = targets
                .iter()
                .map(|target| ConnectionRoute {
                    profile: target.connection_id().and_then(|id| self.profile_for(id)),
                    target: target.clone(),
                })
                .collect();
            routes_after_removing(&all_routes, RELAY_ROUTE_ID)
                .into_iter()
                .map(|route| connection_route_id(&route.target))
                .collect()
        };
        targets
            .into_iter()
            .filter(|target| kept_ids.contains(&connection_route_id(target)))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::connection::model::ConnectionTarget;

    fn bearer_registration(env: &str, conn: &str, http: &str) -> ConnectionRegistration {
        ConnectionRegistration::BearerConnectionRegistration {
            target: ConnectionTarget::bearer(env, "Remote", conn),
            profile: ConnectionProfile::bearer(conn, env, "Remote", http, "wss://remote.example"),
            credential: ConnectionCredential::BearerConnectionCredential {
                token: "token".into(),
            },
        }
    }

    #[test]
    fn empty_document_matches_upstream_schema_and_camel_case_wire() {
        let doc = ConnectionCatalogDocument::default();
        assert_eq!(doc.schema_version, 1);
        assert!(doc.targets.is_empty());
        assert!(doc.profiles.is_empty());
        assert!(doc.credentials.is_empty());
        assert!(doc.remote_dpop_tokens.is_empty());
        assert!(doc.github_routing_permissions.is_empty());
        let value = serde_json::to_value(&doc).unwrap();
        assert_eq!(value["schemaVersion"], 1);
        assert!(value.get("disabledEnvironmentIds").is_some());
        assert!(value.get("pinnedEnvironmentIds").is_some());
        assert!(value.get("githubRoutingPermissions").is_some());

        // 缺字段（旧文档/空对象）保留默认值。
        let loaded: ConnectionCatalogDocument = serde_json::from_str("{}").unwrap();
        assert_eq!(loaded, doc);
    }

    #[test]
    fn register_connection_writes_route_profile_credential_and_revives_flags() {
        let mut doc = ConnectionCatalogDocument::default();
        doc.removed_environment_ids.push("env-1".into());
        doc.unlisted_environment_ids.push("env-1".into());
        doc.register_connection(&bearer_registration(
            "env-1",
            "conn-1",
            "https://remote.example",
        ));
        assert!(doc.removed_environment_ids.is_empty());
        assert!(doc.unlisted_environment_ids.is_empty());
        assert_eq!(doc.targets.len(), 1);
        assert_eq!(doc.profiles.len(), 1);
        assert_eq!(doc.credentials.len(), 1);

        let entry = doc.entry_for("env-1").unwrap();
        assert_eq!(
            entry.target,
            ConnectionTarget::bearer("env-1", "Remote", "conn-1")
        );
        assert_eq!(
            entry.profile,
            Some(ConnectionProfile::BearerConnectionProfile {
                connection_id: "conn-1".into(),
                environment_id: "env-1".into(),
                label: "Remote".into(),
                http_base_url: "https://remote.example".into(),
                ws_base_url: "wss://remote.example".into(),
                learned: false,
                authorization: None,
                network: None,
                paired_over: None,
            })
        );

        let raw = serde_json::to_string(&doc).unwrap();
        let loaded: ConnectionCatalogDocument = serde_json::from_str(&raw).unwrap();
        assert_eq!(loaded, doc);
    }

    #[test]
    fn set_routes_keeps_position_reorders_and_drops_removed_metadata() {
        let mut doc = ConnectionCatalogDocument::default();
        doc.register_connection(&bearer_registration("env-1", "conn-1", "https://a.example"));
        let second = ConnectionRegistration::BearerConnectionRegistration {
            target: ConnectionTarget::bearer("env-1", "Remote", "conn-2"),
            profile: ConnectionProfile::bearer(
                "conn-2",
                "env-1",
                "Remote",
                "https://b.example",
                "wss://b.example",
            ),
            credential: ConnectionCredential::BearerConnectionCredential {
                token: "token-2".into(),
            },
        };
        // 注册同环境的第二条 route（不走 register 覆盖，只写 profile + target）。
        doc.targets.push(second.target().clone());
        doc.profiles.push(match &second {
            ConnectionRegistration::BearerConnectionRegistration { profile, .. } => profile.clone(),
            _ => unreachable!(),
        });
        doc.credentials.push(StoredConnectionCredential {
            connection_id: "conn-2".into(),
            credential: ConnectionCredential::bearer("token-2"),
        });
        doc.set_last_connected_route("env-1", Some("conn-2"));

        // 重排保持位置与 metadata。
        let routes = doc.catalog_routes("env-1");
        doc.set_routes("env-1", vec![routes[1].clone(), routes[0].clone()]);
        let targets = doc.catalog_routes("env-1");
        assert_eq!(targets[0].connection_id(), Some("conn-2"));
        assert_eq!(targets[1].connection_id(), Some("conn-1"));
        assert_eq!(doc.profiles.len(), 2);
        assert_eq!(doc.last_connected_routes[0].route_id, "conn-2");

        // 删除 conn-2 清理其 profile/credential/lastConnectedRoute。
        doc.set_routes(
            "env-1",
            vec![ConnectionTarget::bearer("env-1", "Remote", "conn-1")],
        );
        assert_eq!(doc.profiles.len(), 1);
        assert_eq!(doc.credentials.len(), 1);
        assert!(doc.last_connected_routes.is_empty());
    }

    #[test]
    fn reorder_routes_requires_exact_set_and_clears_last_connected_route() {
        let mut doc = ConnectionCatalogDocument::default();
        doc.register_connection(&bearer_registration("env-1", "conn-1", "https://a.example"));
        doc.targets
            .push(ConnectionTarget::bearer("env-1", "Remote", "conn-2"));
        doc.set_last_connected_route("env-1", Some("conn-2"));

        assert!(!doc.reorder_routes("env-1", &["conn-2".into()]));
        assert!(!doc.reorder_routes("env-1", &["conn-1".into(), "conn-1".into()]));
        assert_eq!(doc.last_connected_routes[0].route_id, "conn-2");

        assert!(doc.reorder_routes("env-1", &["conn-2".into(), "conn-1".into()]));
        let targets = doc.catalog_routes("env-1");
        assert_eq!(targets[0].connection_id(), Some("conn-2"));
        assert_eq!(targets[1].connection_id(), Some("conn-1"));
        assert!(doc.last_connected_routes.is_empty());

        assert!(!doc.reorder_routes_up("env-1", "conn-2"));
        assert!(doc.reorder_routes_down("env-1", "conn-2"));
        assert_eq!(
            doc.catalog_routes("env-1")[0].connection_id(),
            Some("conn-1")
        );
        assert!(doc.reorder_routes_up("env-1", "conn-2"));
        assert_eq!(
            doc.catalog_routes("env-1")[0].connection_id(),
            Some("conn-2")
        );
    }

    #[test]
    fn add_route_from_registration_inserts_routes_and_updates_credentials() {
        let mut doc = ConnectionCatalogDocument::default();
        let first = bearer_registration("env-1", "conn-1", "https://a.example");
        doc.register_connection(&first);
        let second = bearer_registration("env-1", "conn-2", "https://b.example");
        assert!(doc.add_route_from_registration("env-1", &second));
        assert_eq!(doc.catalog_routes("env-1").len(), 2);
        assert_eq!(doc.profiles.len(), 2);
        assert_eq!(doc.credentials.len(), 2);
        // 重复相同 profile 不写入。
        assert!(!doc.add_route_from_registration("env-1", &second));
        // 同地址换凭据保留原位置并更新凭据。
        let refreshed = bearer_registration("env-1", "conn-3", "https://b.example");
        assert!(doc.add_route_from_registration("env-1", &refreshed));
        let targets = doc.catalog_routes("env-1");
        assert_eq!(targets.len(), 2);
        assert_eq!(targets[0].connection_id(), Some("conn-3"));
        assert_eq!(targets[1].connection_id(), Some("conn-1"));
        assert!(doc.credential_for("conn-3").is_some());
    }

    #[test]
    fn remove_connection_clears_route_records_and_marks_removed() {
        let mut doc = ConnectionCatalogDocument::default();
        doc.register_connection(&bearer_registration(
            "env-1",
            "conn-1",
            "https://remote.example",
        ));
        doc.set_pinned("env-1", true);
        doc.set_enabled("env-1", false);
        let entry = doc.entry_for("env-1").unwrap();
        doc.set_pr_permission_for(&entry, PullRequestRoutingPermission::Read)
            .unwrap();

        doc.remove_connection("env-1", RemoveConnectionOptions::default());
        assert!(doc.targets.is_empty());
        assert!(doc.profiles.is_empty());
        assert!(doc.credentials.is_empty());
        assert!(doc.github_routing_permissions.is_empty());
        assert!(!doc.is_pinned("env-1"));
        assert!(doc.is_enabled("env-1"));
        assert_eq!(doc.removed_environment_ids, vec!["env-1"]);
    }

    #[test]
    fn remove_route_uses_routes_after_removing_and_keeps_environment() {
        let mut doc = ConnectionCatalogDocument::default();
        doc.register_connection(&bearer_registration("env-1", "conn-1", "https://a.example"));
        doc.targets
            .push(ConnectionTarget::bearer("env-1", "Remote", "conn-2"));
        doc.profiles.push(ConnectionProfile::bearer(
            "conn-2",
            "env-1",
            "Remote",
            "https://b.example",
            "wss://b.example",
        ));
        assert!(doc.remove_route("env-1", "conn-2"));
        assert_eq!(doc.catalog_routes("env-1").len(), 1);
        assert_eq!(doc.profiles.len(), 1);
        assert!(!doc.remove_route("env-1", "unknown"));
    }

    #[test]
    fn pr_permission_uses_connection_key_and_rejects_missing_endpoint() {
        let mut doc = ConnectionCatalogDocument::default();
        doc.register_connection(&bearer_registration(
            "env-1",
            "conn-1",
            "https://remote.example",
        ));
        let entry = doc.entry_for("env-1").unwrap();
        assert_eq!(
            doc.pr_permission_for(&entry),
            PullRequestRoutingPermission::Off
        );
        doc.set_pr_permission_for(&entry, PullRequestRoutingPermission::ReadWrite)
            .unwrap();
        assert_eq!(
            doc.github_routing_permissions[0].connection_key,
            r#"["BearerConnectionTarget","env-1","https://remote.example","wss://remote.example"]"#
        );
        assert_eq!(
            doc.pr_permission_for(&entry),
            PullRequestRoutingPermission::ReadWrite
        );

        let no_profile = ConnectionCatalogEntry::new(
            ConnectionTarget::bearer("env-2", "Remote", "conn-2"),
            None,
            true,
        );
        assert!(
            doc.set_pr_permission_for(&no_profile, PullRequestRoutingPermission::Read)
                .is_err()
        );
        doc.set_pr_permission_for(&entry, PullRequestRoutingPermission::Off)
            .unwrap();
        assert!(doc.github_routing_permissions.is_empty());
    }

    #[test]
    fn relay_remove_clears_remote_dpop_tokens_and_connect_only_keeps_other_routes() {
        let mut doc = ConnectionCatalogDocument::default();
        doc.register_connection(&ConnectionRegistration::RelayConnectionRegistration {
            target: ConnectionTarget::relay("env-1", "Cloud"),
        });
        doc.put_remote_dpop_token(RemoteDpopAccessToken {
            environment_id: "env-1".into(),
            account_id: Some("acct".into()),
            label: "Cloud".into(),
            endpoint: RemoteDpopEndpoint {
                http_base_url: "https://relay.example".into(),
                ws_base_url: "wss://relay.example".into(),
                provider_kind: "cloudflare_tunnel".into(),
            },
            access_token: "dpop".into(),
            expires_at_epoch_ms: 1000,
            dpop_thumbprint: "thumb".into(),
            tunnel_failed: None,
        });
        assert_eq!(doc.remote_dpop_tokens.len(), 1);
        doc.mark_dpop_tunnel_failed("env-1", "https://relay.example");
        assert_eq!(doc.remote_dpop_tokens[0].tunnel_failed, Some(true));

        // 同时存在 bearer route 时 connect_only 只移除 relay route。
        doc.targets
            .push(ConnectionTarget::bearer("env-1", "Cloud", "conn-1"));
        doc.profiles.push(ConnectionProfile::bearer(
            "conn-1",
            "env-1",
            "Cloud",
            "https://direct.example",
            "wss://direct.example",
        ));
        doc.remove_connection(
            "env-1",
            RemoveConnectionOptions {
                preserve_pin: false,
                connect_only: true,
            },
        );
        assert_eq!(doc.catalog_routes("env-1").len(), 1);
        assert!(doc.catalog_routes("env-1")[0].is_bearer());
        // 丢弃 Relay route 时 removeRouteMetadata 会清理该环境的 remoteDpopTokens。
        assert!(doc.remote_dpop_tokens.is_empty());

        doc.remove_connection("env-1", RemoveConnectionOptions::default());
        assert!(doc.targets.is_empty());
    }

    #[test]
    fn bearer_profile_learned_does_not_break_profile_lookup() {
        // 编译期验证 profile 构造器参数顺序：connection_id, environment_id, label。
        let profile = ConnectionProfile::bearer(
            "conn-1",
            "env-1",
            "Remote",
            "https://remote.example",
            "wss://remote.example",
        );
        assert_eq!(profile.connection_id(), "conn-1");
        assert_eq!(profile.environment_id(), "env-1");
        assert_eq!(profile.label(), "Remote");
        assert!(matches!(
            profile,
            ConnectionProfile::BearerConnectionProfile { .. }
        ));
    }
}
