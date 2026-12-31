//! Server settings 中客户端设置页当前使用的强类型子集。
//!
//! 对齐 t3code `ServerSettings` / `ServerSettingsPatch` / `ServerSettingsError`
//! （`packages/contracts/src/settings.ts`）；未知设置仍留在原始 `ServerConfig.settings`。

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::ServerConfig;
use crate::background_activity::{BackgroundActivitySettings, parse_optional_millis};
use crate::model::ModelSelection;
use crate::provider::{ProviderInstanceConfig, ProviderInstanceMutation};
use crate::secret_reference::SettingsSecretValue;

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

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ModelPreferences {
    pub favorites: Vec<ModelFavorite>,
    pub provider_model_preferences: BTreeMap<String, ProviderModelPreferences>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UsageLimitSourceConfig {
    #[serde(default)]
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    pub url: String,
    #[serde(default)]
    pub management_key: SettingsSecretValue,
    #[serde(default = "default_true")]
    pub enabled: bool,
}

fn default_true() -> bool {
    true
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TextGeneratorConfig {
    #[serde(default)]
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    pub base_url: String,
    #[serde(default)]
    pub api_key: SettingsSecretValue,
    #[serde(default = "default_true")]
    pub enabled: bool,
}

/// patch 里的生成器更新：`{ update: config }` 仅在仍存在时替换，或普通配置整体写入。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum TextGeneratorPatchValue {
    Update { update: TextGeneratorConfig },
    Replace(TextGeneratorConfig),
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SecretProviderConfig {
    #[serde(default)]
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(flatten)]
    pub extra: serde_json::Map<String, Value>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectProviderInstanceOverride {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enabled: Option<bool>,
    #[serde(flatten)]
    pub extra: serde_json::Map<String, Value>,
}

/// 项目级覆盖条目；未知键通过 `extra` round-trip（上游 `keepUnknownOverrideKeys`）。
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectSettingsOverrides {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provider_instances: Option<BTreeMap<String, ProjectProviderInstanceOverride>>,
    #[serde(flatten)]
    pub extra: serde_json::Map<String, Value>,
}

impl ProjectSettingsOverrides {
    pub fn is_empty(&self) -> bool {
        self.extra.is_empty()
            && self
                .provider_instances
                .as_ref()
                .is_none_or(BTreeMap::is_empty)
    }
}

fn parse_typed_map<T: serde::de::DeserializeOwned>(
    settings: Option<&Value>,
    key: &str,
) -> BTreeMap<String, T> {
    let Some(map) = settings
        .and_then(|settings| settings.get(key))
        .and_then(Value::as_object)
    else {
        return BTreeMap::new();
    };
    map.iter()
        .filter(|(_, value)| !value.is_null())
        .filter_map(|(key, value)| {
            serde_json::from_value::<T>(value.clone())
                .ok()
                .map(|parsed| (key.clone(), parsed))
        })
        .collect()
}

#[derive(Clone, Debug, PartialEq)]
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
    pub provider_instances: BTreeMap<String, ProviderInstanceConfig>,
    /// `projectSettingsOverrides`：null 条目不放入 map。
    pub project_settings_overrides: BTreeMap<String, ProjectSettingsOverrides>,
    pub usage_limit_sources: BTreeMap<String, UsageLimitSourceConfig>,
    pub text_generators: BTreeMap<String, TextGeneratorConfig>,
    pub secret_providers: BTreeMap<String, SecretProviderConfig>,
    pub text_generation_model_selection: ModelSelection,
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
            provider_instances: BTreeMap::new(),
            project_settings_overrides: BTreeMap::new(),
            usage_limit_sources: BTreeMap::new(),
            text_generators: BTreeMap::new(),
            secret_providers: BTreeMap::new(),
            text_generation_model_selection: ModelSelection::default_text_generation(),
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
        if let Some(instances) = settings.and_then(|settings| settings.get("providerInstances"))
            && let Ok(parsed) = serde_json::from_value::<BTreeMap<String, ProviderInstanceConfig>>(
                instances.clone(),
            )
        {
            snapshot.provider_instances = parsed;
        }
        if let Some(Value::Object(overrides)) =
            settings.and_then(|settings| settings.get("projectSettingsOverrides"))
        {
            for (project_id, raw) in overrides {
                if raw.is_null() {
                    continue;
                }
                if let Ok(parsed) = serde_json::from_value::<ProjectSettingsOverrides>(raw.clone())
                {
                    snapshot
                        .project_settings_overrides
                        .insert(project_id.clone(), parsed);
                }
            }
        }
        snapshot.usage_limit_sources =
            parse_typed_map::<UsageLimitSourceConfig>(settings, "usageLimitSources");
        snapshot.text_generators =
            parse_typed_map::<TextGeneratorConfig>(settings, "textGenerators");
        snapshot.secret_providers =
            parse_typed_map::<SecretProviderConfig>(settings, "secretProviders");
        if let Some(value) =
            settings.and_then(|settings| settings.get("textGenerationModelSelection"))
            && let Ok(selection) = serde_json::from_value::<ModelSelection>(value.clone())
        {
            snapshot.text_generation_model_selection = selection;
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

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelFavoriteChange {
    pub provider: String,
    pub model: String,
    pub favorite: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelHiddenChange {
    pub provider: String,
    pub model: String,
    pub hidden: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderModelOrderPatch {
    pub provider: String,
    pub model_order: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MigrateModelPreferences {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub favorites: Option<Vec<ModelFavorite>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provider_model_preferences: Option<BTreeMap<String, ProviderModelPreferences>>,
}

/// Provider 设置页使用的强类型 `ServerSettingsPatch` 子集（全部字段可选）。
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerSettingsPatch {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub set_model_favorites: Option<Vec<ModelFavoriteChange>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub set_models_hidden: Option<Vec<ModelHiddenChange>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub set_provider_model_order: Option<ProviderModelOrderPatch>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub favorites: Option<Vec<ModelFavorite>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provider_model_preferences: Option<BTreeMap<String, ProviderModelPreferences>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub migrate_model_preferences: Option<MigrateModelPreferences>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provider_instances: Option<BTreeMap<String, ProviderInstanceConfig>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_settings_overrides: Option<BTreeMap<String, Option<ProjectSettingsOverrides>>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub auto_update_providers: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enable_provider_update_checks: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub continue_threads_after_server_update: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keep_awake_while_agents_work: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub require_connect_device_approval: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enable_preview_tunnel: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub background_activity: Option<BackgroundActivitySettings>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provider_health_refresh_interval: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub usage_limit_sources: Option<BTreeMap<String, Option<UsageLimitSourceConfig>>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text_generators: Option<BTreeMap<String, Option<TextGeneratorPatchValue>>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub secret_providers: Option<BTreeMap<String, Option<SecretProviderConfig>>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text_generation_model_selection: Option<ModelSelection>,
}

impl ServerSettingsPatch {
    /// 是否没有任何要写入的字段。
    pub fn is_empty(&self) -> bool {
        self == &Self::default()
    }
}

/// `server.updateSettings` 的请求载荷（`rpc.ts:1203`）。
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerSettingsUpdatePayload {
    pub patch: ServerSettingsPatch,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provider_instance_mutation: Option<ProviderInstanceMutation>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sparse_result: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub settings_defaults_digest: Option<String>,
}

/// 对齐 `ServerSettingsError`（安全展示文案；`managedBy` 用于权限策略拒绝）。
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerSettingsError {
    #[serde(default)]
    pub settings_path: String,
    #[serde(default)]
    pub operation: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provider_instance_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub environment_variable: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub managed_setting: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub managed_by: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provider_label: Option<String>,
}

impl ServerSettingsError {
    pub fn message(&self) -> String {
        if self.operation == "write-managed-setting" {
            let setting = self.managed_setting.as_deref().unwrap_or("This setting");
            let organization = self.managed_by.as_deref().unwrap_or("your organization");
            return format!("{setting} is managed by {organization} and cannot be changed.");
        }
        if self.operation == "use-disallowed-provider" {
            let organization = self.managed_by.as_deref();
            let label = self
                .provider_label
                .as_deref()
                .or(self.provider_instance_id.as_deref())
                .unwrap_or("this");
            return match organization {
                Some(organization) if !organization.is_empty() => {
                    format!("{organization}'s policy does not allow the {label} provider.")
                }
                _ => format!("Your organization policy does not allow the {label} provider."),
            };
        }
        let provider = self
            .provider_instance_id
            .as_deref()
            .map(|id| format!(" for provider {id}"))
            .unwrap_or_default();
        let variable = self
            .environment_variable
            .as_deref()
            .map(|name| format!(" and environment variable {name}"))
            .unwrap_or_default();
        format!(
            "Server settings {} failed{}{} at {}.",
            self.operation, provider, variable, self.settings_path
        )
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
        assert_eq!(
            snapshot.text_generation_model_selection,
            ModelSelection::default_text_generation()
        );
        assert!(snapshot.project_settings_overrides.is_empty());
        assert!(snapshot.usage_limit_sources.is_empty());
        assert!(snapshot.text_generators.is_empty());
        assert!(snapshot.secret_providers.is_empty());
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

    #[test]
    fn parses_provider_settings_collections_and_project_overrides() {
        let snapshot =
            ServerSettingsSnapshot::from_config(&config_with_settings(serde_json::json!({
                "projectSettingsOverrides": {
                    "p1": {
                        "providerInstances": {
                            "codex": { "enabled": false }
                        },
                        "defaultAutoPull": true
                    },
                    "p2": null,
                    "p3": "bad"
                },
                "usageLimitSources": {
                    "proxy": {
                        "kind": "cliproxy",
                        "url": "http://127.0.0.1:8317",
                        "managementKey": "",
                        "enabled": true
                    },
                    "removed": null
                },
                "textGenerators": {
                    "local": {
                        "kind": "openaiCompatible",
                        "baseUrl": "http://127.0.0.1:11434/v1",
                        "apiKey": "",
                        "enabled": true
                    }
                },
                "secretProviders": {
                    "vault": { "kind": "1password", "label": "Vault", "config": {} }
                },
                "textGenerationModelSelection": {
                    "instanceId": "claudeAgent",
                    "model": "claude-haiku",
                    "options": [{ "id": "reasoningEffort", "value": "high" }]
                }
            })));
        assert_eq!(snapshot.project_settings_overrides.len(), 1);
        let p1 = &snapshot.project_settings_overrides["p1"];
        assert_eq!(
            p1.provider_instances.as_ref().unwrap()["codex"].enabled,
            Some(false)
        );
        assert_eq!(p1.extra["defaultAutoPull"], true);
        assert_eq!(snapshot.usage_limit_sources.len(), 1);
        assert_eq!(snapshot.usage_limit_sources["proxy"].kind, "cliproxy");
        assert_eq!(snapshot.text_generators["local"].kind, "openaiCompatible");
        assert_eq!(
            snapshot.secret_providers["vault"].label.as_deref(),
            Some("Vault")
        );
        assert_eq!(
            snapshot.text_generation_model_selection.instance_id,
            "claudeAgent"
        );
        assert_eq!(snapshot.text_generation_model_selection.options.len(), 1);

        let patch = ServerSettingsPatch {
            project_settings_overrides: Some(BTreeMap::from([(
                "p1".to_string(),
                Some(p1.clone()),
            )])),
            ..Default::default()
        };
        let wire = serde_json::to_value(&patch).unwrap();
        assert_eq!(
            wire["projectSettingsOverrides"]["p1"]["defaultAutoPull"],
            true
        );
        assert_eq!(
            wire["projectSettingsOverrides"]["p1"]["providerInstances"]["codex"]["enabled"],
            false
        );
        assert!(wire.get("providerInstances").is_none());
    }

    #[test]
    fn settings_patch_and_payload_serialize_typed_fields() {
        let patch = ServerSettingsPatch {
            set_model_favorites: Some(vec![ModelFavoriteChange {
                provider: "codex".into(),
                model: "gpt-5.4".into(),
                favorite: true,
            }]),
            set_models_hidden: Some(vec![ModelHiddenChange {
                provider: "codex".into(),
                model: "gpt-4".into(),
                hidden: true,
            }]),
            set_provider_model_order: Some(ProviderModelOrderPatch {
                provider: "codex".into(),
                model_order: vec!["gpt-5.4".into()],
            }),
            provider_instances: Some(BTreeMap::from([(
                "codex".to_string(),
                ProviderInstanceConfig::new("codex"),
            )])),
            usage_limit_sources: Some(BTreeMap::from([
                ("old".to_string(), None),
                (
                    "new".to_string(),
                    Some(UsageLimitSourceConfig {
                        kind: "http".into(),
                        label: None,
                        url: "https://usage.test".into(),
                        management_key: SettingsSecretValue::default(),
                        enabled: true,
                    }),
                ),
            ])),
            auto_update_providers: Some(true),
            text_generation_model_selection: Some(ModelSelection::default_text_generation()),
            ..Default::default()
        };
        let payload = ServerSettingsUpdatePayload {
            patch: patch.clone(),
            provider_instance_mutation: Some(ProviderInstanceMutation::Remove {
                instance_id: "work".into(),
            }),
            sparse_result: None,
            settings_defaults_digest: None,
        };
        let wire = serde_json::to_value(&payload).unwrap();
        assert_eq!(wire["patch"]["setModelFavorites"][0]["model"], "gpt-5.4");
        assert_eq!(wire["patch"]["setModelsHidden"][0]["hidden"], true);
        assert_eq!(
            wire["patch"]["setProviderModelOrder"]["modelOrder"][0],
            "gpt-5.4"
        );
        assert_eq!(
            wire["patch"]["providerInstances"]["codex"]["driver"],
            "codex"
        );
        assert!(wire["patch"]["usageLimitSources"]["old"].is_null());
        assert_eq!(wire["patch"]["autoUpdateProviders"], true);
        assert_eq!(
            wire["patch"]["textGenerationModelSelection"]["model"],
            "gpt-6-luna"
        );
        assert_eq!(wire["providerInstanceMutation"]["operation"], "remove");
        assert!(wire.get("sparseResult").is_none());
        assert!(!patch.is_empty());
        assert!(ServerSettingsPatch::default().is_empty());
    }

    #[test]
    fn parses_and_formats_server_settings_errors() {
        let error: ServerSettingsError = serde_json::from_value(serde_json::json!({
            "_tag": "ServerSettingsError",
            "settingsPath": "providerInstances.codex.enabled",
            "operation": "write-managed-setting",
            "providerInstanceId": "codex",
            "managedSetting": "providerInstances.codex",
            "managedBy": "Example Corp"
        }))
        .unwrap();
        assert_eq!(
            error.message(),
            "providerInstances.codex is managed by Example Corp and cannot be changed."
        );

        let disallowed: ServerSettingsError = serde_json::from_value(serde_json::json!({
            "settingsPath": "providerInstances.cursor",
            "operation": "use-disallowed-provider",
            "providerInstanceId": "cursor",
            "managedBy": "Example Corp",
            "providerLabel": "Cursor"
        }))
        .unwrap();
        assert_eq!(
            disallowed.message(),
            "Example Corp's policy does not allow the Cursor provider."
        );

        let ionic: ServerSettingsError = serde_json::from_value(serde_json::json!({
            "settingsPath": "providerInstances.claudeAgent.environment",
            "operation": "write-file",
            "providerInstanceId": "claudeAgent",
            "environmentVariable": "ANTHROPIC_API_KEY"
        }))
        .unwrap();
        assert_eq!(
            ionic.message(),
            "Server settings write-file failed for provider claudeAgent and environment variable ANTHROPIC_API_KEY at providerInstances.claudeAgent.environment."
        );
    }
}
