//! Server settings 中客户端设置页当前使用的强类型子集。
//!
//! 对齐 t3code `ServerSettings`（`packages/contracts/src/settings.ts`）里的
//! Maintenance / Providers Advanced 字段；未知设置仍留在原始 `ServerConfig.settings`。

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::ServerConfig;
use crate::background_activity::{BackgroundActivitySettings, parse_optional_millis};

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelFavorite {
    pub provider: String,
    pub model: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderModelPreferences {
    #[serde(default)]
    pub hidden_models: Vec<String>,
    #[serde(default)]
    pub model_order: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ServerSettingsSnapshot {
    /// `enableProviderUpdateChecks`，默认 true。
    pub enable_provider_update_checks: bool,
    /// `autoUpdateProviders`，默认 false。
    pub auto_update_providers: bool,
    /// `continueThreadsAfterServerUpdate`，默认 true。
    pub continue_threads_after_server_update: bool,
    /// `keepAwakeWhileAgentsWork`，默认 true。
    pub keep_awake_while_agents_work: bool,
    /// `requireConnectDeviceApproval`，默认 false。
    pub require_connect_device_approval: bool,
    /// `enablePreviewTunnel`，默认 true。
    pub preview_tunnel: bool,
    pub background_activity: BackgroundActivitySettings,
    pub legacy_background_activity_profile: Option<String>,
    pub legacy_provider_health_refresh_interval_ms: Option<u64>,
    pub favorites: Vec<ModelFavorite>,
    pub provider_model_preferences: BTreeMap<String, ProviderModelPreferences>,
    /// `environmentName`：空字符串/missing 表示使用机器名。
    pub environment_name: Option<String>,
    /// `environmentIcon`：`null` 表示跟随 `platform.machine`。
    pub environment_icon: Option<String>,
}

impl Default for ServerSettingsSnapshot {
    fn default() -> Self {
        Self {
            enable_provider_update_checks: true,
            auto_update_providers: false,
            continue_threads_after_server_update: true,
            keep_awake_while_agents_work: true,
            require_connect_device_approval: false,
            preview_tunnel: true,
            background_activity: BackgroundActivitySettings::default(),
            legacy_background_activity_profile: None,
            legacy_provider_health_refresh_interval_ms: None,
            favorites: Vec::new(),
            provider_model_preferences: BTreeMap::new(),
            environment_name: None,
            environment_icon: None,
        }
    }
}

fn bool_setting(settings: Option<&Value>, key: &str, default: bool) -> bool {
    settings
        .and_then(|settings| settings.get(key))
        .and_then(Value::as_bool)
        .unwrap_or(default)
}

impl ServerSettingsSnapshot {
    pub fn from_config(config: &ServerConfig) -> Self {
        let settings = config.settings.as_ref();
        let mut snapshot = Self {
            enable_provider_update_checks: bool_setting(
                settings,
                "enableProviderUpdateChecks",
                true,
            ),
            auto_update_providers: bool_setting(settings, "autoUpdateProviders", false),
            continue_threads_after_server_update: bool_setting(
                settings,
                "continueThreadsAfterServerUpdate",
                true,
            ),
            keep_awake_while_agents_work: bool_setting(settings, "keepAwakeWhileAgentsWork", true),
            require_connect_device_approval: bool_setting(
                settings,
                "requireConnectDeviceApproval",
                false,
            ),
            preview_tunnel: bool_setting(settings, "enablePreviewTunnel", true),
            ..Self::default()
        };
        if let Some(value) = settings.and_then(|settings| settings.get("backgroundActivity"))
            && let Ok(background_activity) =
                serde_json::from_value::<BackgroundActivitySettings>(value.clone())
        {
            snapshot.background_activity = background_activity;
        }
        snapshot.legacy_background_activity_profile = settings
            .and_then(|settings| settings.get("backgroundActivityProfile"))
            .and_then(Value::as_str)
            .map(str::to_owned);
        snapshot.legacy_provider_health_refresh_interval_ms = settings
            .and_then(|settings| settings.get("providerHealthRefreshInterval"))
            .and_then(|value| parse_optional_millis(Some(value)));
        if let Some(favorites) = settings.and_then(|settings| settings.get("favorites"))
            && let Ok(parsed) = serde_json::from_value::<Vec<ModelFavorite>>(favorites.clone())
        {
            snapshot.favorites = parsed;
        }
        if let Some(preferences) =
            settings.and_then(|settings| settings.get("providerModelPreferences"))
            && let Ok(parsed) = serde_json::from_value::<BTreeMap<String, ProviderModelPreferences>>(
                preferences.clone(),
            )
        {
            snapshot.provider_model_preferences = parsed;
        }
        snapshot.environment_name = settings
            .and_then(|settings| settings.get("environmentName"))
            .and_then(Value::as_str)
            .map(str::to_owned);
        snapshot.environment_icon = settings
            .and_then(|settings| settings.get("environmentIcon"))
            .and_then(Value::as_str)
            .map(str::to_owned);
        snapshot
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config_with_settings(settings: Value) -> ServerConfig {
        serde_json::from_value(serde_json::json!({
            "cwd": "/repo",
            "environment": {
                "environmentId": "local",
                "label": "Local",
                "serverVersion": "0.1.18",
                "platform": { "os": "linux", "arch": "x64" }
            },
            "settings": settings
        }))
        .unwrap()
    }

    #[test]
    fn defaults_match_upstream_server_settings() {
        let snapshot = ServerSettingsSnapshot::from_config(&config_with_settings(Value::Null));
        assert!(snapshot.enable_provider_update_checks);
        assert!(!snapshot.auto_update_providers);
        assert!(snapshot.continue_threads_after_server_update);
        assert!(snapshot.keep_awake_while_agents_work);
        assert!(!snapshot.require_connect_device_approval);
        assert!(snapshot.preview_tunnel);
    }

    #[test]
    fn parses_maintenance_and_provider_advanced_settings() {
        let snapshot =
            ServerSettingsSnapshot::from_config(&config_with_settings(serde_json::json!({
                "enableProviderUpdateChecks": false,
                "autoUpdateProviders": true,
                "continueThreadsAfterServerUpdate": false,
                "keepAwakeWhileAgentsWork": false,
                "requireConnectDeviceApproval": true,
                "enablePreviewTunnel": false,
                "backgroundActivity": {
                    "schemaVersion": 1,
                    "profile": "custom",
                    "baseProfile": "balanced",
                    "overrides": { "providerHealthRefreshInterval": 60000 }
                }
            })));
        assert!(!snapshot.enable_provider_update_checks);
        assert!(snapshot.auto_update_providers);
        assert!(!snapshot.continue_threads_after_server_update);
        assert!(!snapshot.keep_awake_while_agents_work);
        assert!(snapshot.require_connect_device_approval);
        assert!(!snapshot.preview_tunnel);
        assert_eq!(
            snapshot
                .background_activity
                .overrides
                .provider_health_refresh_interval,
            Some(60_000)
        );
    }

    #[test]
    fn parses_provider_model_preferences_and_favorites() {
        let snapshot = ServerSettingsSnapshot::from_config(&config_with_settings(
            serde_json::json!({
                "favorites": [
                    { "provider": "codex", "model": "gpt-5.4" },
                    { "provider": "codex", "model": "gpt-5.4-mini" }
                ],
                "providerModelPreferences": {
                    "codex": { "hiddenModels": ["gpt-5.4-mini"], "modelOrder": ["gpt-5.4-mini", "gpt-5.4"] }
                }
            }),
        ));
        assert_eq!(snapshot.favorites.len(), 2);
        assert_eq!(snapshot.favorites[0].provider, "codex");
        assert_eq!(snapshot.favorites[1].model, "gpt-5.4-mini");
        let codex = &snapshot.provider_model_preferences["codex"];
        assert_eq!(codex.hidden_models, ["gpt-5.4-mini"]);
        assert_eq!(codex.model_order, ["gpt-5.4-mini", "gpt-5.4"]);
    }

    #[test]
    fn malformed_model_preferences_fall_back_to_empty() {
        let snapshot =
            ServerSettingsSnapshot::from_config(&config_with_settings(serde_json::json!({
                "favorites": "bad",
                "providerModelPreferences": { "codex": "bad" }
            })));
        assert!(snapshot.favorites.is_empty());
        assert!(snapshot.provider_model_preferences.is_empty());
    }

    #[test]
    fn parses_legacy_background_activity_fields() {
        let snapshot =
            ServerSettingsSnapshot::from_config(&config_with_settings(serde_json::json!({
                "backgroundActivityProfile": "battery-saver",
                "providerHealthRefreshInterval": 45000
            })));
        assert_eq!(
            snapshot.legacy_background_activity_profile.as_deref(),
            Some("battery-saver")
        );
        assert_eq!(
            snapshot.legacy_provider_health_refresh_interval_ms,
            Some(45_000)
        );
    }
}
