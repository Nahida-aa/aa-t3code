//! Provider snapshot 契约：对齐 t3code `packages/contracts/src/server.ts`
//! 的 `ServerProvider` / `ServerProviderAuth` / `ServerProviderModel` 与
//! `packages/contracts/src/providerInstance.ts` 的 `ProviderInstanceConfig`。
//!
//! 只解析 Provider Settings 首屏所需的字段；客户端写回 provider instance 时
//! 必须保留未知字段（`extra` flatten），避免丢掉 `environment`、`usageAccess` 等
//! 当前 UI 不编辑但 server 仍需保存的配置。

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::ServerConfig;
use crate::background_activity::{BackgroundActivitySettings, parse_optional_millis};

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerProviderAuth {
    #[serde(default)]
    pub status: String,
    #[serde(rename = "type", default)]
    pub auth_type: Option<String>,
    pub label: Option<String>,
    pub email: Option<String>,
    pub endpoint: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerProviderModel {
    #[serde(default)]
    pub slug: String,
    #[serde(default)]
    pub name: String,
    pub short_name: Option<String>,
    pub sub_provider: Option<String>,
    #[serde(default)]
    pub is_custom: bool,
    #[serde(default)]
    pub is_default: bool,
    pub badge: Option<String>,
    pub notice: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerProvider {
    #[serde(default)]
    pub instance_id: String,
    #[serde(default)]
    pub driver: String,
    pub display_name: Option<String>,
    pub accent_color: Option<String>,
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub installed: bool,
    pub version: Option<String>,
    pub installed_version: Option<String>,
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub auth: ServerProviderAuth,
    pub message: Option<String>,
    pub availability: Option<String>,
    pub unavailable_reason: Option<String>,
    #[serde(default)]
    pub models: Vec<ServerProviderModel>,
}

/// `providerInstances` map entry；`extra` 保留未知字段以便 toggle 时无损写回。
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderInstanceConfig {
    #[serde(default)]
    pub driver: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub display_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub accent_color: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub enabled: Option<bool>,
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

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ProviderSnapshot {
    pub providers: Vec<ServerProvider>,
    pub instances: BTreeMap<String, ProviderInstanceConfig>,
    /// `settings.autoUpdateProviders`：是否在无 agent 工作时自动更新 provider CLI。
    pub auto_update_providers: bool,
    /// `settings.backgroundActivity` 原始结构。
    pub background_activity: BackgroundActivitySettings,
    /// 旧版 `settings.backgroundActivityProfile`（仅 backgroundActivity 仍是默认值时生效）。
    pub legacy_background_activity_profile: Option<String>,
    /// 旧版 `settings.providerHealthRefreshInterval`（毫秒）。
    pub legacy_provider_health_refresh_interval_ms: Option<u64>,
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
        let settings_value = config.settings.as_ref();
        let auto_update_providers = settings_value
            .and_then(|settings| settings.get("autoUpdateProviders"))
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let background_activity = settings_value
            .and_then(|settings| settings.get("backgroundActivity"))
            .and_then(|value| {
                serde_json::from_value::<BackgroundActivitySettings>(value.clone()).ok()
            })
            .unwrap_or_default();
        let legacy_background_activity_profile = settings_value
            .and_then(|settings| settings.get("backgroundActivityProfile"))
            .and_then(Value::as_str)
            .map(str::to_owned);
        let legacy_provider_health_refresh_interval_ms = settings_value
            .and_then(|settings| settings.get("providerHealthRefreshInterval"))
            .and_then(|value| parse_optional_millis(Some(value)));
        Self {
            providers,
            instances,
            auto_update_providers,
            background_activity,
            legacy_background_activity_profile,
            legacy_provider_health_refresh_interval_ms,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_provider_snapshot_and_preserves_unknown_instance_fields() {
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
                    "enabled": true,
                    "installed": true,
                    "version": "0.55.0",
                    "status": "ready",
                    "auth": { "status": "authenticated", "type": "chatgpt", "label": "ChatGPT Pro" },
                    "models": [
                        { "slug": "gpt-5.4", "name": "GPT-5.4", "isCustom": false, "isDefault": true }
                    ]
                }
            ],
            "settings": {
                "autoUpdateProviders": true,
                "backgroundActivity": {
                    "schemaVersion": 1,
                    "profile": "custom",
                    "baseProfile": "balanced",
                    "overrides": { "providerHealthRefreshInterval": 60000 }
                },
                "providerInstances": {
                    "codex": {
                        "driver": "codex",
                        "enabled": true,
                        "config": { "enabled": true },
                        "environment": { "OPENAI_KEY": "redacted" },
                        "usageAccess": "allowed"
                    }
                }
            }
        }))
        .unwrap();
        let snapshot = ProviderSnapshot::from_config(&config);
        assert_eq!(snapshot.providers.len(), 1);
        assert!(snapshot.auto_update_providers);
        assert_eq!(
            snapshot
                .background_activity
                .overrides
                .provider_health_refresh_interval,
            Some(60_000)
        );
        assert_eq!(snapshot.providers[0].instance_id, "codex");
        assert_eq!(snapshot.providers[0].auth.status, "authenticated");
        assert_eq!(snapshot.providers[0].models[0].slug, "gpt-5.4");
        let instance = &snapshot.instances["codex"];
        assert_eq!(instance.enabled, Some(true));
        assert_eq!(
            instance.extra.get("usageAccess").and_then(Value::as_str),
            Some("allowed")
        );
        let wire = serde_json::to_value(instance).unwrap();
        assert_eq!(
            wire.pointer("/environment/OPENAI_KEY")
                .and_then(Value::as_str),
            Some("redacted")
        );
        assert_eq!(
            wire.get("usageAccess").and_then(Value::as_str),
            Some("allowed")
        );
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
