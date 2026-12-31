//! `ExecutionEnvironmentCapabilities` 的强类型子集与解析，对应 t3code
//! `packages/contracts/src/environment.ts:94-297`。

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::ServerConfig;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ServerSelfUpdateCapability {
    BootService,
    Respawn,
    DesktopManaged,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "kebab-case",
    rename_all_fields = "camelCase"
)]
pub enum ServerInstallation {
    Npx,
    PnpmDlx,
    Bunx,
    NpmGlobal { prefix: String },
    T3Launcher { launcher: String, base_dir: String },
}

/// `ExecutionEnvironmentCapabilities` 中 Environments 页面依赖的字段。
/// 缺失或非 `true` 一律视为不支持（旧 server 兼容性判断的唯一来源）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ExecutionEnvironmentCapabilities {
    pub environment_name: bool,
    pub environment_icon: bool,
    pub server_self_update: Option<ServerSelfUpdateCapability>,
    pub server_installation: Option<ServerInstallation>,
    pub npm_release_lookup: bool,
    pub server_self_update_progress: bool,
    pub server_update_staging: bool,
    pub server_update_thread_continuation: bool,
    pub desktop_app_update: bool,
    pub desktop_app_channel_switch: bool,
    pub pull_requests: bool,
    pub pull_request_checks: bool,
    pub peer_links: bool,
    pub mcp_mode_limit_header: bool,
    pub link_fence: bool,
    pub link_thread_stream: bool,
    pub link_client_pairing: bool,
    pub link_pairing_for_link: bool,
    pub peer_link_pairing_codes: bool,
    pub mcp_approval_codes: bool,
    pub mcp_hosted_approval: bool,
    pub connection_probe: bool,
    pub local_server_stop: bool,
    pub text_generator_updates: bool,
    pub secret_source_check: bool,
    pub project_settings_overrides: bool,
    pub project_provider_instance_overrides: bool,
    pub usage_limit_sources: bool,
    pub provider_workspace_snapshots_on_demand: bool,
    pub model_catalog_refresh: bool,
}

fn flag(value: &Value, key: &str) -> bool {
    value.get(key).and_then(Value::as_bool).unwrap_or(false)
}

impl ExecutionEnvironmentCapabilities {
    pub fn from_json(value: &Value) -> Self {
        let server_self_update = value
            .get("serverSelfUpdate")
            .cloned()
            .and_then(|raw| serde_json::from_value(raw).ok());
        let server_installation = value
            .get("serverInstallation")
            .cloned()
            .and_then(|raw| serde_json::from_value(raw).ok());
        Self {
            environment_name: flag(value, "environmentName"),
            environment_icon: flag(value, "environmentIcon"),
            server_self_update,
            server_installation,
            npm_release_lookup: flag(value, "npmReleaseLookup"),
            server_self_update_progress: flag(value, "serverSelfUpdateProgress"),
            server_update_staging: flag(value, "serverUpdateStaging"),
            server_update_thread_continuation: flag(value, "serverUpdateThreadContinuation"),
            desktop_app_update: flag(value, "desktopAppUpdate"),
            desktop_app_channel_switch: flag(value, "desktopAppChannelSwitch"),
            pull_requests: flag(value, "pullRequests"),
            pull_request_checks: flag(value, "pullRequestChecks"),
            peer_links: flag(value, "peerLinks"),
            mcp_mode_limit_header: flag(value, "mcpModeLimitHeader"),
            link_fence: flag(value, "linkFence"),
            link_thread_stream: flag(value, "linkThreadStream"),
            link_client_pairing: flag(value, "linkClientPairing"),
            link_pairing_for_link: flag(value, "linkPairingForLink"),
            peer_link_pairing_codes: flag(value, "peerLinkPairingCodes"),
            mcp_approval_codes: flag(value, "mcpApprovalCodes"),
            mcp_hosted_approval: flag(value, "mcpHostedApproval"),
            connection_probe: flag(value, "connectionProbe"),
            local_server_stop: flag(value, "localServerStop"),
            text_generator_updates: flag(value, "textGeneratorUpdates"),
            secret_source_check: flag(value, "secretSourceCheck"),
            project_settings_overrides: flag(value, "projectSettingsOverrides"),
            project_provider_instance_overrides: flag(value, "projectProviderInstanceOverrides"),
            usage_limit_sources: flag(value, "usageLimitSources"),
            provider_workspace_snapshots_on_demand: flag(
                value,
                "providerWorkspaceSnapshotsOnDemand",
            ),
            model_catalog_refresh: flag(value, "modelCatalogRefresh"),
        }
    }

    pub fn from_config(config: &ServerConfig) -> Self {
        Self::from_json(&config.environment.capabilities)
    }

    /// `offersLinkedEnvironments(config)`（`linkRequest.ts:28`）：server 支持 peerLinks
    /// 且 managedPolicy 未禁用 linkedEnvironments。
    pub fn offers_linked_environments(config: &ServerConfig) -> bool {
        let capabilities = Self::from_config(config);
        capabilities.peer_links
            && config
                .managed_policy
                .as_ref()
                .and_then(|policy| policy.get("limits"))
                .and_then(|limits| limits.get("linkedEnvironments"))
                .and_then(Value::as_bool)
                != Some(false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_all_documented_capabilities_and_requires_explicit_true() {
        let capabilities = ExecutionEnvironmentCapabilities::from_json(&serde_json::json!({
            "environmentName": true,
            "environmentIcon": true,
            "serverSelfUpdate": "respawn",
            "serverInstallation": { "kind": "npm-global", "prefix": "/usr/local" },
            "npmReleaseLookup": true,
            "serverSelfUpdateProgress": true,
            "serverUpdateStaging": true,
            "serverUpdateThreadContinuation": true,
            "desktopAppUpdate": true,
            "desktopAppChannelSwitch": true,
            "pullRequests": true,
            "pullRequestChecks": true,
            "peerLinks": true,
            "mcpModeLimitHeader": true,
            "linkFence": true,
            "linkThreadStream": true,
            "linkClientPairing": true,
            "linkPairingForLink": true,
            "peerLinkPairingCodes": true,
            "mcpApprovalCodes": true,
            "mcpHostedApproval": true,
            "connectionProbe": true,
            "localServerStop": true,
            "textGeneratorUpdates": true,
            "secretSourceCheck": true,
            "projectSettingsOverrides": true,
            "projectProviderInstanceOverrides": true,
            "usageLimitSources": true,
            "providerWorkspaceSnapshotsOnDemand": true,
            "modelCatalogRefresh": true
        }));
        assert!(capabilities.environment_name);
        assert!(capabilities.environment_icon);
        assert_eq!(
            capabilities.server_self_update,
            Some(ServerSelfUpdateCapability::Respawn)
        );
        assert_eq!(
            capabilities.server_installation,
            Some(ServerInstallation::NpmGlobal {
                prefix: "/usr/local".into()
            })
        );
        assert!(capabilities.npm_release_lookup);
        assert!(capabilities.peer_links);
        assert!(capabilities.connection_probe);
        assert!(capabilities.local_server_stop);
        assert!(capabilities.text_generator_updates);
        assert!(capabilities.secret_source_check);
        assert!(capabilities.project_settings_overrides);
        assert!(capabilities.project_provider_instance_overrides);
        assert!(capabilities.usage_limit_sources);
        assert!(capabilities.provider_workspace_snapshots_on_demand);
        assert!(capabilities.model_catalog_refresh);

        let empty = ExecutionEnvironmentCapabilities::from_json(&serde_json::json!({}));
        assert_eq!(empty, ExecutionEnvironmentCapabilities::default());
        assert!(!empty.environment_name);
        let wrong_type = ExecutionEnvironmentCapabilities::from_json(&serde_json::json!({
            "environmentName": "yes",
            "serverSelfUpdate": "unknown-method",
            "serverInstallation": { "kind": "unknown" }
        }));
        assert!(!wrong_type.environment_name);
        assert_eq!(wrong_type.server_self_update, None);
        assert_eq!(wrong_type.server_installation, None);
    }

    #[test]
    fn parses_installation_variants() {
        for raw in [
            serde_json::json!({ "kind": "npx" }),
            serde_json::json!({ "kind": "pnpm-dlx" }),
            serde_json::json!({ "kind": "bunx" }),
        ] {
            assert!(
                serde_json::from_value::<ServerInstallation>(raw).is_ok(),
                "should parse installation variant"
            );
        }
        let launcher: ServerInstallation = serde_json::from_value(serde_json::json!({
            "kind": "t3-launcher",
            "launcher": "/home/aa/.local/bin/t3",
            "baseDir": "/home/aa/.local/share/t3"
        }))
        .unwrap();
        assert_eq!(
            launcher,
            ServerInstallation::T3Launcher {
                launcher: "/home/aa/.local/bin/t3".into(),
                base_dir: "/home/aa/.local/share/t3".into()
            }
        );
    }
}
