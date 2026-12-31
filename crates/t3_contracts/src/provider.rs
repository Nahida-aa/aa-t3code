//! Provider snapshot 契约：对齐 t3code `packages/contracts/src/server.ts`
//! 的 `ServerProvider` / `ServerProviderAuth` / `ServerProviderModel` 与
//! `packages/contracts/src/providerInstance.ts` 的 `ProviderInstanceConfig`。
//!
//! 强类型解析设置页需要的字段；`ProviderInstanceConfig.extra` 保留未来/未知顶层字段，
//! 避免 toggle 或局部编辑时无损写回丢失 server 仍需保存的配置。

use std::collections::BTreeMap;

use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::Value;

use crate::ServerConfig;
use crate::model::ModelCapabilities;
use crate::provider_setup::ServerProviderSetup;
use crate::secret_reference::SecretReference;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerProviderAuth {
    #[serde(default)]
    pub status: String,
    #[serde(rename = "type", default, skip_serializing_if = "Option::is_none")]
    pub auth_type: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub email: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub action: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub can_logout: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subscription_sharing: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub profile_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workspace_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub endpoint: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub endpoint_unknown: Option<bool>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerProviderModel {
    #[serde(default)]
    pub slug: String,
    #[serde(default)]
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub short_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sub_provider: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub aliases: Vec<String>,
    #[serde(default)]
    pub is_custom: bool,
    #[serde(default)]
    pub is_default: bool,
    #[serde(default)]
    pub is_legacy: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub badge: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notice: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub supports_text_generation: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub supports_audio_input: Option<bool>,
    #[serde(default)]
    pub capabilities: Option<ModelCapabilities>,
}

impl ServerProviderModel {
    /// `capabilities.optionDescriptors` 是否提供推理强度控制。
    pub fn has_reasoning_control(&self) -> bool {
        self.capabilities
            .as_ref()
            .is_some_and(ModelCapabilities::has_reasoning_control)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerProviderNativeSessions {
    #[serde(default)]
    pub can_list: bool,
    #[serde(default)]
    pub can_load: bool,
    #[serde(default)]
    pub can_resume: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub can_delete: Option<bool>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerProviderRuntimePaths {
    pub home_path: String,
    #[serde(default)]
    pub shadow_home_path: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerProviderSubProvider {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unavailable_reason: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerProviderUpdateRequiredModel {
    pub slug: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub badge: Option<String>,
    pub min_version: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerProviderVersionAdvisory {
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub current_version: Option<String>,
    #[serde(default)]
    pub latest_version: Option<String>,
    #[serde(default)]
    pub update_command: Option<String>,
    #[serde(default)]
    pub can_update: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub can_install_version: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub check_failed: Option<bool>,
    #[serde(default)]
    pub checked_at: Option<String>,
    #[serde(default)]
    pub message: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerProviderCompatibilityAdvisory {
    #[serde(default)]
    pub status: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub latest_version_status: Option<String>,
    #[serde(default)]
    pub message: Option<String>,
    #[serde(default)]
    pub recommended_version: Option<String>,
    #[serde(default)]
    pub recommended_range: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerProviderUpdateState {
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub started_at: Option<String>,
    #[serde(default)]
    pub finished_at: Option<String>,
    #[serde(default)]
    pub message: Option<String>,
    #[serde(default)]
    pub output: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerProvider {
    #[serde(default)]
    pub instance_id: String,
    #[serde(default)]
    pub driver: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub display_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accent_color: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon_url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub badge_label: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub supported_runtime_modes: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub supports_conversation_rollback: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub supports_text_generation: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub investigates_checkout: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub show_interaction_mode_toggle: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reports_context_window: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub configurable_providers: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub native_sessions: Option<ServerProviderNativeSessions>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runtime_paths: Option<ServerProviderRuntimePaths>,
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub installed: bool,
    #[serde(default)]
    pub version: Option<String>,
    #[serde(default)]
    pub installed_version: Option<String>,
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub auth: ServerProviderAuth,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub checked_at: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub availability: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unavailable_reason: Option<String>,
    #[serde(default)]
    pub models: Vec<ServerProviderModel>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sub_providers: Vec<ServerProviderSubProvider>,
    #[serde(default)]
    pub models_retained: bool,
    #[serde(default)]
    pub models_incomplete: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub update_required_models: Vec<ServerProviderUpdateRequiredModel>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub usage_limits: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version_advisory: Option<ServerProviderVersionAdvisory>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub compatibility_advisory: Option<ServerProviderCompatibilityAdvisory>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub update_state: Option<ServerProviderUpdateState>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub setup: Option<ServerProviderSetup>,
}

impl ServerProvider {
    pub fn is_available(&self) -> bool {
        self.availability.as_deref() != Some("unavailable")
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ProviderInstanceEnvironmentValue {
    String(String),
    Secret(SecretReference),
}

impl Default for ProviderInstanceEnvironmentValue {
    fn default() -> Self {
        Self::String(String::new())
    }
}

impl ProviderInstanceEnvironmentValue {
    pub fn as_plain(&self) -> Option<&str> {
        match self {
            Self::String(value) => Some(value),
            Self::Secret(_) => None,
        }
    }

    pub fn as_secret(&self) -> Option<&SecretReference> {
        match self {
            Self::Secret(secret) => Some(secret),
            Self::String(_) => None,
        }
    }
}

/// `ProviderInstanceEnvironmentVariable`：内存中 `value` 可以是明文或 `SecretReference`；
/// wire 上 secret 引用编码为 `value: ""` + `secret`，解码时还原为 `value: secret, sensitive: true`。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ProviderInstanceEnvironmentVariable {
    pub name: String,
    pub value: ProviderInstanceEnvironmentValue,
    pub sensitive: bool,
    pub value_redacted: Option<bool>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct StoredProviderInstanceEnvironmentVariable {
    #[serde(default)]
    name: String,
    #[serde(default)]
    value: String,
    #[serde(default)]
    sensitive: bool,
    #[serde(default)]
    value_redacted: Option<bool>,
    #[serde(default)]
    secret: Option<SecretReference>,
}

impl<'de> Deserialize<'de> for ProviderInstanceEnvironmentVariable {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let stored = StoredProviderInstanceEnvironmentVariable::deserialize(deserializer)?;
        let (value, sensitive) = match stored.secret {
            Some(secret) => (ProviderInstanceEnvironmentValue::Secret(secret), true),
            None => (
                ProviderInstanceEnvironmentValue::String(stored.value),
                stored.sensitive,
            ),
        };
        Ok(Self {
            name: stored.name,
            value,
            sensitive,
            value_redacted: stored.value_redacted,
        })
    }
}

impl Serialize for ProviderInstanceEnvironmentVariable {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        #[derive(Serialize)]
        #[serde(rename_all = "camelCase")]
        struct Stored<'a> {
            name: &'a str,
            value: &'a str,
            sensitive: bool,
            #[serde(skip_serializing_if = "Option::is_none")]
            value_redacted: &'a Option<bool>,
            #[serde(skip_serializing_if = "Option::is_none")]
            secret: Option<&'a SecretReference>,
        }
        match &self.value {
            ProviderInstanceEnvironmentValue::String(value) => Stored {
                name: &self.name,
                value,
                sensitive: self.sensitive,
                value_redacted: &self.value_redacted,
                secret: None,
            }
            .serialize(serializer),
            ProviderInstanceEnvironmentValue::Secret(secret) => Stored {
                name: &self.name,
                value: "",
                sensitive: true,
                value_redacted: &self.value_redacted,
                secret: Some(secret),
            }
            .serialize(serializer),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ProviderUsageAccess {
    Allowed,
    Denied,
}

/// `providerInstances` map entry；`extra` 保留未来/未知顶层字段以便无损写回。
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderInstanceConfig {
    #[serde(default)]
    pub driver: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub display_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub accent_color: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub environment: Option<Vec<ProviderInstanceEnvironmentVariable>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub enabled: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub usage_access: Option<ProviderUsageAccess>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub config: Option<Value>,
    #[serde(flatten)]
    pub extra: serde_json::Map<String, Value>,
}

impl ProviderInstanceConfig {
    pub fn new(driver: impl Into<String>) -> Self {
        Self {
            driver: driver.into(),
            ..Self::default()
        }
    }

    /// `config.enabled` 布尔标记（旧配置可能用内层 enabled 控制关闭）。
    pub fn config_enabled(&self) -> Option<bool> {
        self.config.as_ref()?.as_object()?.get("enabled")?.as_bool()
    }

    /// 写入 `config.enabled`；已有非对象 config 时不覆盖。
    pub fn set_config_enabled(&mut self, enabled: bool) {
        if let Some(Value::Object(config)) = self.config.as_mut()
            && config.get("enabled").and_then(Value::as_bool) == Some(false)
        {
            config.insert("enabled".into(), Value::Bool(enabled));
        }
    }
}

/// 对齐 `ProviderInstanceMutation`：随 `server.updateSettings` 的 `providerInstanceMutation` 发送。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(
    tag = "operation",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum ProviderInstanceMutation {
    Create {
        instance_id: String,
        instance: ProviderInstanceConfig,
    },
    Upsert {
        instance_id: String,
        instance: ProviderInstanceConfig,
    },
    Remove {
        instance_id: String,
    },
}

/// 默认实例 ID 即 driver 名。
pub fn default_instance_id_for_driver(driver: &str) -> String {
    driver.to_owned()
}

/// `server.updateProvider` 输入。
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerProviderUpdateInput {
    pub provider: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_version: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub instance_id: Option<String>,
}

/// `server.updateProvider` / `server.refreshProviders` 的返回。
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerProviderUpdatedPayload {
    #[serde(default)]
    pub providers: Vec<ServerProvider>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ProviderSnapshot {
    pub providers: Vec<ServerProvider>,
    pub instances: BTreeMap<String, ProviderInstanceConfig>,
}

impl ProviderSnapshot {
    /// 从 server config snapshot 的 `providers` / `settings.providerInstances` 解析；
    /// 缺失或格式不兼容时回退为空，不影响设置页其它 section。
    pub fn from_config(config: &ServerConfig) -> Self {
        let providers = config
            .providers
            .as_ref()
            .and_then(|value| serde_json::from_value::<Vec<ServerProvider>>(value.clone()).ok())
            .unwrap_or_default();
        let instances = config
            .settings
            .as_ref()
            .and_then(|settings| settings.get("providerInstances"))
            .and_then(|value| {
                serde_json::from_value::<BTreeMap<String, ProviderInstanceConfig>>(value.clone())
                    .ok()
            })
            .unwrap_or_default();
        Self {
            providers,
            instances,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_full_provider_snapshot_and_preserves_unknown_instance_fields() {
        let config: ServerConfig = serde_json::from_value(serde_json::json!({
            "cwd": "/repo",
            "environment": {
                "environmentId": "local",
                "label": "Local",
                "serverVersion": "0.1.18",
                "platform": { "os": "linux", "arch": "x64", "machine": "desktop" }
            },
            "providers": [
                {
                    "instanceId": "codex",
                    "driver": "codex",
                    "displayName": "Work Codex",
                    "iconUrl": "https://example.test/icon.svg",
                    "badgeLabel": "Beta",
                    "supportedRuntimeModes": ["auto"],
                    "supportsTextGeneration": true,
                    "nativeSessions": { "canList": true, "canLoad": true, "canResume": false },
                    "runtimePaths": { "homePath": "/home/me/.codex", "shadowHomePath": null },
                    "enabled": true,
                    "installed": true,
                    "version": "0.55.0",
                    "installedVersion": "0.55.1",
                    "status": "ready",
                    "checkedAt": "2026-12-31T00:00:00Z",
                    "auth": {
                        "status": "authenticated",
                        "type": "chatgpt",
                        "label": "ChatGPT Pro",
                        "email": "user@example.com",
                        "action": { "kind": "url" },
                        "subscriptionSharing": true,
                        "profileId": "p1",
                        "workspaceId": "w1",
                        "endpointUnknown": true
                    },
                    "models": [
                        {
                            "slug": "gpt-5.4",
                            "name": "GPT-5.4",
                            "aliases": ["5.4"],
                            "isCustom": false,
                            "isDefault": true,
                            "isLegacy": false,
                            "supportsTextGeneration": false,
                            "supportsAudioInput": true,
                            "capabilities": {
                                "optionDescriptors": [
                                    { "id": "reasoningEffort", "label": "Reasoning", "type": "select", "options": [] }
                                ]
                            }
                        }
                    ],
                    "subProviders": [{ "name": "fast", "unavailableReason": "signed out" }],
                    "modelsRetained": true,
                    "modelsIncomplete": true,
                    "updateRequiredModels": [
                        { "slug": "gpt-6", "name": "GPT-6", "badge": "new", "minVersion": "0.60.0" }
                    ],
                    "usageLimits": { "windows": [] },
                    "versionAdvisory": {
                        "status": "behind_latest",
                        "currentVersion": "0.55.0",
                        "latestVersion": "0.60.0",
                        "updateCommand": "npm i -g codex",
                        "canUpdate": true,
                        "canInstallVersion": true,
                        "checkFailed": false,
                        "checkedAt": "2026-12-31T00:00:00Z",
                        "message": "Update available"
                    },
                    "compatibilityAdvisory": {
                        "status": "graceful",
                        "latestVersionStatus": "unsupported",
                        "message": null,
                        "recommendedVersion": "0.55.0",
                        "recommendedRange": "^0.55"
                    },
                    "updateState": {
                        "status": "idle",
                        "startedAt": null,
                        "finishedAt": null,
                        "message": null,
                        "output": null
                    },
                    "setup": { "canAuthenticate": true, "canInstall": true }
                }
            ],
            "settings": {
                "providerInstances": {
                    "codex": {
                        "driver": "codex",
                        "enabled": true,
                        "usageAccess": "allowed",
                        "environment": [
                            { "name": "OPENAI_KEY", "value": "", "sensitive": true, "secret": { "provider": "vault", "reference": "op://k" } },
                            { "name": "BASE_URL", "value": "https://api.test", "sensitive": false }
                        ],
                        "config": { "enabled": true },
                        "futureField": "keep-me"
                    }
                }
            }
        }))
        .unwrap();
        let snapshot = ProviderSnapshot::from_config(&config);
        assert_eq!(snapshot.providers.len(), 1);
        let provider = &snapshot.providers[0];
        assert_eq!(provider.instance_id, "codex");
        assert_eq!(provider.badge_label.as_deref(), Some("Beta"));
        assert_eq!(provider.supports_text_generation, Some(true));
        assert_eq!(provider.models[0].aliases, ["5.4"]);
        assert!(provider.models[0].supports_audio_input == Some(true));
        assert!(provider.models[0].has_reasoning_control());
        assert_eq!(
            provider.update_state.as_ref().map(|s| s.status.as_str()),
            Some("idle")
        );
        assert!(
            provider
                .version_advisory
                .as_ref()
                .is_some_and(|a| a.can_update)
        );

        let instance = &snapshot.instances["codex"];
        assert_eq!(instance.enabled, Some(true));
        assert_eq!(instance.usage_access, Some(ProviderUsageAccess::Allowed));
        let environment = instance.environment.as_ref().unwrap();
        assert_eq!(environment.len(), 2);
        assert_eq!(
            environment[0].value,
            ProviderInstanceEnvironmentValue::Secret(SecretReference::new("vault", "op://k"))
        );
        assert!(environment[0].sensitive);

        let wire = serde_json::to_value(instance).unwrap();
        assert_eq!(wire["usageAccess"], "allowed");
        assert_eq!(wire["environment"][0]["value"], "");
        assert_eq!(wire["environment"][0]["sensitive"], true);
        assert_eq!(wire["environment"][0]["secret"]["provider"], "vault");
        assert_eq!(wire["futureField"], "keep-me");
    }

    #[test]
    fn environment_secret_decoding_forces_sensitive_and_round_trips() {
        let variable: ProviderInstanceEnvironmentVariable =
            serde_json::from_value(serde_json::json!({
                "name": "TOKEN",
                "value": "ignored",
                "sensitive": false,
                "secret": { "provider": "1Password", "reference": "op://v/i/f" }
            }))
            .unwrap();
        assert_eq!(variable.name, "TOKEN");
        assert!(variable.sensitive);
        assert_eq!(
            variable.value,
            ProviderInstanceEnvironmentValue::Secret(SecretReference::new(
                "1Password",
                "op://v/i/f"
            ))
        );
        let wire = serde_json::to_value(&variable).unwrap();
        assert_eq!(wire["value"], "");
        assert_eq!(wire["sensitive"], true);
        assert_eq!(wire["secret"]["provider"], "1Password");
    }

    #[test]
    fn instance_mutation_serializes_camel_case_operation() {
        let create = ProviderInstanceMutation::Create {
            instance_id: "work".into(),
            instance: ProviderInstanceConfig::new("codex"),
        };
        let wire = serde_json::to_value(&create).unwrap();
        assert_eq!(wire["operation"], "create");
        assert_eq!(wire["instanceId"], "work");
        assert_eq!(wire["instance"]["driver"], "codex");

        let remove = ProviderInstanceMutation::Remove {
            instance_id: "work".into(),
        };
        let wire = serde_json::to_value(&remove).unwrap();
        assert_eq!(wire["operation"], "remove");
        assert_eq!(wire["instanceId"], "work");
        assert_eq!(default_instance_id_for_driver("codex"), "codex");
    }

    #[test]
    fn malformed_snapshot_falls_back_to_empty() {
        let config: ServerConfig = serde_json::from_value(serde_json::json!({
            "cwd": "/repo",
            "environment": {
                "environmentId": "local",
                "label": "Local",
                "serverVersion": "0.1.18",
                "platform": { "os": "linux", "arch": "x64" }
            },
            "providers": { "not": "an array" },
            "settings": { "providerInstances": "bad" }
        }))
        .unwrap();
        let snapshot = ProviderSnapshot::from_config(&config);
        assert!(snapshot.providers.is_empty());
        assert!(snapshot.instances.is_empty());
    }
}
