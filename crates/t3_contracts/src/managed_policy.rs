//! 对齐 t3code `packages/contracts/src/managedPolicy.ts` 的 `ManagedPolicySummary`
//! 中 Provider 设置页需要的策略视图与判定。

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::ServerConfig;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ManagedProviderLimits {
    /// 缺失表示允许所有 driver。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub allowed_drivers: Option<Vec<String>>,
    /// 每个 driver 被锁定字段的 dot path：`config.binaryPath`、
    /// `config.launchArgs`、`environment.<NAME>` 或裸 `environment`。
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub locked_instance_fields: BTreeMap<String, Vec<String>>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ManagedPolicySummaryLimits {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_runtime_mode: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub providers: Option<ManagedProviderLimits>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ManagedPolicySummary {
    #[serde(default)]
    pub organization: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub support_url: Option<String>,
    #[serde(default)]
    pub locked_settings: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limits: Option<ManagedPolicySummaryLimits>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ManagedInstanceLocks {
    /// 实例 `config` 内不可改的 key。
    pub config_keys: BTreeSet<String>,
    /// 不可编辑、改名或删除的环境变量名。
    pub environment_names: BTreeSet<String>,
    /// runtime-mode ceiling 下整个 environment 都由管理员管理。
    pub whole_environment: bool,
    pub reason: String,
}

impl ManagedPolicySummary {
    /// 从 `ServerConfig.managedPolicy` 解析；缺失/格式不兼容视为无策略。
    pub fn from_config(config: &ServerConfig) -> Option<Self> {
        let raw = config.managed_policy.as_ref()?;
        serde_json::from_value(raw.clone()).ok()
    }

    /// 对齐 `isManagedSettingPath`：路径本身被锁、位于被锁设置内，或包含被锁设置。
    pub fn is_path_managed(&self, path: &str) -> bool {
        self.locked_settings.iter().any(|locked| {
            locked == path
                || locked.starts_with(&format!("{path}."))
                || path.starts_with(&format!("{locked}."))
        })
    }

    pub fn is_driver_allowed(&self, driver: &str) -> bool {
        let Some(limits) = self
            .limits
            .as_ref()
            .and_then(|limits| limits.providers.as_ref())
        else {
            return true;
        };
        let Some(allowed) = limits.allowed_drivers.as_ref() else {
            return true;
        };
        allowed.iter().any(|candidate| candidate == driver)
    }

    pub fn managed_instance_locks(&self, driver: &str) -> Option<ManagedInstanceLocks> {
        let paths = self
            .limits
            .as_ref()
            .and_then(|limits| limits.providers.as_ref())
            .and_then(|providers| providers.locked_instance_fields.get(driver))?;
        if paths.is_empty() {
            return None;
        }
        let fields_under = |prefix: &str| -> BTreeSet<String> {
            paths
                .iter()
                .filter_map(|path| path.strip_prefix(prefix).map(str::to_owned))
                .collect()
        };
        Some(ManagedInstanceLocks {
            config_keys: fields_under("config."),
            environment_names: fields_under("environment."),
            whole_environment: paths.iter().any(|path| path == "environment"),
            reason: format!("Managed by {}.", self.organization),
        })
    }

    pub fn disallowed_provider_message(&self, label: &str) -> String {
        let organization = if self.organization.is_empty() {
            "Your organization"
        } else {
            &self.organization
        };
        if self.organization.is_empty() {
            format!("{organization} policy does not allow the {label} provider.")
        } else {
            format!("{organization}'s policy does not allow the {label} provider.")
        }
    }
}

impl ManagedInstanceLocks {
    pub fn locks_config_key(&self, key: &str) -> bool {
        self.config_keys.contains(key)
    }

    pub fn locks_environment_name(&self, name: &str) -> bool {
        self.whole_environment || self.environment_names.contains(name)
    }
}

/// `ServerConfig.managed_policy` 辅助解析（供未强类型化 config 的调用方复用）。
pub fn parse_managed_policy(raw: Option<&Value>) -> Option<ManagedPolicySummary> {
    serde_json::from_value(raw?.clone()).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn policy() -> ManagedPolicySummary {
        serde_json::from_value(serde_json::json!({
            "organization": "Example Corp",
            "supportUrl": "https://example.test/help",
            "lockedSettings": [
                "providerInstances.work",
                "usageLimitSources",
                "autoUpdateProviders"
            ],
            "limits": {
                "providers": {
                    "allowedDrivers": ["codex", "claudeAgent"],
                    "lockedInstanceFields": {
                        "codex": ["config.binaryPath", "environment.OPENAI_BASE_URL"],
                        "claudeAgent": ["environment"]
                    }
                }
            }
        }))
        .unwrap()
    }

    #[test]
    fn parses_policy_and_checks_locked_paths() {
        let policy = policy();
        assert!(policy.is_path_managed("providerInstances.work"));
        assert!(policy.is_path_managed("providerInstances.work.config"));
        assert!(policy.is_path_managed("providerInstances"));
        assert!(!policy.is_path_managed("providerInstances.other"));
        assert!(policy.is_path_managed("autoUpdateProviders"));
    }

    #[test]
    fn checks_allowed_drivers_and_messages() {
        let policy = policy();
        assert!(policy.is_driver_allowed("codex"));
        assert!(!policy.is_driver_allowed("cursor"));
        assert_eq!(
            policy.disallowed_provider_message("Cursor"),
            "Example Corp's policy does not allow the Cursor provider."
        );

        let empty = ManagedPolicySummary::default();
        assert!(empty.is_driver_allowed("anything"));
        assert_eq!(
            empty.disallowed_provider_message("Cursor"),
            "Your organization policy does not allow the Cursor provider."
        );
    }

    #[test]
    fn derives_instance_locks() {
        let policy = policy();
        let codex = policy.managed_instance_locks("codex").unwrap();
        assert!(codex.locks_config_key("binaryPath"));
        assert!(!codex.locks_config_key("launchArgs"));
        assert!(codex.locks_environment_name("OPENAI_BASE_URL"));
        assert!(!codex.whole_environment);
        assert_eq!(codex.reason, "Managed by Example Corp.");

        let claude = policy.managed_instance_locks("claudeAgent").unwrap();
        assert!(claude.whole_environment);
        assert!(claude.locks_environment_name("ANY"));
        assert!(policy.managed_instance_locks("cursor").is_none());
    }

    #[test]
    fn parses_from_server_config_and_ignores_invalid() {
        let config: ServerConfig = serde_json::from_value(serde_json::json!({
            "cwd": "/repo",
            "environment": {
                "environmentId": "local",
                "label": "Local",
                "serverVersion": "0.1.18",
                "platform": { "os": "linux", "arch": "x64" }
            },
            "managedPolicy": { "organization": "Example Corp", "lockedSettings": [] }
        }))
        .unwrap();
        assert_eq!(
            ManagedPolicySummary::from_config(&config)
                .unwrap()
                .organization,
            "Example Corp"
        );

        let invalid: ServerConfig = serde_json::from_value(serde_json::json!({
            "cwd": "/repo",
            "environment": {
                "environmentId": "local",
                "label": "Local",
                "serverVersion": "0.1.18",
                "platform": { "os": "linux", "arch": "x64" }
            },
            "managedPolicy": { "organization": 123 }
        }))
        .unwrap();
        assert!(ManagedPolicySummary::from_config(&invalid).is_none());
    }
}
