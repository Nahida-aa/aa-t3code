//! Provider settings 纯逻辑（对齐 t3code `providerStatus.ts` /
//! `providerInstanceSettings.ts` / `settings.ts resolveProviderInstanceEnabled`）。
//!
//! 负责把 server config snapshot 里的 provider 列表与 `providerInstances` 配置
//! 派生为设置页可渲染的 `ProviderRow`，并提供开关切换时无损更新 instance 配置的纯函数。

use std::collections::{BTreeMap, HashSet};

use t3_contracts::provider::{ProviderInstanceConfig, ServerProvider};

const DEFAULT_DISABLED_PROVIDER_DRIVERS: &[&str] = &[
    "cursor",
    "githubCopilot",
    "fx",
    "kiro",
    "muse",
    "pi",
    "opencode",
    "antigravity",
];

fn default_enabled_for_driver(driver: &str) -> bool {
    !DEFAULT_DISABLED_PROVIDER_DRIVERS.contains(&driver)
}

/// 对齐 `resolveProviderInstanceEnabled`：grok 恒为关；`enabled: false` 或
/// `config.enabled: false` 优先关；否则 `enabled ?? config.enabled ?? driver 默认`。
pub fn resolve_provider_instance_enabled(instance: &ProviderInstanceConfig) -> bool {
    if instance.driver == "grok" {
        return false;
    }
    let config_enabled = instance.config_enabled();
    if instance.enabled == Some(false) || config_enabled == Some(false) {
        return false;
    }
    instance
        .enabled
        .or(config_enabled)
        .unwrap_or_else(|| default_enabled_for_driver(&instance.driver))
}

/// 对齐 `isProviderSwitchFixed`：旧版 grok instance 恒为关，开关不可用。
pub fn is_provider_switch_fixed(driver: &str) -> bool {
    driver == "grok"
}

/// 对齐 `withProviderEnabled`：设置顶层 `enabled`，开启时同时修复
/// `config.enabled: false`，其它字段（含未知字段）保持不变。
pub fn with_provider_enabled(
    mut instance: ProviderInstanceConfig,
    enabled: bool,
) -> ProviderInstanceConfig {
    instance.enabled = Some(enabled);
    if enabled {
        instance.set_config_enabled(true);
    }
    instance
}

pub fn toggle_provider_instance(
    existing: Option<&ProviderInstanceConfig>,
    driver: &str,
    enabled: bool,
) -> ProviderInstanceConfig {
    let base = existing
        .cloned()
        .unwrap_or_else(|| ProviderInstanceConfig::new(driver));
    with_provider_enabled(base, enabled)
}

fn humanize_driver(driver: &str) -> String {
    match driver {
        "claudeAgent" => "Claude Agent".into(),
        "githubCopilot" => "GitHub Copilot".into(),
        "acpRegistry" => "ACP Registry".into(),
        _ => {
            let mut out = String::new();
            for (idx, ch) in driver.chars().enumerate() {
                if ch.is_uppercase() && idx > 0 {
                    out.push(' ');
                }
                if idx == 0 {
                    out.extend(ch.to_uppercase());
                } else {
                    out.push(ch);
                }
            }
            out
        }
    }
}

pub fn provider_instance_name(
    instance: Option<&ProviderInstanceConfig>,
    provider: Option<&ServerProvider>,
    driver: &str,
) -> String {
    if let Some(name) = instance
        .and_then(|instance| instance.display_name.as_deref())
        .map(str::trim)
        .filter(|name| !name.is_empty())
    {
        return name.to_owned();
    }
    if let Some(name) = provider
        .and_then(|provider| provider.display_name.as_deref())
        .map(str::trim)
        .filter(|name| !name.is_empty())
    {
        return name.to_owned();
    }
    humanize_driver(driver)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProviderStatusTone {
    Success,
    Warning,
    Danger,
    Muted,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProviderRow {
    pub instance_id: String,
    pub driver: String,
    pub name: String,
    pub enabled: bool,
    pub switch_locked: bool,
    pub tone: ProviderStatusTone,
    pub headline: String,
    pub detail: String,
    pub auth_label: Option<String>,
    pub auth_email: Option<String>,
    pub auth_endpoint: Option<String>,
    pub version_label: Option<String>,
    pub model_count: usize,
    pub models: Vec<String>,
    pub installed: bool,
}

/// 对齐 `providerAuthLabel`：自定义端点使用友好文案；否则取 server label / type。
fn provider_auth_label(provider: &ServerProvider) -> Option<String> {
    if provider.auth.auth_type.as_deref() == Some("customEndpoint") {
        return Some("Custom API endpoint".into());
    }
    let label = provider
        .auth
        .label
        .as_deref()
        .map(str::trim)
        .filter(|label| !label.is_empty());
    match label {
        Some(label) => Some(
            label
                .strip_suffix(" Subscription")
                .unwrap_or(label)
                .to_owned(),
        ),
        None => provider
            .auth
            .auth_type
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_owned),
    }
}

fn version_label(provider: &ServerProvider) -> Option<String> {
    if !provider.installed {
        return None;
    }
    let raw = provider
        .installed_version
        .as_deref()
        .or(provider.version.as_deref())?
        .trim();
    if raw.is_empty() {
        return None;
    }
    if raw.starts_with(|ch: char| ch.is_ascii_digit()) {
        Some(format!("v{raw}"))
    } else {
        Some(raw.to_owned())
    }
}

fn unavailable_tone(provider: &ServerProvider) -> ProviderStatusTone {
    if !provider.installed || provider.auth.status == "unauthenticated" {
        ProviderStatusTone::Warning
    } else {
        ProviderStatusTone::Danger
    }
}

/// 对齐 `getProviderInstanceSummary` 的核心状态文案（不含 ACP 检查中特殊分支）。
fn provider_summary(
    provider: Option<&ServerProvider>,
    enabled: bool,
) -> (ProviderStatusTone, String, String, Option<String>) {
    if !enabled {
        return (
            ProviderStatusTone::Muted,
            "Off".into(),
            provider
                .and_then(|provider| provider.message.clone())
                .unwrap_or_else(|| "Turn this provider on to use it in new threads.".into()),
            None,
        );
    }
    let Some(provider) = provider else {
        return (
            ProviderStatusTone::Muted,
            "Checking provider status".into(),
            "Waiting for the server to report installation and authentication details.".into(),
            None,
        );
    };
    if provider.availability.as_deref() == Some("unavailable") {
        return (
            unavailable_tone(provider),
            "Unavailable".into(),
            provider
                .unavailable_reason
                .clone()
                .or_else(|| provider.message.clone())
                .unwrap_or_else(|| "The provider failed its startup checks.".into()),
            None,
        );
    }
    if !provider.installed {
        return (
            ProviderStatusTone::Warning,
            "Not installed".into(),
            provider
                .message
                .clone()
                .unwrap_or_else(|| "This provider's command-line tool wasn't found.".into()),
            None,
        );
    }
    if provider.auth.status == "unauthenticated" {
        let label = provider_auth_label(provider);
        let headline = match &label {
            Some(label) => format!("Not signed in · {label}"),
            None => "Not signed in".into(),
        };
        return (
            ProviderStatusTone::Warning,
            headline,
            provider.message.clone().unwrap_or_default(),
            label,
        );
    }
    if provider.status == "warning" {
        return (
            ProviderStatusTone::Warning,
            "Needs attention".into(),
            provider.message.clone().unwrap_or_else(|| {
                "The provider is installed, but the server could not fully verify it.".into()
            }),
            None,
        );
    }
    if provider.status == "error" {
        return (
            ProviderStatusTone::Danger,
            "Unavailable".into(),
            provider
                .message
                .clone()
                .unwrap_or_else(|| "The provider failed its startup checks.".into()),
            None,
        );
    }
    if provider.auth.status == "authenticated" {
        let label = provider_auth_label(provider);
        let headline = match &label {
            Some(label) => format!("Signed in · {label}"),
            None => "Signed in".into(),
        };
        return (
            ProviderStatusTone::Success,
            headline,
            provider.message.clone().unwrap_or_default(),
            label,
        );
    }
    (
        ProviderStatusTone::Success,
        "Ready".into(),
        provider.message.clone().unwrap_or_default(),
        None,
    )
}

/// 从一个 provider 与其显式 instance 配置派生设置页行模型。
fn row_for(
    instance_id: String,
    driver: String,
    provider: Option<&ServerProvider>,
    instance: Option<&ProviderInstanceConfig>,
) -> ProviderRow {
    let enabled = match instance {
        Some(instance) => resolve_provider_instance_enabled(instance),
        None => provider.is_some_and(|provider| provider.enabled),
    };
    let (tone, headline, detail, auth_label) = provider_summary(provider, enabled);
    let models: Vec<String> = provider
        .map(|provider| {
            provider
                .models
                .iter()
                .map(|model| {
                    if model.name.trim().is_empty() {
                        model.slug.clone()
                    } else {
                        model.name.clone()
                    }
                })
                .collect()
        })
        .unwrap_or_default();
    ProviderRow {
        name: provider_instance_name(instance, provider, &driver),
        switch_locked: is_provider_switch_fixed(&driver),
        tone,
        headline,
        detail,
        auth_label,
        auth_email: provider
            .and_then(|provider| provider.auth.email.as_deref())
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_owned),
        auth_endpoint: provider
            .and_then(|provider| provider.auth.endpoint.as_deref())
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_owned),
        version_label: provider.and_then(version_label),
        model_count: models.len(),
        models,
        installed: provider.is_some_and(|provider| provider.installed),
        instance_id,
        enabled,
        driver,
    }
}

/// 对齐 `deriveProviderInstanceRows`：先按 server provider 顺序，再补显式 instance
/// 中缺失于 server 快照的条目。
pub fn derive_provider_rows(
    providers: &[ServerProvider],
    instances: &BTreeMap<String, ProviderInstanceConfig>,
) -> Vec<ProviderRow> {
    let mut seen = HashSet::new();
    let mut rows = Vec::new();
    for provider in providers {
        seen.insert(provider.instance_id.clone());
        let instance = instances.get(&provider.instance_id);
        let driver = if provider.driver.trim().is_empty() {
            instance
                .map(|instance| instance.driver.clone())
                .unwrap_or_else(|| provider.instance_id.clone())
        } else {
            provider.driver.clone()
        };
        rows.push(row_for(
            provider.instance_id.clone(),
            driver,
            Some(provider),
            instance,
        ));
    }
    for (instance_id, instance) in instances {
        if seen.contains(instance_id) {
            continue;
        }
        let driver = if instance.driver.trim().is_empty() {
            instance_id.clone()
        } else {
            instance.driver.clone()
        };
        rows.push(row_for(instance_id.clone(), driver, None, Some(instance)));
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    fn provider(instance_id: &str, driver: &str, enabled: bool) -> ServerProvider {
        ServerProvider {
            instance_id: instance_id.into(),
            driver: driver.into(),
            enabled,
            installed: true,
            status: "ready".into(),
            auth: t3_contracts::provider::ServerProviderAuth {
                status: "authenticated".into(),
                auth_type: Some("chatgpt".into()),
                label: Some("ChatGPT Pro Subscription".into()),
                ..Default::default()
            },
            ..Default::default()
        }
    }

    fn instance(
        driver: &str,
        enabled: Option<bool>,
        config: Option<serde_json::Value>,
    ) -> ProviderInstanceConfig {
        ProviderInstanceConfig {
            driver: driver.into(),
            enabled,
            config,
            ..Default::default()
        }
    }

    #[test]
    fn enabled_resolution_matches_upstream_defaults_and_flags() {
        assert!(!resolve_provider_instance_enabled(&instance(
            "grok",
            Some(true),
            None
        )));
        assert!(!resolve_provider_instance_enabled(&instance(
            "codex",
            Some(false),
            None
        )));
        assert!(!resolve_provider_instance_enabled(&instance(
            "codex",
            Some(true),
            Some(serde_json::json!({ "enabled": false }))
        )));
        assert!(resolve_provider_instance_enabled(&instance(
            "codex", None, None
        )));
        assert!(!resolve_provider_instance_enabled(&instance(
            "cursor", None, None
        )));
        assert!(resolve_provider_instance_enabled(&instance(
            "cursor",
            None,
            Some(serde_json::json!({ "enabled": true }))
        )));
    }

    #[test]
    fn toggle_preserves_unknown_fields_and_repairs_config_enabled() {
        let mut existing = instance(
            "codex",
            Some(true),
            Some(serde_json::json!({ "enabled": false, "setupMode": "managed" })),
        );
        existing.extra.insert(
            "usageAccess".into(),
            serde_json::Value::String("allowed".into()),
        );
        let next = toggle_provider_instance(Some(&existing), "codex", true);
        assert_eq!(next.enabled, Some(true));
        assert_eq!(
            next.config
                .as_ref()
                .and_then(|v| v.get("enabled"))
                .and_then(Value::as_bool),
            Some(true)
        );
        assert_eq!(
            next.config
                .as_ref()
                .and_then(|v| v.get("setupMode"))
                .and_then(Value::as_str),
            Some("managed")
        );
        assert_eq!(
            next.extra.get("usageAccess").and_then(Value::as_str),
            Some("allowed")
        );
    }

    #[test]
    fn derives_rows_with_status_summary_names_and_missing_explicit_instances() {
        let mut providers = vec![
            provider("codex", "codex", true),
            provider("claudeAgent", "claudeAgent", true),
        ];
        providers[1].installed = false;
        providers[1].auth.status = "unauthenticated".into();
        let mut instances = BTreeMap::new();
        let mut codex_cfg = instance("codex", None, None);
        codex_cfg.display_name = Some("Work Codex".into());
        instances.insert("codex".into(), codex_cfg);
        instances.insert("custom".into(), instance("opencode", None, None));

        let rows = derive_provider_rows(&providers, &instances);
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[0].name, "Work Codex");
        assert_eq!(rows[0].tone, ProviderStatusTone::Success);
        assert_eq!(rows[0].headline, "Signed in · ChatGPT Pro");
        assert_eq!(rows[1].headline, "Not installed");
        assert_eq!(rows[1].tone, ProviderStatusTone::Warning);
        assert_eq!(rows[2].instance_id, "custom");
        assert_eq!(rows[2].name, "Opencode");
        assert!(!rows[2].enabled);
        assert_eq!(rows[2].headline, "Off");
    }

    #[test]
    fn exposes_trimmed_auth_email_and_endpoint_for_account_details() {
        let mut codex = provider("codex", "codex", true);
        codex.auth.email = Some("  user@example.com  ".into());
        codex.auth.endpoint = Some(" https://api.example.com/v1 ".into());
        let rows = derive_provider_rows(&[codex], &BTreeMap::new());
        assert_eq!(rows[0].auth_email.as_deref(), Some("user@example.com"));
        assert_eq!(
            rows[0].auth_endpoint.as_deref(),
            Some("https://api.example.com/v1")
        );

        let mut blank = provider("claudeAgent", "claudeAgent", true);
        blank.auth.email = Some("   ".into());
        blank.auth.endpoint = Some(String::new());
        let rows = derive_provider_rows(&[blank], &BTreeMap::new());
        assert_eq!(rows[0].auth_email, None);
        assert_eq!(rows[0].auth_endpoint, None);
    }
}
