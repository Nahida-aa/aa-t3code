//! 连接档案、凭据、注册与目录条目模型，对应 t3code
//! `packages/client-runtime/src/connection/catalog.ts` 与
//! `packages/contracts/src/ipc.ts` 的 `DesktopSshEnvironmentTarget`。

use serde::{Deserialize, Serialize};

use super::model::ConnectionTarget;

/// `DesktopSshEnvironmentTargetSchema`（`ipc.ts:378`）。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DesktopSshEnvironmentTarget {
    pub alias: String,
    pub hostname: String,
    #[serde(default)]
    pub username: Option<String>,
    #[serde(default)]
    pub port: Option<u16>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BearerAuthorization {
    #[serde(rename = "t3-connect")]
    T3Connect,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BearerNetwork {
    #[serde(rename = "tailscale")]
    Tailscale,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BearerPairedOver {
    #[serde(rename = "t3-connect")]
    T3Connect,
}

fn is_false(value: &bool) -> bool {
    !*value
}

/// `ConnectionProfile`：Bearer / Ssh；均带 connectionId / environmentId / label。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "_tag", rename_all_fields = "camelCase")]
pub enum ConnectionProfile {
    BearerConnectionProfile {
        connection_id: String,
        environment_id: String,
        label: String,
        http_base_url: String,
        ws_base_url: String,
        #[serde(default, skip_serializing_if = "is_false")]
        learned: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        authorization: Option<BearerAuthorization>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        network: Option<BearerNetwork>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        paired_over: Option<BearerPairedOver>,
    },
    SshConnectionProfile {
        connection_id: String,
        environment_id: String,
        label: String,
        target: DesktopSshEnvironmentTarget,
    },
}

impl ConnectionProfile {
    pub fn bearer(
        connection_id: impl Into<String>,
        environment_id: impl Into<String>,
        label: impl Into<String>,
        http_base_url: impl Into<String>,
        ws_base_url: impl Into<String>,
    ) -> Self {
        Self::BearerConnectionProfile {
            connection_id: connection_id.into(),
            environment_id: environment_id.into(),
            label: label.into(),
            http_base_url: http_base_url.into(),
            ws_base_url: ws_base_url.into(),
            learned: false,
            authorization: None,
            network: None,
            paired_over: None,
        }
    }

    pub fn ssh(
        connection_id: impl Into<String>,
        environment_id: impl Into<String>,
        label: impl Into<String>,
        target: DesktopSshEnvironmentTarget,
    ) -> Self {
        Self::SshConnectionProfile {
            connection_id: connection_id.into(),
            environment_id: environment_id.into(),
            label: label.into(),
            target,
        }
    }

    pub fn connection_id(&self) -> &str {
        match self {
            Self::BearerConnectionProfile { connection_id, .. }
            | Self::SshConnectionProfile { connection_id, .. } => connection_id,
        }
    }

    pub fn environment_id(&self) -> &str {
        match self {
            Self::BearerConnectionProfile { environment_id, .. }
            | Self::SshConnectionProfile { environment_id, .. } => environment_id,
        }
    }

    pub fn label(&self) -> &str {
        match self {
            Self::BearerConnectionProfile { label, .. }
            | Self::SshConnectionProfile { label, .. } => label,
        }
    }

    pub fn set_label(&mut self, next: &str) {
        match self {
            Self::BearerConnectionProfile { label, .. }
            | Self::SshConnectionProfile { label, .. } => *label = next.to_owned(),
        }
    }

    pub fn is_bearer(&self) -> bool {
        matches!(self, Self::BearerConnectionProfile { .. })
    }

    pub fn is_ssh(&self) -> bool {
        matches!(self, Self::SshConnectionProfile { .. })
    }

    pub fn is_learned(&self) -> bool {
        matches!(self, Self::BearerConnectionProfile { learned: true, .. })
    }

    pub fn http_base_url(&self) -> Option<&str> {
        match self {
            Self::BearerConnectionProfile { http_base_url, .. } => Some(http_base_url),
            Self::SshConnectionProfile { .. } => None,
        }
    }

    pub fn with_learned(mut self, learned: bool) -> Self {
        if let Self::BearerConnectionProfile {
            learned: current, ..
        } = &mut self
        {
            *current = learned;
        }
        self
    }
}

/// `ConnectionCredential`：Bearer token 或 DPoP access token。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "_tag", rename_all_fields = "camelCase")]
pub enum ConnectionCredential {
    BearerConnectionCredential {
        token: String,
    },
    DpopConnectionCredential {
        access_token: String,
        expires_at_epoch_ms: i64,
    },
}

impl ConnectionCredential {
    pub fn bearer(token: impl Into<String>) -> Self {
        Self::BearerConnectionCredential {
            token: token.into(),
        }
    }
}

/// `ConnectionRegistration`：一次注册的结果（Primary 不入 catalog）。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "_tag", rename_all_fields = "camelCase")]
pub enum ConnectionRegistration {
    RelayConnectionRegistration {
        target: ConnectionTarget,
    },
    BearerConnectionRegistration {
        target: ConnectionTarget,
        profile: ConnectionProfile,
        credential: ConnectionCredential,
    },
    SshConnectionRegistration {
        target: ConnectionTarget,
        profile: ConnectionProfile,
        credential: ConnectionCredential,
    },
}

impl ConnectionRegistration {
    pub fn target(&self) -> &ConnectionTarget {
        match self {
            Self::RelayConnectionRegistration { target }
            | Self::BearerConnectionRegistration { target, .. }
            | Self::SshConnectionRegistration { target, .. } => target,
        }
    }
}

/// `ConnectionRoute`：`{ target, profile }`。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConnectionRoute {
    pub target: ConnectionTarget,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub profile: Option<ConnectionProfile>,
}

impl ConnectionRoute {
    pub fn new(target: ConnectionTarget, profile: Option<ConnectionProfile>) -> Self {
        Self { target, profile }
    }

    pub fn without_profile(target: ConnectionTarget) -> Self {
        Self {
            target,
            profile: None,
        }
    }
}

/// `ConnectionCatalogEntry`：目录派生视图（当前目标 + alternate routes）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConnectionCatalogEntry {
    pub target: ConnectionTarget,
    pub profile: Option<ConnectionProfile>,
    pub alternate_routes: Vec<ConnectionRoute>,
    pub enabled: bool,
    pub pinned: bool,
    pub unsupported_reason: Option<String>,
    pub server_update_required: bool,
}

impl ConnectionCatalogEntry {
    pub fn new(
        target: ConnectionTarget,
        profile: Option<ConnectionProfile>,
        enabled: bool,
    ) -> Self {
        Self {
            target,
            profile,
            alternate_routes: Vec::new(),
            enabled,
            pinned: false,
            unsupported_reason: None,
            server_update_required: false,
        }
    }

    pub fn from_registration(registration: &ConnectionRegistration) -> Self {
        match registration {
            ConnectionRegistration::RelayConnectionRegistration { target } => {
                Self::new(target.clone(), None, true)
            }
            ConnectionRegistration::BearerConnectionRegistration {
                target, profile, ..
            }
            | ConnectionRegistration::SshConnectionRegistration {
                target, profile, ..
            } => Self::new(target.clone(), Some(profile.clone()), true),
        }
    }
}

/// `orderPinnedEnvironmentsFirst`：稳定排序，pinned 在前，其余保持原顺序。
pub fn order_pinned_environments_first(entries: &mut [ConnectionCatalogEntry]) {
    entries.sort_by_key(|entry| std::cmp::Reverse(entry.pinned));
}

/// `ConnectionsSettings.tsx` 传给 `LoadBalancingSettings` / `PullRequestRoutingSettings`
/// 的 `loadBalancingEnvironments` 过滤：排除 disabled 与 unsupported，pinned 在前。
pub fn load_balancing_environments(
    entries: Vec<ConnectionCatalogEntry>,
    is_unsupported: impl Fn(&ConnectionCatalogEntry) -> bool,
) -> Vec<ConnectionCatalogEntry> {
    let mut filtered: Vec<ConnectionCatalogEntry> = entries
        .into_iter()
        .filter(|entry| entry.enabled && !is_unsupported(entry))
        .collect();
    order_pinned_environments_first(&mut filtered);
    filtered
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profile_serde_matches_upstream_shape_and_omits_defaults() {
        let profile = ConnectionProfile::bearer(
            "conn-1",
            "env-1",
            "Remote",
            "https://r.example",
            "wss://r.example",
        );
        let value = serde_json::to_value(&profile).unwrap();
        assert_eq!(value["_tag"], "BearerConnectionProfile");
        assert_eq!(value["connectionId"], "conn-1");
        assert_eq!(value["httpBaseUrl"], "https://r.example");
        assert!(value.get("learned").is_none());
        let parsed: ConnectionProfile = serde_json::from_value(value).unwrap();
        assert_eq!(parsed, profile);

        let learned = profile.clone().with_learned(true);
        let value = serde_json::to_value(&learned).unwrap();
        assert_eq!(value["learned"], true);
        assert!(learned.is_learned());
    }

    #[test]
    fn credential_and_ssh_profile_round_trip() {
        let credential: ConnectionCredential = serde_json::from_value(serde_json::json!({
            "_tag": "DpopConnectionCredential",
            "accessToken": "tok",
            "expiresAtEpochMs": 1234
        }))
        .unwrap();
        assert_eq!(
            credential,
            ConnectionCredential::DpopConnectionCredential {
                access_token: "tok".into(),
                expires_at_epoch_ms: 1234
            }
        );

        let target = DesktopSshEnvironmentTarget {
            alias: "box".into(),
            hostname: "box.example".into(),
            username: Some("aa".into()),
            port: Some(22),
        };
        let profile = ConnectionProfile::ssh("conn-ssh", "env-ssh", "Box", target.clone());
        let value = serde_json::to_value(&profile).unwrap();
        assert_eq!(value["_tag"], "SshConnectionProfile");
        assert_eq!(value["target"]["hostname"], "box.example");
        let parsed: ConnectionProfile = serde_json::from_value(value).unwrap();
        assert_eq!(parsed, profile);
    }

    #[test]
    fn load_balancing_environments_excludes_disabled_and_unsupported_and_pins_first() {
        let mut entries = vec![
            ConnectionCatalogEntry::new(
                ConnectionTarget::bearer("env-off", "Off", "conn-off"),
                None,
                false,
            ),
            ConnectionCatalogEntry::new(
                ConnectionTarget::bearer("env-plain", "Plain", "conn-plain"),
                None,
                true,
            ),
            ConnectionCatalogEntry::new(
                ConnectionTarget::bearer("env-unsupported", "Old", "conn-old"),
                None,
                true,
            ),
            ConnectionCatalogEntry::new(
                ConnectionTarget::bearer("env-pinned", "Pinned", "conn-pinned"),
                None,
                true,
            ),
        ];
        entries[3].pinned = true;
        entries[2].unsupported_reason = Some("Client not supported".into());

        let filtered =
            load_balancing_environments(entries, |entry| entry.unsupported_reason.is_some());
        assert_eq!(
            filtered
                .iter()
                .map(|entry| entry.target.environment_id())
                .collect::<Vec<_>>(),
            vec!["env-pinned", "env-plain"]
        );
    }
}
