//! Provider settings 纯逻辑（对齐 t3code `providerStatus.ts` /
//! `providerUpdate.ts` / `providerInstanceSettings.ts` / `settings.ts`）。
//!
//! 负责把 server config snapshot 里的 provider 列表与 `providerInstances` 配置
//! 派生为设置页可渲染的 `ProviderRow`，并提供开关、项目级覆盖、版本状态、
//! 文本生成 provider 规划与 instance 编辑的纯函数。

use std::collections::{BTreeMap, BTreeSet, HashSet};

use t3_contracts::managed_policy::{ManagedInstanceLocks, ManagedPolicySummary};
use t3_contracts::model::ModelSelection;
use t3_contracts::provider::{
    ProviderInstanceConfig, ProviderInstanceEnvironmentVariable, ProviderInstanceMutation,
    ServerProvider, ServerProviderCompatibilityAdvisory, ServerProviderVersionAdvisory,
};
use t3_contracts::server_settings::{
    ProjectSettingsOverrides, ServerSettingsPatch, ServerSettingsSnapshot,
};

use crate::provider_clients::{
    PROVIDER_CLIENTS, provider_client_definition, provider_driver_label,
};

const ALWAYS_LISTED_DRIVERS: &[&str] = &["codex", "claudeAgent"];
const DEFAULT_ENABLED_DEFAULT_INSTANCES: &[&str] = &["codex", "claudeAgent"];

fn default_enabled_for_driver(driver: &str) -> bool {
    provider_client_definition(driver).is_none_or(|definition| definition.default_enabled)
}

pub fn default_instance_id_for_driver(driver: &str) -> String {
    driver.to_owned()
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

/// 对齐 `resolveProjectProviderInstanceEnabled`：项目覆盖优先于设备配置。
pub fn resolve_project_provider_instance_enabled(
    settings: &ServerSettingsSnapshot,
    project_id: Option<&str>,
    instance_id: &str,
) -> bool {
    let instance_config = settings.provider_instances.get(instance_id);
    if instance_config.is_some_and(|instance| instance.driver == "grok") {
        return false;
    }
    let override_value = project_id.and_then(|project_id| {
        settings
            .project_settings_overrides
            .get(project_id)?
            .provider_instances
            .as_ref()?
            .get(instance_id)?
            .enabled
    });
    if let Some(value) = override_value {
        return value;
    }
    match instance_config {
        Some(instance) => resolve_provider_instance_enabled(instance),
        None => DEFAULT_ENABLED_DEFAULT_INSTANCES.contains(&instance_id),
    }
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

// ---------------------------------------------------------------------------
// Provider instance config editing helpers
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CodexSetupMode {
    Managed,
    Existing,
}

pub fn read_provider_config_text(config: Option<&serde_json::Value>, key: &str) -> Option<String> {
    let value = config?.as_object()?.get(key)?.as_str()?.trim();
    (!value.is_empty()).then(|| value.to_owned())
}

pub fn read_codex_setup_mode(config: Option<&serde_json::Value>) -> CodexSetupMode {
    if read_provider_config_text(config, "setupMode").as_deref() == Some("managed") {
        CodexSetupMode::Managed
    } else {
        CodexSetupMode::Existing
    }
}

pub fn with_codex_setup_mode(
    mut instance: ProviderInstanceConfig,
    mode: CodexSetupMode,
) -> ProviderInstanceConfig {
    let mut config = match instance.config.take() {
        Some(serde_json::Value::Object(config)) => config,
        _ => serde_json::Map::new(),
    };
    config.insert("enabled".into(), serde_json::Value::Bool(true));
    config.insert(
        "setupMode".into(),
        serde_json::Value::String(
            match mode {
                CodexSetupMode::Managed => "managed",
                CodexSetupMode::Existing => "existing",
            }
            .into(),
        ),
    );
    instance.config = Some(serde_json::Value::Object(config));
    instance.enabled = Some(true);
    instance
}

pub fn with_provider_display_name(
    mut instance: ProviderInstanceConfig,
    value: &str,
) -> ProviderInstanceConfig {
    let trimmed = value.trim();
    instance.display_name = (!trimmed.is_empty()).then(|| trimmed.to_owned());
    instance
}

pub fn normalize_provider_accent_color(value: &str) -> Option<String> {
    let trimmed = value.trim();
    if trimmed.len() == 7
        && trimmed.starts_with('#')
        && trimmed[1..].chars().all(|ch| ch.is_ascii_hexdigit())
    {
        Some(trimmed.to_ascii_lowercase())
    } else {
        None
    }
}

pub fn with_provider_accent_color(
    mut instance: ProviderInstanceConfig,
    value: Option<&str>,
) -> ProviderInstanceConfig {
    instance.accent_color = value.and_then(normalize_provider_accent_color);
    instance
}

pub fn with_provider_config(
    mut instance: ProviderInstanceConfig,
    config: Option<serde_json::Value>,
) -> ProviderInstanceConfig {
    instance.config = config;
    instance
}

/// 对齐 `withProviderEnvironment`：过滤空 name，全空时删除字段。
pub fn with_provider_environment(
    mut instance: ProviderInstanceConfig,
    environment: &[ProviderInstanceEnvironmentVariable],
) -> ProviderInstanceConfig {
    let named: Vec<_> = environment
        .iter()
        .filter(|variable| !variable.name.trim().is_empty())
        .cloned()
        .collect();
    instance.environment = (!named.is_empty()).then_some(named);
    instance
}

/// 对齐 `withGenericProviderEnvironment`：专用字段同名的变量由字段接管，避免重复保存。
pub fn with_generic_provider_environment(
    mut instance: ProviderInstanceConfig,
    field_names: &BTreeSet<String>,
    environment: &[ProviderInstanceEnvironmentVariable],
) -> ProviderInstanceConfig {
    let names: HashSet<&str> = environment
        .iter()
        .map(|variable| variable.name.as_str())
        .collect();
    let existing = instance.environment.take().unwrap_or_default();
    let mut merged: Vec<_> = existing
        .into_iter()
        .filter(|variable| {
            field_names.contains(&variable.name) && !names.contains(variable.name.as_str())
        })
        .collect();
    merged.extend(environment.iter().cloned());
    with_provider_environment(instance, &merged)
}

pub fn with_provider_usage_access(
    existing: Option<&ProviderInstanceConfig>,
    driver: &str,
    usage_access: t3_contracts::provider::ProviderUsageAccess,
) -> ProviderInstanceConfig {
    let mut next = existing
        .cloned()
        .unwrap_or_else(|| ProviderInstanceConfig::new(driver));
    next.usage_access = Some(usage_access);
    next
}

// ---------------------------------------------------------------------------
// Display names & summaries
// ---------------------------------------------------------------------------

fn humanize_driver(driver: &str) -> String {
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
    if provider_client_definition(driver).is_some() {
        return provider_driver_label(driver).to_owned();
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

/// 对齐 `isProviderCheckPending`：首次检查完成前的占位快照（ACP 未准备好同形）。
pub fn is_provider_check_pending(provider: &ServerProvider) -> bool {
    !provider.installed && provider.status == "warning" && provider.auth.status == "unknown"
}

fn is_antigravity_sign_in_unchecked(provider: &ServerProvider) -> bool {
    provider.driver == "antigravity"
        && provider.installed
        && provider.status == "warning"
        && provider.auth.status == "unknown"
        && matches!(
            provider.auth.auth_type.as_deref(),
            None | Some("oauth-personal" | "oauth-business")
        )
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProviderStatusKey {
    Disabled,
    Error,
    Neutral,
    Ready,
    Warning,
}

pub fn get_provider_status_key(provider: Option<&ServerProvider>) -> ProviderStatusKey {
    let Some(provider) = provider else {
        return ProviderStatusKey::Warning;
    };
    if !provider.enabled {
        return ProviderStatusKey::Disabled;
    }
    if !provider.is_available() {
        return ProviderStatusKey::Error;
    }
    if is_antigravity_sign_in_unchecked(provider) {
        return ProviderStatusKey::Neutral;
    }
    match provider.status.as_str() {
        "ready" => ProviderStatusKey::Ready,
        "error" => ProviderStatusKey::Error,
        "disabled" => ProviderStatusKey::Disabled,
        _ => ProviderStatusKey::Warning,
    }
}

/// 对齐 `providerStatusTone`：状态点颜色。
pub fn provider_status_tone(
    provider: Option<&ServerProvider>,
    enabled: bool,
) -> ProviderStatusTone {
    let Some(provider) = provider else {
        return ProviderStatusTone::Muted;
    };
    if !enabled || (provider.driver != "acpRegistry" && is_provider_check_pending(provider)) {
        return ProviderStatusTone::Muted;
    }
    match get_provider_status_key(Some(provider)) {
        ProviderStatusKey::Ready => ProviderStatusTone::Success,
        ProviderStatusKey::Warning => ProviderStatusTone::Warning,
        ProviderStatusKey::Error => {
            if !provider.installed || provider.auth.status == "unauthenticated" {
                ProviderStatusTone::Warning
            } else {
                ProviderStatusTone::Danger
            }
        }
        ProviderStatusKey::Disabled | ProviderStatusKey::Neutral => ProviderStatusTone::Muted,
    }
}

fn provider_auth_label(provider: &ServerProvider) -> Option<String> {
    if provider.auth.auth_type.as_deref() == Some("customEndpoint") {
        return Some("Custom API endpoint".into());
    }
    if let Some(label) = provider.auth.label.as_deref() {
        let driver_label = provider_driver_label(&provider.driver);
        if label == format!("{driver_label} account") {
            return None;
        }
    }
    let label = provider
        .auth
        .label
        .as_deref()
        .map(str::trim)
        .filter(|label| !label.is_empty());
    match label {
        Some(label) => Some(strip_subscription_suffix(label)),
        None => provider
            .auth
            .auth_type
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_owned),
    }
}

/// "ChatGPT Pro 200 Subscription" -> "ChatGPT Pro 200"；"Claude Subscription" 保留。
fn strip_subscription_suffix(label: &str) -> String {
    let Some(stem) = label.strip_suffix(" Subscription") else {
        return label.to_owned();
    };
    let words = stem.split_whitespace().count();
    if words >= 2 {
        stem.to_owned()
    } else {
        label.to_owned()
    }
}

/// 对齐 `getProviderVersionLabel`（含 Antigravity 构建号）。
pub fn get_provider_version_label(version: Option<&str>) -> Option<String> {
    let version = version?.trim();
    if version.is_empty() {
        return None;
    }
    if let Some(rest) = version.strip_prefix("agy_acp_server_")
        && rest.len() >= 10
        && rest.as_bytes()[..8].iter().all(u8::is_ascii_digit)
        && rest.as_bytes()[8] == b'_'
    {
        let year = &rest[0..4];
        let month = &rest[4..6];
        let day = &rest[6..8];
        let candidate = rest[9..]
            .split_once('_')
            .map(|(_, suffix)| suffix)
            .filter(|suffix| !suffix.is_empty());
        return Some(match candidate {
            Some(candidate) => format!("{year}-{month}-{day} {candidate}"),
            None => format!("{year}-{month}-{day}"),
        });
    }
    if version.starts_with(|ch: char| ch.is_ascii_digit()) {
        Some(format!("v{version}"))
    } else {
        Some(version.to_owned())
    }
}

pub fn installed_provider_version(provider: Option<&ServerProvider>) -> Option<String> {
    let provider = provider?;
    provider
        .installed
        .then(|| get_provider_version_label(provider.version.as_deref()))
        .flatten()
}

/// 对齐 `getProviderInstanceSummary` 的核心状态文案。
pub fn provider_account_status(
    provider: Option<&ServerProvider>,
    enabled: bool,
) -> (ProviderStatusTone, String, String, Option<String>) {
    if !enabled {
        return (ProviderStatusTone::Muted, "Off".into(), String::new(), None);
    }
    let Some(provider) = provider else {
        return (
            ProviderStatusTone::Muted,
            "Checking provider status".into(),
            "Waiting for the server to report installation and authentication details.".into(),
            None,
        );
    };
    if !provider.is_available() {
        let tone = if !provider.installed || provider.auth.status == "unauthenticated" {
            ProviderStatusTone::Warning
        } else {
            ProviderStatusTone::Danger
        };
        return (
            tone,
            "Unavailable".into(),
            provider
                .unavailable_reason
                .clone()
                .or_else(|| provider.message.clone())
                .unwrap_or_default(),
            None,
        );
    }
    if provider.enabled && provider.status == "disabled" {
        return (
            ProviderStatusTone::Muted,
            "Not checked yet".into(),
            String::new(),
            None,
        );
    }
    if provider.driver != "acpRegistry" && is_provider_check_pending(provider) {
        return (
            ProviderStatusTone::Muted,
            "Checking provider status".into(),
            provider.message.clone().unwrap_or_default(),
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
    if is_antigravity_sign_in_unchecked(provider) {
        return (
            ProviderStatusTone::Muted,
            "Sign-in not checked".into(),
            provider.message.clone().unwrap_or_default(),
            None,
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

// ---------------------------------------------------------------------------
// Rows derivation & enablement
// ---------------------------------------------------------------------------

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
    pub is_default: bool,
    pub project_override: Option<bool>,
    pub version_state_problem: bool,
    pub compatibility_warning: bool,
}

pub fn can_manage_provider_account(provider: &ServerProvider) -> bool {
    provider
        .setup
        .as_ref()
        .is_some_and(|setup| setup.can_authenticate)
        || (provider.driver == "acpRegistry" && provider.installed)
}

fn row_for(
    instance_id: String,
    driver: String,
    provider: Option<&ServerProvider>,
    instance: Option<&ProviderInstanceConfig>,
    is_default: bool,
    project_override: Option<bool>,
) -> ProviderRow {
    let device_enabled = match instance {
        Some(instance) => resolve_provider_instance_enabled(instance),
        None => resolve_provider_instance_enabled(&ProviderInstanceConfig::new(&driver)),
    };
    let enabled = project_override.unwrap_or(device_enabled);
    let (tone, headline, detail, auth_label) = provider_account_status(provider, enabled);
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
    let version_state = provider_version_state(provider, enabled, false);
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
        version_label: installed_provider_version(provider),
        model_count: models.len(),
        models,
        installed: provider.is_some_and(|provider| provider.installed),
        instance_id,
        enabled,
        driver,
        is_default,
        project_override,
        version_state_problem: version_state.problem.is_some(),
        compatibility_warning: has_provider_compatibility_warning(provider),
    }
}

/// 对齐 `deriveProviderInstanceRows`：按定义顺序产出默认槽位（含 codex/claudeAgent
/// 与 targetInstanceId 保留），附加显式实例，未知 driver 保留在末尾。
pub fn derive_provider_instance_rows(
    providers: &[ServerProvider],
    instances: &BTreeMap<String, ProviderInstanceConfig>,
    project_overrides: Option<&ProjectSettingsOverrides>,
    target_instance_id: Option<&str>,
) -> Vec<ProviderRow> {
    let mut by_driver: BTreeMap<String, Vec<(String, ProviderInstanceConfig)>> = BTreeMap::new();
    for (id, instance) in instances {
        by_driver
            .entry(instance.driver.clone())
            .or_default()
            .push((id.clone(), instance.clone()));
    }
    let snapshot_by_id = |id: &str| -> Option<&ServerProvider> {
        providers.iter().find(|provider| provider.instance_id == id)
    };
    let override_for = |id: &str| -> Option<bool> {
        project_overrides?
            .provider_instances
            .as_ref()?
            .get(id)?
            .enabled
    };
    let mut rows = Vec::new();
    for definition in PROVIDER_CLIENTS {
        let driver = definition.driver;
        let default_id = default_instance_id_for_driver(driver);
        if driver == "cursor" && snapshot_by_id(&default_id).is_none() {
            continue;
        }
        let explicit = instances.get(&default_id);
        let slot_taken_by_other_driver = explicit.is_some_and(|instance| instance.driver != driver);
        let has_default_slot = definition.has_default_instance || explicit.is_some();
        let should_list = has_default_slot
            && !slot_taken_by_other_driver
            && (ALWAYS_LISTED_DRIVERS.contains(&driver)
                || explicit.is_some()
                || resolve_provider_instance_enabled(&ProviderInstanceConfig::new(driver))
                || default_id == target_instance_id.unwrap_or_default());
        if should_list {
            rows.push(row_for(
                default_id.clone(),
                driver.to_owned(),
                snapshot_by_id(&default_id),
                explicit,
                true,
                override_for(&default_id),
            ));
        }
        if let Some(explicit_rows) = by_driver.remove(driver) {
            for (id, instance) in explicit_rows {
                if id == default_id {
                    continue;
                }
                let provider = snapshot_by_id(&id);
                let effective_driver = if instance.driver.trim().is_empty() {
                    driver.to_owned()
                } else {
                    instance.driver.clone()
                };
                rows.push(row_for(
                    id.clone(),
                    effective_driver,
                    provider,
                    Some(&instance),
                    false,
                    override_for(&id),
                ));
            }
        }
    }
    for explicit_rows in by_driver.into_values() {
        for (id, instance) in explicit_rows {
            let provider = snapshot_by_id(&id);
            let effective_driver = instance.driver.clone();
            rows.push(row_for(
                id.clone(),
                effective_driver,
                provider,
                Some(&instance),
                false,
                override_for(&id),
            ));
        }
    }
    rows
}

pub fn derive_provider_rows(
    providers: &[ServerProvider],
    instances: &BTreeMap<String, ProviderInstanceConfig>,
) -> Vec<ProviderRow> {
    derive_provider_instance_rows(providers, instances, None, None)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProviderInstanceEnablement {
    pub enabled: bool,
    pub mixed: bool,
    pub device_enabled: bool,
    pub project_scoped: bool,
    pub overridden: bool,
    pub project_denial: Option<&'static str>,
}

/// 对齐 `resolveProviderInstanceEnablement`。
pub fn resolve_provider_instance_enablement(
    settings: &ServerSettingsSnapshot,
    explicit_instance: Option<&ProviderInstanceConfig>,
    instance_id: &str,
    driver: &str,
    project_ids: Option<&[String]>,
    supports_project_overrides: bool,
) -> ProviderInstanceEnablement {
    let device_enabled = match explicit_instance {
        Some(instance) => resolve_provider_instance_enabled(instance),
        None => resolve_provider_instance_enabled(&ProviderInstanceConfig::new(driver)),
    };
    let Some(project_ids) = project_ids else {
        return ProviderInstanceEnablement {
            enabled: device_enabled,
            mixed: false,
            device_enabled,
            project_scoped: false,
            overridden: false,
            project_denial: None,
        };
    };
    if project_ids.is_empty() || !supports_project_overrides {
        return ProviderInstanceEnablement {
            enabled: device_enabled,
            mixed: false,
            device_enabled,
            project_scoped: true,
            overridden: false,
            project_denial: Some(if project_ids.is_empty() {
                "no-checkout"
            } else {
                "unsupported"
            }),
        };
    }
    let values: Vec<bool> = project_ids
        .iter()
        .map(|id| resolve_project_provider_instance_enabled(settings, Some(id), instance_id))
        .collect();
    let enabled = values.iter().all(|value| *value);
    ProviderInstanceEnablement {
        enabled,
        mixed: !enabled && values.iter().any(|value| *value),
        device_enabled,
        project_scoped: true,
        overridden: project_ids.iter().any(|id| {
            settings
                .project_settings_overrides
                .get(id)
                .and_then(|entry| entry.provider_instances.as_ref())
                .and_then(|instances| instances.get(instance_id))
                .and_then(|instance| instance.enabled)
                .is_some()
        }),
        project_denial: None,
    }
}

/// 对齐 `buildProviderInstanceOverridePatch`：每个项目都写 `providerInstances`（即使为空），
/// 整项为空时写 `null` 让服务端删除 override。
pub fn build_provider_instance_override_patch(
    settings: &ServerSettingsSnapshot,
    project_ids: &[String],
    instance_id: &str,
    value: Option<bool>,
) -> BTreeMap<String, Option<ProjectSettingsOverrides>> {
    let mut patch = BTreeMap::new();
    for project_id in project_ids {
        let current = settings.project_settings_overrides.get(project_id);
        let mut instances = current
            .and_then(|current| current.provider_instances.clone())
            .unwrap_or_default();
        let mut instance = instances.get(instance_id).cloned().unwrap_or_default();
        match value {
            None => instance.enabled = None,
            Some(enabled) => instance.enabled = Some(enabled),
        }
        let has_instance_override = instance.enabled.is_some() || !instance.extra.is_empty();
        if has_instance_override {
            instances.insert(instance_id.to_owned(), instance);
        } else {
            instances.remove(instance_id);
        }
        let extra = current
            .map(|current| current.extra.clone())
            .unwrap_or_default();
        if extra.is_empty() && instances.is_empty() {
            patch.insert(project_id.clone(), None);
        } else {
            patch.insert(
                project_id.clone(),
                Some(ProjectSettingsOverrides {
                    provider_instances: Some(instances),
                    extra,
                }),
            );
        }
    }
    patch
}

/// 对齐 `providerInstanceFieldsDropped`：旧 server 丢弃了新字段（如 `usageAccess`）。
pub fn provider_instance_fields_dropped(
    sent: &ProviderInstanceConfig,
    saved: Option<&ProviderInstanceConfig>,
) -> bool {
    let Some(saved) = saved else {
        return false;
    };
    let Ok(sent) = serde_json::to_value(sent) else {
        return false;
    };
    let Ok(saved) = serde_json::to_value(saved) else {
        return false;
    };
    let (Some(sent), Some(saved)) = (sent.as_object(), saved.as_object()) else {
        return false;
    };
    sent.iter().any(|(key, value)| {
        key != "config" && !value.is_null() && saved.get(key).is_none_or(|saved| saved.is_null())
    })
}

pub fn plan_provider_instance_update(
    settings: &ServerSettingsSnapshot,
    providers: &[ServerProvider],
    instance_id: &str,
    previous: &ProviderInstanceConfig,
    next: &ProviderInstanceConfig,
    can_write_settings: bool,
) -> (ServerSettingsPatch, ProviderInstanceMutation) {
    let selected_id = &settings.text_generation_model_selection.instance_id;
    let resets_text_generation = can_write_settings
        && next.enabled == Some(false)
        && resolve_provider_instance_enabled(previous)
        && !settings.text_generators.contains_key(selected_id)
        && resolve_text_generation_provider(selected_id, providers)
            .is_some_and(|provider| provider.instance_id == instance_id);
    let patch = if resets_text_generation {
        ServerSettingsPatch {
            text_generation_model_selection: Some(ModelSelection::default_text_generation()),
            ..Default::default()
        }
    } else {
        ServerSettingsPatch::default()
    };
    let mutation = ProviderInstanceMutation::Upsert {
        instance_id: instance_id.to_owned(),
        instance: next.clone(),
    };
    (patch, mutation)
}

/// 已启用、可用且支持文本生成的 provider：优先选中项，否则第一个。
pub fn resolve_text_generation_provider<'a>(
    instance_id: &str,
    providers: &'a [ServerProvider],
) -> Option<&'a ServerProvider> {
    let usable = || {
        providers.iter().filter(|provider| {
            provider.supports_text_generation != Some(false)
                && provider.enabled
                && provider.is_available()
        })
    };
    usable()
        .find(|provider| provider.instance_id == instance_id)
        .or_else(|| usable().next())
}

/// 从候选列表中选出所有目标都支持的模型，其次当前展示目标支持，最后第一个。
pub fn choose_separate_model<Target: Eq + Clone>(
    candidates: &[ModelSelection],
    shown_target: &Target,
    targets_lacking: impl Fn(&ModelSelection) -> Vec<Target>,
) -> Option<ModelSelection> {
    let usable: Vec<&ModelSelection> = candidates
        .iter()
        .filter(|selection| !selection.model.is_empty())
        .collect();
    usable
        .iter()
        .find(|selection| targets_lacking(selection).is_empty())
        .or_else(|| {
            usable
                .iter()
                .find(|selection| !targets_lacking(selection).contains(shown_target))
        })
        .or_else(|| usable.first())
        .copied()
        .or_else(|| candidates.first())
        .cloned()
}

pub fn provider_program_missing(
    provider: Option<&ServerProvider>,
    config: Option<&serde_json::Value>,
) -> Option<String> {
    let provider = provider?;
    if provider.installed || provider.driver == "antigravity" {
        return None;
    }
    if provider.driver == "codex" && read_codex_setup_mode(config) == CodexSetupMode::Managed {
        return None;
    }
    if read_provider_config_text(config, "serverUrl").is_some() {
        return None;
    }
    let definition = provider_client_definition(&provider.driver)?;
    let usual = definition
        .settings_fields
        .iter()
        .find(|field| field.key == "binaryPath")
        .and_then(|field| field.placeholder)?;
    let configured =
        read_provider_config_text(config, "binaryPath").unwrap_or_else(|| usual.into());
    Some(if configured == usual {
        format!(
            "Install {}, or enter the full path to it.",
            definition.label
        )
    } else {
        format!("Change the command, or clear it to use `{usual}`.")
    })
}

pub fn managed_provider_enable_denial(
    policy: Option<&ManagedPolicySummary>,
    driver: &str,
) -> Option<String> {
    let policy = policy?;
    if policy.is_driver_allowed(driver) {
        return None;
    }
    Some(policy.disallowed_provider_message(provider_driver_label(driver)))
}

pub fn managed_instance_removal_denial(
    policy: Option<&ManagedPolicySummary>,
    instance_id: &str,
) -> Option<String> {
    let policy = policy?;
    policy
        .is_path_managed(&format!("providerInstances.{instance_id}"))
        .then(|| format!("Managed by {}.", policy.organization))
}

pub fn environment_variable_managed_reason(
    locks: Option<&ManagedInstanceLocks>,
    name: &str,
) -> Option<String> {
    let locks = locks?;
    locks
        .locks_environment_name(name)
        .then(|| locks.reason.clone())
}

// ---------------------------------------------------------------------------
// Sign-in routing
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProviderSignInRouting {
    pub callback_mode: &'static str,
    pub return_url: Option<String>,
}

/// 本地连接且宿主提供客户端回调时使用 `client`，否则由 server 接收 callback。
pub fn provider_sign_in_routing(
    is_local_connection: bool,
    client_callback_url: Option<&str>,
) -> ProviderSignInRouting {
    match (is_local_connection, client_callback_url) {
        (true, Some(url)) if !url.trim().is_empty() => ProviderSignInRouting {
            callback_mode: "client",
            return_url: Some(url.trim().to_owned()),
        },
        _ => ProviderSignInRouting {
            callback_mode: "server",
            return_url: None,
        },
    }
}

// ---------------------------------------------------------------------------
// Version / update presentation
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProviderVersionAdvisoryPresentation {
    pub title: String,
    pub detail: Option<String>,
    pub update_command: Option<String>,
    pub emphasis: &'static str,
    pub target_version: Option<String>,
    pub check_failed: bool,
}

pub fn provider_update_check_failed(
    advisory: Option<&ServerProviderVersionAdvisory>,
    compatibility: Option<&ServerProviderCompatibilityAdvisory>,
) -> bool {
    advisory.is_some_and(|advisory| advisory.check_failed == Some(true))
        && (advisory.is_some_and(|advisory| advisory.status != "behind_latest")
            || matches!(
                compatibility
                    .and_then(|compatibility| compatibility.latest_version_status.as_deref()),
                Some("broken" | "unsupported")
            ))
}

pub fn get_provider_version_advisory_presentation(
    advisory: Option<&ServerProviderVersionAdvisory>,
    compatibility: Option<&ServerProviderCompatibilityAdvisory>,
    show_compatibility: bool,
) -> Option<ProviderVersionAdvisoryPresentation> {
    let latest_is_incompatible = matches!(
        compatibility.and_then(|compatibility| compatibility.latest_version_status.as_deref()),
        Some("broken" | "unsupported")
    );
    if show_compatibility
        && let Some(compatibility) = compatibility
        && matches!(
            compatibility.status.as_str(),
            "graceful" | "unsupported" | "broken"
        )
    {
        let target_version = compatibility.recommended_version.clone();
        let recommendation = get_provider_version_label(target_version.as_deref())
            .or_else(|| compatibility.recommended_range.clone());
        let is_already_latest = advisory.is_some_and(|advisory| advisory.status == "current");
        let title = match compatibility.status.as_str() {
            "graceful" => "Limited support",
            "unsupported" => "Unsupported version",
            _ => "Known broken version",
        };
        let detail = compatibility
            .message
            .clone()
            .or_else(|| {
                recommendation
                    .map(|recommendation| format!("Use {recommendation} for full support."))
            })
            .or_else(|| Some("Update for full support.".into()));
        let update_command =
            if target_version.is_some() || latest_is_incompatible || is_already_latest {
                None
            } else {
                advisory.and_then(|advisory| advisory.update_command.clone())
            };
        return Some(ProviderVersionAdvisoryPresentation {
            title: title.into(),
            detail,
            update_command,
            emphasis: if compatibility.status == "graceful" {
                "normal"
            } else {
                "strong"
            },
            target_version,
            check_failed: false,
        });
    }
    if provider_update_check_failed(advisory, compatibility) {
        return Some(ProviderVersionAdvisoryPresentation {
            title: "Could not check for updates".into(),
            detail: Some(
                "This machine could not look up the latest version. A newer one may be out.".into(),
            ),
            update_command: None,
            emphasis: "normal",
            target_version: None,
            check_failed: true,
        });
    }
    let advisory = advisory?;
    if matches!(advisory.status.as_str(), "current" | "unknown") || latest_is_incompatible {
        return None;
    }
    let current = get_provider_version_label(advisory.current_version.as_deref());
    let latest = get_provider_version_label(advisory.latest_version.as_deref());
    let detail = advisory
        .message
        .clone()
        .or_else(|| match (current, latest) {
            (Some(current), Some(latest)) => Some(format!("{current} → {latest}")),
            (_, Some(latest)) => Some(latest),
            _ => None,
        });
    Some(ProviderVersionAdvisoryPresentation {
        title: "Update available".into(),
        detail,
        update_command: advisory.update_command.clone(),
        emphasis: "normal",
        target_version: None,
        check_failed: false,
    })
}

pub fn has_provider_compatibility_warning(provider: Option<&ServerProvider>) -> bool {
    matches!(
        provider
            .and_then(|provider| provider.compatibility_advisory.as_ref())
            .map(|advisory| advisory.status.as_str()),
        Some("graceful" | "unsupported" | "broken")
    )
}

pub fn is_provider_update_active(provider: &ServerProvider) -> bool {
    matches!(
        provider
            .update_state
            .as_ref()
            .map(|state| state.status.as_str()),
        Some("queued" | "running")
    )
}

pub fn can_update_provider(provider: &ServerProvider) -> bool {
    provider.enabled
        && !matches!(
            provider
                .compatibility_advisory
                .as_ref()
                .and_then(|advisory| advisory.latest_version_status.as_deref()),
            Some("broken" | "unsupported")
        )
        && provider
            .version_advisory
            .as_ref()
            .is_some_and(|advisory| advisory.status == "behind_latest" && advisory.can_update)
}

pub fn provider_restart_notice(provider: &ServerProvider) -> Option<String> {
    let update = provider.update_state.as_ref()?;
    if update.status == "succeeded"
        && provider.installed_version.is_some()
        && provider.version.is_some()
        && provider.installed_version != provider.version
    {
        update.message.clone()
    } else {
        None
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProviderVersionRunAction {
    pub label: String,
    pub target_version: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ProviderVersionState {
    pub advisory: Option<ProviderVersionAdvisoryPresentation>,
    pub is_reinstall: bool,
    pub is_updating: bool,
    pub progress: Option<String>,
    pub problem: Option<String>,
    pub restart_notice: Option<String>,
    pub run: Option<ProviderVersionRunAction>,
}

fn provider_reinstall_command(provider: &ServerProvider) -> Option<String> {
    let advisory = provider.version_advisory.as_ref()?;
    if !provider.installed
        || provider.status != "error"
        || provider.version.is_some()
        || !provider
            .message
            .as_deref()
            .is_some_and(|message| message.contains("Missing optional dependency"))
        || matches!(
            provider
                .compatibility_advisory
                .as_ref()
                .and_then(|advisory| advisory.latest_version_status.as_deref()),
            Some("broken" | "unsupported")
        )
        || !advisory.can_update
    {
        return None;
    }
    advisory.update_command.clone()
}

pub fn provider_version_state(
    provider: Option<&ServerProvider>,
    enabled: bool,
    dispatching: bool,
) -> ProviderVersionState {
    let is_updating = dispatching || provider.is_some_and(is_provider_update_active);
    let update_state = provider.and_then(|provider| provider.update_state.as_ref());
    let update = get_provider_version_advisory_presentation(
        provider.and_then(|provider| provider.version_advisory.as_ref()),
        provider.and_then(|provider| provider.compatibility_advisory.as_ref()),
        enabled,
    );
    let reinstall_command = if enabled && update.is_none() {
        provider.and_then(provider_reinstall_command)
    } else {
        None
    };
    let is_reinstall = reinstall_command.is_some();
    let advisory = update.or_else(|| {
        is_reinstall.then(|| ProviderVersionAdvisoryPresentation {
            title: "Reinstall needed".into(),
            detail: Some(
                "This installation is missing files it needs to start. Reinstall it to fix it."
                    .into(),
            ),
            update_command: reinstall_command.clone(),
            emphasis: "strong",
            target_version: None,
            check_failed: false,
        })
    });
    let target_version = advisory
        .as_ref()
        .and_then(|advisory| advisory.target_version.clone());
    let runnable = !is_updating
        && advisory.is_some()
        && provider.is_some_and(|provider| match &target_version {
            Some(_) => {
                provider
                    .compatibility_advisory
                    .as_ref()
                    .and_then(|advisory| advisory.message.as_ref())
                    .is_some()
                    && provider
                        .version_advisory
                        .as_ref()
                        .is_some_and(|advisory| advisory.can_install_version == Some(true))
            }
            None => is_reinstall || can_update_provider(provider),
        });
    let progress = is_updating.then(|| {
        update_state
            .filter(|state| matches!(state.status.as_str(), "queued" | "running"))
            .and_then(|state| state.message.clone())
            .unwrap_or_else(|| "Starting update".into())
    });
    let problem = if is_updating {
        None
    } else {
        update_state
            .filter(|state| matches!(state.status.as_str(), "failed" | "unchanged"))
            .and_then(|state| state.message.clone())
    };
    let restart_notice = if enabled && !is_updating {
        provider.and_then(provider_restart_notice)
    } else {
        None
    };
    let run = runnable.then(|| match &target_version {
        Some(version) => ProviderVersionRunAction {
            label: format!(
                "Install {}",
                get_provider_version_label(Some(version)).unwrap_or_else(|| version.clone())
            ),
            target_version: Some(version.clone()),
        },
        None => ProviderVersionRunAction {
            label: if is_reinstall {
                "Reinstall".into()
            } else {
                "Update now".into()
            },
            target_version: None,
        },
    });
    ProviderVersionState {
        advisory,
        is_reinstall,
        is_updating,
        progress,
        problem,
        restart_notice,
        run,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;
    use t3_contracts::provider::{ProviderInstanceEnvironmentValue, ServerProviderAuth};
    use t3_contracts::server_settings::{ModelFavorite, ProjectProviderInstanceOverride};

    fn provider(instance_id: &str, driver: &str, enabled: bool) -> ServerProvider {
        ServerProvider {
            instance_id: instance_id.into(),
            driver: driver.into(),
            enabled,
            installed: true,
            status: "ready".into(),
            auth: ServerProviderAuth {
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
        config: Option<Value>,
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
        existing
            .extra
            .insert("future".into(), Value::String("keep".into()));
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
            next.extra.get("future").and_then(Value::as_str),
            Some("keep")
        );
    }

    #[test]
    fn derives_rows_with_default_slots_and_always_listed_drivers() {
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
        // codex + claudeAgent 始终列出；opencode 显式实例；cursor 无快照跳过；其余默认关闭不列。
        let ids: Vec<&str> = rows.iter().map(|row| row.instance_id.as_str()).collect();
        assert_eq!(ids, ["codex", "claudeAgent", "custom"]);
        assert_eq!(rows[0].name, "Work Codex");
        assert!(rows[0].is_default);
        assert_eq!(rows[0].tone, ProviderStatusTone::Success);
        assert_eq!(rows[0].headline, "Signed in · ChatGPT Pro");
        assert_eq!(rows[1].headline, "Not installed");
        assert_eq!(rows[1].tone, ProviderStatusTone::Warning);
        assert_eq!(rows[2].instance_id, "custom");
        assert_eq!(rows[2].name, "OpenCode");
        assert!(!rows[2].enabled);
        assert_eq!(rows[2].headline, "Off");
    }

    #[test]
    fn target_instance_and_cursor_snapshot_rows_are_kept() {
        let providers = vec![provider("cursor", "cursor", true)];
        // 有快照但默认关闭且未显式启用/选中时，cursor 仍不列出。
        let rows = derive_provider_rows(&providers, &BTreeMap::new());
        assert_eq!(rows.len(), 2);
        assert!(!rows.iter().any(|row| row.driver == "cursor"));
        assert!(rows.iter().any(|row| row.instance_id == "codex"));
        assert!(rows.iter().any(|row| row.instance_id == "claudeAgent"));

        let mut instances = BTreeMap::new();
        instances.insert("cursor".into(), instance("cursor", Some(true), None));
        let rows = derive_provider_rows(&providers, &instances);
        assert_eq!(rows.len(), 3);
        assert!(
            rows.iter()
                .any(|row| row.instance_id == "cursor" && row.is_default && row.enabled)
        );

        let rows = derive_provider_instance_rows(&[], &BTreeMap::new(), None, Some("antigravity"));
        assert!(rows.iter().any(|row| row.instance_id == "antigravity"));
    }

    #[test]
    fn explicit_instance_of_another_driver_keeps_its_own_row() {
        let mut instances = BTreeMap::new();
        instances.insert("codex".into(), instance("opencode", Some(true), None));
        let rows = derive_provider_rows(&[], &instances);
        // codex 槽位被 opencode 实例占据：不生成 codex 默认行，只保留该显式实例行；
        // claudeAgent 仍始终列出。
        assert_eq!(rows.len(), 2);
        assert!(
            rows.iter()
                .any(|row| row.instance_id == "claudeAgent" && row.is_default)
        );
        let codex_slot = rows.iter().find(|row| row.instance_id == "codex").unwrap();
        assert_eq!(codex_slot.driver, "opencode");
        assert!(!codex_slot.is_default);
    }

    #[test]
    fn resolves_project_overrides_and_patch_round_trip() {
        let mut settings = ServerSettingsSnapshot::default();
        let mut codex = ProviderInstanceConfig::new("codex");
        codex.enabled = Some(true);
        settings.provider_instances.insert("codex".into(), codex);
        let mut overrides = ProjectSettingsOverrides {
            extra: serde_json::json!({ "defaultAutoPull": true })
                .as_object()
                .cloned()
                .unwrap(),
            ..Default::default()
        };
        overrides.provider_instances = Some(BTreeMap::from([(
            "codex".into(),
            ProjectProviderInstanceOverride {
                enabled: Some(false),
                ..Default::default()
            },
        )]));
        settings
            .project_settings_overrides
            .insert("p1".into(), overrides);

        assert!(!resolve_project_provider_instance_enabled(
            &settings,
            Some("p1"),
            "codex"
        ));
        assert!(resolve_project_provider_instance_enabled(
            &settings,
            Some("p2"),
            "codex"
        ));
        assert!(!resolve_project_provider_instance_enabled(
            &settings, None, "cursor"
        ));

        let patch = build_provider_instance_override_patch(
            &settings,
            &["p1".to_string(), "p2".to_string()],
            "codex",
            Some(true),
        );
        assert_eq!(
            patch["p1"]
                .as_ref()
                .unwrap()
                .provider_instances
                .as_ref()
                .unwrap()["codex"]
                .enabled,
            Some(true)
        );
        assert_eq!(patch["p1"].as_ref().unwrap().extra["defaultAutoPull"], true);
        // p2 原本无 override：写入后只有 enabled，无额外键。
        assert_eq!(
            patch["p2"]
                .as_ref()
                .unwrap()
                .provider_instances
                .as_ref()
                .unwrap()
                .len(),
            1
        );

        let cleared =
            build_provider_instance_override_patch(&settings, &["p1".to_string()], "codex", None);
        // p1 还有未知键，因此保留 entry 但删除 codex。
        let entry = cleared["p1"].as_ref().unwrap();
        assert_eq!(entry.extra["defaultAutoPull"], true);
        assert!(entry.provider_instances.as_ref().unwrap().is_empty());

        let cleared_empty_project =
            build_provider_instance_override_patch(&settings, &["p2".to_string()], "codex", None);
        assert_eq!(cleared_empty_project["p2"], None);
    }

    #[test]
    fn resolves_enablement_for_project_scope() {
        let mut settings = ServerSettingsSnapshot::default();
        let mut codex = ProviderInstanceConfig::new("codex");
        codex.enabled = Some(true);
        settings.provider_instances.insert("codex".into(), codex);
        let device = resolve_provider_instance_enablement(
            &settings,
            Some(&instance("codex", Some(true), None)),
            "codex",
            "codex",
            None,
            true,
        );
        assert!(device.enabled);
        assert!(!device.project_scoped);

        let no_checkout = resolve_provider_instance_enablement(
            &settings,
            None,
            "codex",
            "codex",
            Some(&[]),
            true,
        );
        assert_eq!(no_checkout.project_denial, Some("no-checkout"));

        let unsupported = resolve_provider_instance_enablement(
            &settings,
            None,
            "codex",
            "codex",
            Some(&["p1".into()]),
            false,
        );
        assert_eq!(unsupported.project_denial, Some("unsupported"));

        let mut settings2 = settings.clone();
        settings2.project_settings_overrides.insert(
            "p1".into(),
            ProjectSettingsOverrides {
                provider_instances: Some(BTreeMap::from([(
                    "codex".into(),
                    ProjectProviderInstanceOverride {
                        enabled: Some(false),
                        ..Default::default()
                    },
                )])),
                ..Default::default()
            },
        );
        let mixed = resolve_provider_instance_enablement(
            &settings2,
            None,
            "codex",
            "codex",
            Some(&["p1".into(), "p2".into()]),
            true,
        );
        assert!(!mixed.enabled);
        assert!(mixed.mixed);
        assert!(mixed.overridden);
        assert!(mixed.device_enabled);
    }

    #[test]
    fn plan_resets_text_generation_when_turning_off_selected_provider() {
        let mut settings = ServerSettingsSnapshot {
            text_generation_model_selection: ModelSelection {
                instance_id: "codex".into(),
                model: "gpt-6-luna".into(),
                options: vec![],
            },
            ..Default::default()
        };
        let mut codex_provider = provider("codex", "codex", true);
        codex_provider.supports_text_generation = Some(true);
        let providers = vec![codex_provider];
        let previous = instance("codex", Some(true), None);
        let next = instance("codex", Some(false), None);
        let (patch, mutation) =
            plan_provider_instance_update(&settings, &providers, "codex", &previous, &next, true);
        assert_eq!(
            patch.text_generation_model_selection,
            Some(ModelSelection::default_text_generation())
        );
        assert!(matches!(
            mutation,
            ProviderInstanceMutation::Upsert { ref instance_id, .. } if instance_id == "codex"
        ));

        let (no_patch, _) =
            plan_provider_instance_update(&settings, &providers, "codex", &previous, &next, false);
        assert!(no_patch.is_empty());

        // textGenerators 中已有同名生成器时不重置。
        settings.text_generators.insert(
            "codex".into(),
            t3_contracts::server_settings::TextGeneratorConfig {
                kind: "openaiCompatible".into(),
                label: None,
                base_url: "http://127.0.0.1:11434/v1".into(),
                api_key: t3_contracts::secret_reference::SettingsSecretValue::default(),
                enabled: true,
            },
        );
        let (generators_patch, _) =
            plan_provider_instance_update(&settings, &providers, "codex", &previous, &next, true);
        assert!(generators_patch.is_empty());
    }

    #[test]
    fn resolves_text_generation_provider_and_separate_model() {
        let mut first = provider("codex", "codex", true);
        first.supports_text_generation = Some(false);
        let mut second = provider("claudeAgent", "claudeAgent", true);
        second.supports_text_generation = Some(true);
        let providers = vec![first, second];
        assert_eq!(
            resolve_text_generation_provider("codex", &providers)
                .unwrap()
                .instance_id,
            "claudeAgent"
        );

        let candidates = vec![
            ModelSelection {
                instance_id: "codex".into(),
                model: "".into(),
                options: vec![],
            },
            ModelSelection {
                instance_id: "codex".into(),
                model: "gpt-5".into(),
                options: vec![],
            },
            ModelSelection {
                instance_id: "claudeAgent".into(),
                model: "claude-haiku".into(),
                options: vec![],
            },
        ];
        let chosen = choose_separate_model(&candidates, &"claudeAgent", |selection| {
            if selection.model == "gpt-5" {
                vec!["claudeAgent"]
            } else {
                vec![]
            }
        })
        .unwrap();
        assert_eq!(chosen.model, "claude-haiku");
    }

    #[test]
    fn version_state_handles_advisories_and_updates() {
        let mut codex = provider("codex", "codex", true);
        codex.version = Some("0.55.0".into());
        codex.installed_version = Some("0.55.0".into());
        codex.version_advisory = Some(t3_contracts::provider::ServerProviderVersionAdvisory {
            status: "behind_latest".into(),
            current_version: Some("0.55.0".into()),
            latest_version: Some("0.60.0".into()),
            update_command: Some("npm i -g codex".into()),
            can_update: true,
            ..Default::default()
        });
        let state = provider_version_state(Some(&codex), true, false);
        assert!(state.advisory.is_some());
        assert_eq!(state.advisory.as_ref().unwrap().title, "Update available");
        assert_eq!(state.run.as_ref().unwrap().label, "Update now");

        let mut updating = codex.clone();
        updating.update_state = Some(t3_contracts::provider::ServerProviderUpdateState {
            status: "running".into(),
            message: Some("Downloading".into()),
            ..Default::default()
        });
        let state = provider_version_state(Some(&updating), true, false);
        assert!(state.is_updating);
        assert_eq!(state.progress.as_deref(), Some("Downloading"));
        assert!(state.run.is_none());

        updating.update_state = Some(t3_contracts::provider::ServerProviderUpdateState {
            status: "failed".into(),
            message: Some("download failed".into()),
            ..Default::default()
        });
        let state = provider_version_state(Some(&updating), true, false);
        assert_eq!(state.problem.as_deref(), Some("download failed"));

        let mut compat = codex;
        compat.compatibility_advisory = Some(ServerProviderCompatibilityAdvisory {
            status: "graceful".into(),
            latest_version_status: Some("unsupported".into()),
            recommended_version: Some("0.55.0".into()),
            ..Default::default()
        });
        let state = provider_version_state(Some(&compat), true, false);
        assert_eq!(state.advisory.as_ref().unwrap().title, "Limited support");
        assert!(has_provider_compatibility_warning(Some(&compat)));
        assert!(!can_update_provider(&compat));
    }

    #[test]
    fn exposes_trimmed_auth_email_and_endpoint_for_account_details() {
        let mut codex = provider("codex", "codex", true);
        codex.auth.email = Some("  user@example.com  ".into());
        codex.auth.endpoint = Some(" https://api.example.com/v1 ".into());
        codex.setup = Some(t3_contracts::provider_setup::ServerProviderSetup {
            can_authenticate: true,
            ..Default::default()
        });
        assert!(can_manage_provider_account(&codex));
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

    #[test]
    fn codex_setup_mode_and_instance_editing_preserve_fields() {
        let mut existing = instance(
            "codex",
            Some(false),
            Some(serde_json::json!({ "binaryPath": "/usr/bin/codex", "enabled": false })),
        );
        existing.environment = Some(vec![ProviderInstanceEnvironmentVariable {
            name: "KEEP".into(),
            value: ProviderInstanceEnvironmentValue::String("1".into()),
            sensitive: false,
            value_redacted: None,
        }]);
        let managed = with_codex_setup_mode(existing.clone(), CodexSetupMode::Managed);
        assert_eq!(managed.enabled, Some(true));
        assert_eq!(
            read_codex_setup_mode(managed.config.as_ref()),
            CodexSetupMode::Managed
        );
        assert_eq!(
            managed
                .config
                .as_ref()
                .and_then(|config| config.get("binaryPath"))
                .and_then(Value::as_str),
            Some("/usr/bin/codex")
        );
        assert_eq!(
            read_codex_setup_mode(existing.config.as_ref()),
            CodexSetupMode::Existing
        );

        let renamed = with_provider_display_name(existing.clone(), "  Work  ");
        assert_eq!(renamed.display_name.as_deref(), Some("Work"));
        assert_eq!(
            with_provider_display_name(existing.clone(), " ").display_name,
            None
        );
        let colored = with_provider_accent_color(existing, Some("#AABBCC"));
        assert_eq!(colored.accent_color.as_deref(), Some("#aabbcc"));
        assert_eq!(normalize_provider_accent_color("#abc"), None);
    }

    #[test]
    fn generic_environment_replaces_field_named_variables() {
        let fields = BTreeSet::from(["ANTHROPIC_API_KEY".to_string()]);
        let instance = ProviderInstanceConfig {
            driver: "claudeAgent".into(),
            environment: Some(vec![
                ProviderInstanceEnvironmentVariable {
                    name: "ANTHROPIC_API_KEY".into(),
                    value: ProviderInstanceEnvironmentValue::String("stale".into()),
                    sensitive: true,
                    value_redacted: None,
                },
                ProviderInstanceEnvironmentVariable {
                    name: "HTTP_PROXY".into(),
                    value: ProviderInstanceEnvironmentValue::String("http://proxy".into()),
                    sensitive: false,
                    value_redacted: None,
                },
            ]),
            ..Default::default()
        };
        let next = with_generic_provider_environment(
            instance,
            &fields,
            &[ProviderInstanceEnvironmentVariable {
                name: "NEW_VAR".into(),
                value: ProviderInstanceEnvironmentValue::String("x".into()),
                sensitive: false,
                value_redacted: None,
            }],
        );
        let names: Vec<_> = next
            .environment
            .as_ref()
            .unwrap()
            .iter()
            .map(|variable| variable.name.as_str())
            .collect();
        assert_eq!(names, ["ANTHROPIC_API_KEY", "NEW_VAR"]);

        let cleared = with_provider_environment(
            ProviderInstanceConfig::default(),
            &[ProviderInstanceEnvironmentVariable {
                name: "  ".into(),
                value: ProviderInstanceEnvironmentValue::String("x".into()),
                sensitive: false,
                value_redacted: None,
            }],
        );
        assert_eq!(cleared.environment, None);
    }

    #[test]
    fn detects_fields_dropped_and_sign_in_routing() {
        let mut sent = ProviderInstanceConfig::new("codex");
        sent.usage_access = Some(t3_contracts::provider::ProviderUsageAccess::Allowed);
        let mut saved = ProviderInstanceConfig::new("codex");
        saved.usage_access = None;
        assert!(provider_instance_fields_dropped(&sent, Some(&saved)));
        assert!(!provider_instance_fields_dropped(&sent, None));
        let saved_ok = sent.clone();
        assert!(!provider_instance_fields_dropped(&sent, Some(&saved_ok)));

        let local = provider_sign_in_routing(true, Some("http://127.0.0.1:1455/callback"));
        assert_eq!(local.callback_mode, "client");
        assert_eq!(
            local.return_url.as_deref(),
            Some("http://127.0.0.1:1455/callback")
        );
        let remote = provider_sign_in_routing(false, Some("http://127.0.0.1/callback"));
        assert_eq!(remote.callback_mode, "server");
        assert_eq!(remote.return_url, None);
    }

    #[test]
    fn managed_policy_helpers_use_driver_label_and_removal_path() {
        let policy = ManagedPolicySummary {
            organization: "Example".into(),
            locked_settings: vec!["providerInstances.codex".into()],
            limits: Some(t3_contracts::managed_policy::ManagedPolicySummaryLimits {
                providers: Some(t3_contracts::managed_policy::ManagedProviderLimits {
                    allowed_drivers: Some(vec!["codex".into()]),
                    ..Default::default()
                }),
                ..Default::default()
            }),
            ..Default::default()
        };
        assert!(managed_provider_enable_denial(Some(&policy), "codex").is_none());
        assert_eq!(
            managed_provider_enable_denial(Some(&policy), "cursor").as_deref(),
            Some("Example's policy does not allow the Grok Build provider.")
        );
        assert_eq!(
            managed_instance_removal_denial(Some(&policy), "codex").as_deref(),
            Some("Managed by Example.")
        );
    }

    #[test]
    fn unconfigured_default_instances_resolve_from_instance_id() {
        let settings = ServerSettingsSnapshot::default();
        assert!(resolve_project_provider_instance_enabled(
            &settings, None, "codex"
        ));
        assert!(!resolve_project_provider_instance_enabled(
            &settings, None, "cursor"
        ));
        assert_eq!(
            ModelFavorite {
                provider: "codex".into(),
                model: "gpt".into()
            }
            .model,
            "gpt"
        );
    }
}
