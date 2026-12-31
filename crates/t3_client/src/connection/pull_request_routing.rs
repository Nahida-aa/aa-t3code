//! Pull request routing 权限与 connectionKey 推导，对应 t3code
//! `packages/client-runtime/src/connection/pullRequestRoutingPermissions.ts`。

use serde::{Deserialize, Serialize};

use super::catalog::{ConnectionCatalogEntry, ConnectionProfile};
use super::model::ConnectionTarget;
use super::routes::connection_routes;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PullRequestRoutingPermission {
    #[default]
    Off,
    Read,
    ReadWrite,
}

impl PullRequestRoutingPermission {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Read => "read",
            Self::ReadWrite => "read-write",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoredPullRequestRoutingPermission {
    pub environment_id: String,
    pub connection_key: String,
    pub permission: PullRequestRoutingPermission,
}

/// 信任绑定在已保存端点上，而不是 server 自报的环境 id。
/// 多 route 时用排序后的 key 数组，只重排保持信任，新增/改地址会撤销。
pub fn pull_request_routing_connection_key(entry: &ConnectionCatalogEntry) -> Option<String> {
    let routes: Vec<_> = connection_routes(entry)
        .into_iter()
        .filter(|route| {
            !matches!(
                &route.profile,
                Some(ConnectionProfile::BearerConnectionProfile { learned: true, .. })
            )
        })
        .collect();
    if routes.len() == 1 {
        return route_connection_key(&routes[0].target, routes[0].profile.as_ref());
    }
    let keys: Option<Vec<String>> = routes
        .iter()
        .map(|route| route_connection_key(&route.target, route.profile.as_ref()))
        .collect();
    keys.map(|mut keys| {
        keys.sort();
        serde_json::to_string(&keys).unwrap_or_default()
    })
}

fn route_connection_key(
    target: &ConnectionTarget,
    profile: Option<&ConnectionProfile>,
) -> Option<String> {
    let tag = match target {
        ConnectionTarget::PrimaryConnectionTarget { .. } => "PrimaryConnectionTarget",
        ConnectionTarget::BearerConnectionTarget { .. } => "BearerConnectionTarget",
        ConnectionTarget::RelayConnectionTarget { .. } => "RelayConnectionTarget",
        ConnectionTarget::SshConnectionTarget { .. } => "SshConnectionTarget",
    };
    if target.is_relay() {
        return Some(
            serde_json::to_string(&serde_json::json!([tag, target.environment_id()]))
                .unwrap_or_default(),
        );
    }
    if target.is_ssh() {
        let ConnectionProfile::SshConnectionProfile { target: ssh, .. } = profile? else {
            return None;
        };
        return Some(
            serde_json::to_string(&serde_json::json!([
                tag,
                target.environment_id(),
                ssh.alias,
                ssh.hostname,
                ssh.username,
                ssh.port
            ]))
            .unwrap_or_default(),
        );
    }
    let (http_base, ws_base) = match target {
        ConnectionTarget::PrimaryConnectionTarget {
            http_base_url,
            ws_base_url,
            ..
        } => (http_base_url.as_str(), ws_base_url.as_str()),
        ConnectionTarget::BearerConnectionTarget { .. } => match profile? {
            ConnectionProfile::BearerConnectionProfile {
                http_base_url,
                ws_base_url,
                ..
            } => (http_base_url.as_str(), ws_base_url.as_str()),
            ConnectionProfile::SshConnectionProfile { .. } => return None,
        },
        ConnectionTarget::RelayConnectionTarget { .. }
        | ConnectionTarget::SshConnectionTarget { .. } => unreachable!(),
    };
    let http = url::Url::parse(http_base).ok()?;
    let ws = url::Url::parse(ws_base).ok()?;
    if !matches!(http.scheme(), "http" | "https")
        || !matches!(ws.scheme(), "ws" | "wss")
        || !http.username().is_empty()
        || http.password().is_some()
        || !ws.username().is_empty()
        || ws.password().is_some()
    {
        return None;
    }
    let normalized = |url: &url::Url| url.as_str().trim_end_matches('/').to_owned();
    Some(
        serde_json::to_string(&serde_json::json!([
            tag,
            target.environment_id(),
            normalized(&http),
            normalized(&ws)
        ]))
        .unwrap_or_default(),
    )
}

pub fn pull_request_routing_permission_for(
    entry: &ConnectionCatalogEntry,
    permissions: &[StoredPullRequestRoutingPermission],
) -> PullRequestRoutingPermission {
    let Some(key) = pull_request_routing_connection_key(entry) else {
        return PullRequestRoutingPermission::Off;
    };
    permissions
        .iter()
        .find(|permission| permission.connection_key == key)
        .map(|permission| permission.permission)
        .unwrap_or(PullRequestRoutingPermission::Off)
}

/// `summarizePullRequestRouting`（`PullRequestRoutingSettings.tsx:27-47`）：
/// 先 `read-write` 组再 `read` 组，组内标签用 `", "` 拼接，两组用 `" · "` 拼接。
pub fn summarize_pull_request_routing<'a>(
    entries: impl IntoIterator<Item = (&'a str, PullRequestRoutingPermission)>,
) -> Option<String> {
    let entries: Vec<(&str, PullRequestRoutingPermission)> = entries.into_iter().collect();
    let mut groups = Vec::new();
    for permission in [
        PullRequestRoutingPermission::ReadWrite,
        PullRequestRoutingPermission::Read,
    ] {
        let labels: Vec<&str> = entries
            .iter()
            .filter(|(_, value)| *value == permission)
            .map(|(label, _)| *label)
            .collect();
        if labels.is_empty() {
            continue;
        }
        let suffix = match permission {
            PullRequestRoutingPermission::ReadWrite => "read and act",
            _ => "read PRs",
        };
        groups.push(format!("{} {suffix}", labels.join(", ")));
    }
    if groups.is_empty() {
        None
    } else {
        Some(groups.join(" · "))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::connection::catalog::{BearerNetwork, DesktopSshEnvironmentTarget};

    fn bearer_entry(http: &str, ws: &str) -> ConnectionCatalogEntry {
        ConnectionCatalogEntry::new(
            ConnectionTarget::bearer("env-1", "Remote", "conn-1"),
            Some(ConnectionProfile::bearer(
                "conn-1", "env-1", "Remote", http, ws,
            )),
            true,
        )
    }

    #[test]
    fn key_binds_protocols_and_trims_trailing_slashes() {
        let entry = bearer_entry("https://remote.example/", "wss://remote.example/");
        let key = pull_request_routing_connection_key(&entry).unwrap();
        assert_eq!(
            key,
            r#"["BearerConnectionTarget","env-1","https://remote.example","wss://remote.example"]"#
        );

        let changed_http = bearer_entry("https://different.example", "wss://remote.example/");
        assert_ne!(
            pull_request_routing_connection_key(&changed_http).unwrap(),
            key
        );
        let bad_protocol = bearer_entry("ftp://remote.example", "wss://remote.example");
        assert_eq!(pull_request_routing_connection_key(&bad_protocol), None);
        let userinfo = bearer_entry("https://user@remote.example", "wss://remote.example");
        assert_eq!(pull_request_routing_connection_key(&userinfo), None);
    }

    #[test]
    fn relay_and_ssh_keys_use_target_identity() {
        let relay =
            ConnectionCatalogEntry::new(ConnectionTarget::relay("env-1", "Remote"), None, true);
        assert_eq!(
            pull_request_routing_connection_key(&relay).unwrap(),
            r#"["RelayConnectionTarget","env-1"]"#
        );

        let ssh = ConnectionCatalogEntry::new(
            ConnectionTarget::ssh("env-1", "Box", "ssh-1"),
            Some(ConnectionProfile::ssh(
                "ssh-1",
                "env-1",
                "Box",
                DesktopSshEnvironmentTarget {
                    alias: "box".into(),
                    hostname: "box.example".into(),
                    username: Some("aa".into()),
                    port: Some(22),
                },
            )),
            true,
        );
        assert_eq!(
            pull_request_routing_connection_key(&ssh).unwrap(),
            r#"["SshConnectionTarget","env-1","box","box.example","aa",22]"#
        );
        let no_profile =
            ConnectionCatalogEntry::new(ConnectionTarget::ssh("env-1", "Box", "ssh-1"), None, true);
        assert_eq!(pull_request_routing_connection_key(&no_profile), None);
    }

    #[test]
    fn multiple_routes_sort_keys_ignore_learned_and_reorder_keeps_trust() {
        let primary = ConnectionCatalogEntry {
            target: ConnectionTarget::bearer("env-1", "Remote", "a"),
            profile: Some(ConnectionProfile::bearer(
                "a",
                "env-1",
                "Remote",
                "https://a.example",
                "wss://a.example",
            )),
            alternate_routes: vec![
                crate::connection::catalog::ConnectionRoute::new(
                    ConnectionTarget::bearer("env-1", "Remote", "b"),
                    Some(ConnectionProfile::bearer(
                        "b",
                        "env-1",
                        "Remote",
                        "https://b.example",
                        "wss://b.example",
                    )),
                ),
                crate::connection::catalog::ConnectionRoute::new(
                    ConnectionTarget::bearer("env-1", "Remote", "learned:x"),
                    Some(ConnectionProfile::BearerConnectionProfile {
                        connection_id: "learned:x".into(),
                        environment_id: "env-1".into(),
                        label: "Remote".into(),
                        http_base_url: "https://learned.example".into(),
                        ws_base_url: "wss://learned.example".into(),
                        learned: true,
                        authorization: None,
                        network: Some(BearerNetwork::Tailscale),
                        paired_over: None,
                    }),
                ),
            ],
            enabled: true,
            pinned: false,
            unsupported_reason: None,
            server_update_required: false,
        };
        let key = pull_request_routing_connection_key(&primary).unwrap();
        assert_eq!(
            key,
            r#"["[\"BearerConnectionTarget\",\"env-1\",\"https://a.example\",\"wss://a.example\"]","[\"BearerConnectionTarget\",\"env-1\",\"https://b.example\",\"wss://b.example\"]"]"#
        );

        let reordered = ConnectionCatalogEntry {
            target: primary.alternate_routes[0].target.clone(),
            profile: primary.alternate_routes[0].profile.clone(),
            alternate_routes: vec![crate::connection::catalog::ConnectionRoute {
                target: primary.target.clone(),
                profile: primary.profile.clone(),
            }],
            ..primary.clone()
        };
        assert_eq!(
            pull_request_routing_connection_key(&reordered).unwrap(),
            key
        );

        let permissions = vec![StoredPullRequestRoutingPermission {
            environment_id: "env-1".into(),
            connection_key: key.clone(),
            permission: PullRequestRoutingPermission::Read,
        }];
        assert_eq!(
            pull_request_routing_permission_for(&reordered, &permissions),
            PullRequestRoutingPermission::Read
        );
        assert_eq!(
            pull_request_routing_permission_for(
                &bearer_entry("https://changed.example", "wss://changed.example"),
                &permissions
            ),
            PullRequestRoutingPermission::Off
        );
    }

    #[test]
    fn summary_groups_read_write_before_read_and_joins_labels() {
        use PullRequestRoutingPermission::{Off, Read, ReadWrite};
        assert_eq!(summarize_pull_request_routing([("A", Off)]), None);
        assert_eq!(
            summarize_pull_request_routing([
                ("A", Read),
                ("B", ReadWrite),
                ("C", Read),
                ("D", ReadWrite),
            ]),
            Some("B, D read and act · A, C read PRs".to_owned())
        );
    }
}
