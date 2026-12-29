//! Provider health check interval 所依赖的 background activity 解析与写回
//! （对齐 t3code `packages/shared/src/backgroundActivitySettings.ts` 与
//! `packages/client-runtime/src/providerAdvanced.ts::backgroundActivityOverrideSettings`）。
//!
//! 这些是纯数据计算：可被 Providers/Maintenance 等各端设置视图共用。

use t3_contracts::background_activity::{BackgroundActivityOverrides, BackgroundActivitySettings};

pub const DEFAULT_BACKGROUND_ACTIVITY_PROFILE: &str = "balanced";
pub const DEFAULT_AUTOMATIC_GIT_FETCH_INTERVAL_MS: u64 = 30_000;
pub const DEFAULT_PROVIDER_HEALTH_REFRESH_INTERVAL_MS: u64 = 300_000;
pub const PROVIDER_HEALTH_INTERVAL_STEP_SECONDS: u64 = 30;
const BACKGROUND_ACTIVITY_SCHEMA_VERSION: u8 = 1;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResolvedBackgroundActivity {
    pub profile: String,
    pub automatic_git_fetch_interval_ms: u64,
    pub provider_health_refresh_interval_ms: u64,
    pub host_power_monitor_active_interval_ms: u64,
    pub host_power_monitor_idle_interval_ms: u64,
    pub pause_when_host_locked: bool,
    pub pause_when_host_low_power: bool,
    pub pause_when_client_low_power: bool,
    pub pause_when_on_battery: bool,
}

fn preset(profile: &str) -> ResolvedBackgroundActivity {
    match profile {
        "performance" => ResolvedBackgroundActivity {
            profile: "performance".into(),
            automatic_git_fetch_interval_ms: 15_000,
            provider_health_refresh_interval_ms: 60_000,
            host_power_monitor_active_interval_ms: 30_000,
            host_power_monitor_idle_interval_ms: 120_000,
            pause_when_host_locked: true,
            pause_when_host_low_power: false,
            pause_when_client_low_power: false,
            pause_when_on_battery: false,
        },
        "battery-saver" => ResolvedBackgroundActivity {
            profile: "battery-saver".into(),
            automatic_git_fetch_interval_ms: 0,
            provider_health_refresh_interval_ms: 900_000,
            host_power_monitor_active_interval_ms: 60_000,
            host_power_monitor_idle_interval_ms: 600_000,
            pause_when_host_locked: true,
            pause_when_host_low_power: true,
            pause_when_client_low_power: true,
            pause_when_on_battery: true,
        },
        _ => ResolvedBackgroundActivity {
            profile: "balanced".into(),
            automatic_git_fetch_interval_ms: DEFAULT_AUTOMATIC_GIT_FETCH_INTERVAL_MS,
            provider_health_refresh_interval_ms: DEFAULT_PROVIDER_HEALTH_REFRESH_INTERVAL_MS,
            host_power_monitor_active_interval_ms: 30_000,
            host_power_monitor_idle_interval_ms: 300_000,
            pause_when_host_locked: true,
            pause_when_host_low_power: true,
            pause_when_client_low_power: true,
            pause_when_on_battery: false,
        },
    }
}

fn normalize_profile(profile: &str) -> Option<&'static str> {
    match profile {
        "performance" => Some("performance"),
        "balanced" => Some("balanced"),
        "battery-saver" => Some("battery-saver"),
        _ => None,
    }
}

/// 对齐 `getBackgroundActivityBaseProfile`。
pub fn background_activity_base_profile(settings: &BackgroundActivitySettings) -> String {
    if settings.profile == "custom" {
        return settings
            .base_profile
            .as_deref()
            .and_then(normalize_profile)
            .unwrap_or(DEFAULT_BACKGROUND_ACTIVITY_PROFILE)
            .to_owned();
    }
    normalize_profile(&settings.profile)
        .unwrap_or(DEFAULT_BACKGROUND_ACTIVITY_PROFILE)
        .to_owned()
}

/// 对齐 `resolveBackgroundActivitySettings`。
pub fn resolve_background_activity(
    settings: &BackgroundActivitySettings,
) -> ResolvedBackgroundActivity {
    let base_profile = background_activity_base_profile(settings);
    let preset = preset(&base_profile);
    if settings.profile != "custom" {
        return preset;
    }
    let overrides = &settings.overrides;
    ResolvedBackgroundActivity {
        profile: base_profile,
        automatic_git_fetch_interval_ms: overrides
            .automatic_git_fetch_interval
            .unwrap_or(preset.automatic_git_fetch_interval_ms),
        provider_health_refresh_interval_ms: overrides
            .provider_health_refresh_interval
            .unwrap_or(preset.provider_health_refresh_interval_ms),
        host_power_monitor_active_interval_ms: overrides
            .host_power_monitor_active_interval
            .unwrap_or(preset.host_power_monitor_active_interval_ms),
        host_power_monitor_idle_interval_ms: overrides
            .host_power_monitor_idle_interval
            .unwrap_or(preset.host_power_monitor_idle_interval_ms),
        pause_when_host_locked: overrides
            .pause_when_host_locked
            .unwrap_or(preset.pause_when_host_locked),
        pause_when_host_low_power: overrides
            .pause_when_host_low_power
            .unwrap_or(preset.pause_when_host_low_power),
        pause_when_client_low_power: overrides
            .pause_when_client_low_power
            .unwrap_or(preset.pause_when_client_low_power),
        pause_when_on_battery: overrides
            .pause_when_on_battery
            .unwrap_or(preset.pause_when_on_battery),
    }
}

/// 对齐 `resolveServerBackgroundActivitySettings`：新的 `backgroundActivity` 仍是默认值
/// 而旧版 `backgroundActivityProfile` / `providerHealthRefreshInterval` 被改过时，采用旧字段。
pub fn resolve_server_background_activity(
    settings: &BackgroundActivitySettings,
    legacy_profile: Option<&str>,
    legacy_provider_health_refresh_interval_ms: Option<u64>,
) -> ResolvedBackgroundActivity {
    let default_profile =
        settings.profile == DEFAULT_BACKGROUND_ACTIVITY_PROFILE || settings.profile.is_empty();
    let background_activity_is_default =
        default_profile && settings.base_profile.is_none() && settings.overrides.is_empty();
    let legacy_profile_key = legacy_profile
        .and_then(normalize_profile)
        .unwrap_or(DEFAULT_BACKGROUND_ACTIVITY_PROFILE);
    let has_legacy_overrides = legacy_profile.is_some_and(|profile| {
        normalize_profile(profile) != Some(DEFAULT_BACKGROUND_ACTIVITY_PROFILE)
    }) || legacy_provider_health_refresh_interval_ms
        .is_some_and(|interval| interval != DEFAULT_PROVIDER_HEALTH_REFRESH_INTERVAL_MS);
    if background_activity_is_default && has_legacy_overrides {
        let legacy_preset = preset(legacy_profile_key);
        let interval = legacy_provider_health_refresh_interval_ms
            .unwrap_or(legacy_preset.provider_health_refresh_interval_ms);
        let mut resolved = legacy_preset;
        resolved.provider_health_refresh_interval_ms = interval;
        if interval != preset(legacy_profile_key).provider_health_refresh_interval_ms {
            resolved.profile = "custom".into();
        }
        return resolved;
    }
    resolve_background_activity(settings)
}

pub fn duration_seconds(ms: u64) -> u64 {
    (ms + 500) / 1_000
}

/// 当前 profile 预设下的 provider 健康检查间隔（秒），用于判断是否显示 Reset。
pub fn default_provider_health_interval_seconds(resolved: &ResolvedBackgroundActivity) -> u64 {
    duration_seconds(preset(&resolved.profile).provider_health_refresh_interval_ms)
}

pub fn provider_health_interval_seconds(resolved: &ResolvedBackgroundActivity) -> u64 {
    duration_seconds(resolved.provider_health_refresh_interval_ms)
}

pub fn provider_health_interval_is_overridden(resolved: &ResolvedBackgroundActivity) -> bool {
    resolved.provider_health_refresh_interval_ms
        != preset(&resolved.profile).provider_health_refresh_interval_ms
}

/// 对齐 `backgroundActivityOverrideSettings`：把当前 resolved 值完整写成 custom overrides，
/// 再覆盖 `provider_health_refresh_interval_seconds`：
/// - `None`：保持当前 resolved 间隔；
/// - `Some(None)`：移除该 override（Reset 为预设值）；
/// - `Some(Some(seconds))`：写入新间隔。
pub fn background_activity_override_settings(
    current: &BackgroundActivitySettings,
    resolved: &ResolvedBackgroundActivity,
    provider_health_refresh_interval_seconds: Option<Option<u64>>,
) -> BackgroundActivitySettings {
    let provider_interval_ms = match provider_health_refresh_interval_seconds {
        None => Some(resolved.provider_health_refresh_interval_ms),
        Some(None) => None,
        Some(Some(seconds)) => Some(seconds.saturating_mul(1_000)),
    };
    let overrides = BackgroundActivityOverrides {
        automatic_git_fetch_interval: Some(resolved.automatic_git_fetch_interval_ms),
        provider_health_refresh_interval: provider_interval_ms,
        host_power_monitor_active_interval: Some(resolved.host_power_monitor_active_interval_ms),
        host_power_monitor_idle_interval: Some(resolved.host_power_monitor_idle_interval_ms),
        pause_when_host_locked: Some(resolved.pause_when_host_locked),
        pause_when_host_low_power: Some(resolved.pause_when_host_low_power),
        pause_when_client_low_power: Some(resolved.pause_when_client_low_power),
        pause_when_on_battery: Some(resolved.pause_when_on_battery),
    };
    BackgroundActivitySettings {
        schema_version: BACKGROUND_ACTIVITY_SCHEMA_VERSION,
        profile: "custom".into(),
        base_profile: Some(background_activity_base_profile(current)),
        overrides,
    }
}

fn overrides_match_preset(
    resolved: &ResolvedBackgroundActivity,
    preset: &ResolvedBackgroundActivity,
) -> bool {
    resolved.automatic_git_fetch_interval_ms == preset.automatic_git_fetch_interval_ms
        && resolved.provider_health_refresh_interval_ms
            == preset.provider_health_refresh_interval_ms
        && resolved.host_power_monitor_active_interval_ms
            == preset.host_power_monitor_active_interval_ms
        && resolved.host_power_monitor_idle_interval_ms
            == preset.host_power_monitor_idle_interval_ms
        && resolved.pause_when_host_locked == preset.pause_when_host_locked
        && resolved.pause_when_host_low_power == preset.pause_when_host_low_power
        && resolved.pause_when_client_low_power == preset.pause_when_client_low_power
        && resolved.pause_when_on_battery == preset.pause_when_on_battery
}

/// 对齐 `resolveBackgroundActivityProfileOption`：解析出的值仍完全等于基础预设时
/// 归一化为该预设，否则显示 `"advanced"`。
pub fn background_activity_profile_option(resolved: &ResolvedBackgroundActivity) -> &'static str {
    let base = preset(&resolved.profile);
    if overrides_match_preset(resolved, &base) {
        normalize_profile(&resolved.profile).unwrap_or(DEFAULT_BACKGROUND_ACTIVITY_PROFILE)
    } else {
        "advanced"
    }
}

/// 对齐 `backgroundActivityProfileSettings`：选择预设时清空 overrides。
pub fn background_activity_profile_settings(profile: &str) -> BackgroundActivitySettings {
    BackgroundActivitySettings {
        schema_version: BACKGROUND_ACTIVITY_SCHEMA_VERSION,
        profile: normalize_profile(profile)
            .unwrap_or(DEFAULT_BACKGROUND_ACTIVITY_PROFILE)
            .into(),
        base_profile: None,
        overrides: BackgroundActivityOverrides::default(),
    }
}

/// 对齐 `resetBackgroundActivitySettings`。
pub fn reset_background_activity_settings() -> BackgroundActivitySettings {
    background_activity_profile_settings(DEFAULT_BACKGROUND_ACTIVITY_PROFILE)
}

/// 对齐 `backgroundActivitySharedPolicySettings`：切换共享策略时保留自定义 overrides。
pub fn background_activity_shared_policy_settings(
    current: &BackgroundActivitySettings,
    resolved: &ResolvedBackgroundActivity,
    profile: &str,
) -> BackgroundActivitySettings {
    let base = normalize_profile(profile).unwrap_or(DEFAULT_BACKGROUND_ACTIVITY_PROFILE);
    let overrides = if background_activity_profile_option(resolved) == "advanced" {
        current.overrides.clone()
    } else {
        BackgroundActivityOverrides::default()
    };
    if overrides.is_empty() {
        background_activity_profile_settings(base)
    } else {
        BackgroundActivitySettings {
            schema_version: BACKGROUND_ACTIVITY_SCHEMA_VERSION,
            profile: "custom".into(),
            base_profile: Some(base.into()),
            overrides,
        }
    }
}

/// 对话框各字段的 override patch（`None` 表示保留 resolved 值）。
#[derive(Clone, Debug, Default)]
pub struct BackgroundActivityOverridePatch {
    pub automatic_git_fetch_interval_seconds: Option<u64>,
    pub provider_health_refresh_interval_seconds: Option<u64>,
    pub host_power_monitor_active_interval_seconds: Option<u64>,
    pub host_power_monitor_idle_interval_seconds: Option<u64>,
    pub pause_when_host_locked: Option<bool>,
    pub pause_when_host_low_power: Option<bool>,
    pub pause_when_client_low_power: Option<bool>,
    pub pause_when_on_battery: Option<bool>,
}

/// 对齐 `backgroundActivityOverrideSettings` 的通用 patch：先把当前 resolved 完整写入
/// overrides，再按 patch 覆盖对应字段。
pub fn background_activity_override_patch(
    current: &BackgroundActivitySettings,
    resolved: &ResolvedBackgroundActivity,
    patch: BackgroundActivityOverridePatch,
) -> BackgroundActivitySettings {
    let seconds_ms = |seconds: u64| seconds.saturating_mul(1_000);
    let overrides = BackgroundActivityOverrides {
        automatic_git_fetch_interval: Some(
            patch
                .automatic_git_fetch_interval_seconds
                .map(seconds_ms)
                .unwrap_or(resolved.automatic_git_fetch_interval_ms),
        ),
        provider_health_refresh_interval: Some(
            patch
                .provider_health_refresh_interval_seconds
                .map(seconds_ms)
                .unwrap_or(resolved.provider_health_refresh_interval_ms),
        ),
        host_power_monitor_active_interval: Some(
            patch
                .host_power_monitor_active_interval_seconds
                .map(seconds_ms)
                .unwrap_or(resolved.host_power_monitor_active_interval_ms),
        ),
        host_power_monitor_idle_interval: Some(
            patch
                .host_power_monitor_idle_interval_seconds
                .map(seconds_ms)
                .unwrap_or(resolved.host_power_monitor_idle_interval_ms),
        ),
        pause_when_host_locked: Some(
            patch
                .pause_when_host_locked
                .unwrap_or(resolved.pause_when_host_locked),
        ),
        pause_when_host_low_power: Some(
            patch
                .pause_when_host_low_power
                .unwrap_or(resolved.pause_when_host_low_power),
        ),
        pause_when_client_low_power: Some(
            patch
                .pause_when_client_low_power
                .unwrap_or(resolved.pause_when_client_low_power),
        ),
        pause_when_on_battery: Some(
            patch
                .pause_when_on_battery
                .unwrap_or(resolved.pause_when_on_battery),
        ),
    };
    BackgroundActivitySettings {
        schema_version: BACKGROUND_ACTIVITY_SCHEMA_VERSION,
        profile: "custom".into(),
        base_profile: Some(background_activity_base_profile(current)),
        overrides,
    }
}

pub fn automatic_git_fetch_interval_seconds(resolved: &ResolvedBackgroundActivity) -> u64 {
    duration_seconds(resolved.automatic_git_fetch_interval_ms)
}

pub fn host_power_monitor_active_interval_seconds(resolved: &ResolvedBackgroundActivity) -> u64 {
    duration_seconds(resolved.host_power_monitor_active_interval_ms)
}

pub fn host_power_monitor_idle_interval_seconds(resolved: &ResolvedBackgroundActivity) -> u64 {
    duration_seconds(resolved.host_power_monitor_idle_interval_ms)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_presets_and_custom_overrides() {
        let balanced = BackgroundActivitySettings {
            profile: "balanced".into(),
            ..Default::default()
        };
        let resolved = resolve_background_activity(&balanced);
        assert_eq!(resolved.profile, "balanced");
        assert_eq!(provider_health_interval_seconds(&resolved), 300);
        assert!(!provider_health_interval_is_overridden(&resolved));

        let custom = BackgroundActivitySettings {
            profile: "custom".into(),
            base_profile: Some("performance".into()),
            overrides: BackgroundActivityOverrides {
                provider_health_refresh_interval: Some(60_000),
                pause_when_on_battery: Some(true),
                ..Default::default()
            },
            ..Default::default()
        };
        let resolved = resolve_background_activity(&custom);
        assert_eq!(resolved.profile, "performance");
        assert_eq!(provider_health_interval_seconds(&resolved), 60);
        assert!(resolved.pause_when_on_battery);
        assert!(!resolved.pause_when_host_low_power);
        assert_eq!(
            default_provider_health_interval_seconds(&resolved),
            60,
            "performance preset interval is 60s"
        );
        assert!(!provider_health_interval_is_overridden(&resolved));
    }

    #[test]
    fn resolves_legacy_settings_when_background_activity_is_default() {
        let default_bg = BackgroundActivitySettings {
            profile: "balanced".into(),
            ..Default::default()
        };
        let resolved =
            resolve_server_background_activity(&default_bg, Some("battery-saver"), Some(45_000));
        assert_eq!(resolved.profile, "custom");
        assert_eq!(provider_health_interval_seconds(&resolved), 45);
        assert_eq!(resolved.automatic_git_fetch_interval_ms, 0);
    }

    #[test]
    fn override_patch_keeps_resolved_values_and_supports_reset() {
        let current = BackgroundActivitySettings {
            profile: "balanced".into(),
            ..Default::default()
        };
        let resolved = resolve_background_activity(&current);
        let patched = background_activity_override_settings(&current, &resolved, Some(Some(90)));
        assert_eq!(patched.profile, "custom");
        assert_eq!(patched.base_profile.as_deref(), Some("balanced"));
        assert_eq!(
            patched.overrides.provider_health_refresh_interval,
            Some(90_000)
        );
        assert_eq!(
            patched.overrides.pause_when_host_locked,
            Some(resolved.pause_when_host_locked)
        );

        let reset = background_activity_override_settings(&current, &resolved, Some(None));
        assert_eq!(reset.overrides.provider_health_refresh_interval, None);
        assert_eq!(reset.profile, "custom");
    }
    #[test]
    fn profile_option_normalizes_preset_and_marks_custom() {
        let balanced = background_activity_settings_for_test("balanced");
        assert_eq!(
            background_activity_profile_option(&resolve_background_activity(&balanced)),
            "balanced"
        );
        let custom = background_activity_override_patch(
            &balanced,
            &resolve_background_activity(&balanced),
            BackgroundActivityOverridePatch {
                automatic_git_fetch_interval_seconds: Some(45),
                ..Default::default()
            },
        );
        assert_eq!(
            background_activity_profile_option(&resolve_background_activity(&custom)),
            "advanced"
        );
        assert_eq!(
            background_activity_profile_settings("performance").profile,
            "performance"
        );
        assert_eq!(reset_background_activity_settings().profile, "balanced");
    }

    #[test]
    fn shared_policy_preserves_custom_overrides_only_when_custom() {
        let balanced = background_activity_settings_for_test("balanced");
        let perf = background_activity_shared_policy_settings(
            &balanced,
            &resolve_background_activity(&balanced),
            "performance",
        );
        assert_eq!(perf.profile, "performance");
        assert!(perf.overrides.is_empty());

        let custom = background_activity_override_patch(
            &balanced,
            &resolve_background_activity(&balanced),
            BackgroundActivityOverridePatch {
                pause_when_on_battery: Some(true),
                ..Default::default()
            },
        );
        let switched = background_activity_shared_policy_settings(
            &custom,
            &resolve_background_activity(&custom),
            "battery-saver",
        );
        assert_eq!(switched.profile, "custom");
        assert_eq!(switched.base_profile.as_deref(), Some("battery-saver"));
        assert_eq!(switched.overrides.pause_when_on_battery, Some(true));
    }

    #[test]
    fn override_patch_sets_interval_and_booleans() {
        let current = background_activity_settings_for_test("balanced");
        let resolved = resolve_background_activity(&current);
        let patched = background_activity_override_patch(
            &current,
            &resolved,
            BackgroundActivityOverridePatch {
                automatic_git_fetch_interval_seconds: Some(35),
                provider_health_refresh_interval_seconds: Some(330),
                pause_when_on_battery: Some(true),
                ..Default::default()
            },
        );
        let next = resolve_background_activity(&patched);
        assert_eq!(automatic_git_fetch_interval_seconds(&next), 35);
        assert_eq!(provider_health_interval_seconds(&next), 330);
        assert!(next.pause_when_on_battery);
        assert!(next.pause_when_host_locked);
    }

    fn background_activity_settings_for_test(profile: &str) -> BackgroundActivitySettings {
        background_activity_profile_settings(profile)
    }
}
