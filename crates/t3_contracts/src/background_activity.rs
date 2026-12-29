//! 对齐 t3code `BackgroundActivitySettings` / `BackgroundActivityOverrides`
//! （`packages/contracts/src/settings.ts`）的线协议结构。
//!
//! 时长字段 `DurationFromMillis` 在 wire 上是毫秒数；为兼容测试/旧服务端，
//! 解析时也接受数字字符串与 `{ "millis": ... }`。

use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;

#[derive(Deserialize)]
#[serde(untagged)]
enum MillisWire {
    Int(u64),
    Float(f64),
    Str(String),
    Object { millis: Option<u64> },
}

fn optional_millis(value: Option<MillisWire>) -> Option<u64> {
    match value? {
        MillisWire::Int(value) => Some(value),
        MillisWire::Float(value) if value.is_finite() && value >= 0.0 => Some(value.round() as u64),
        MillisWire::Float(_) => None,
        MillisWire::Str(value) => value.trim().parse::<u64>().ok(),
        MillisWire::Object { millis } => millis,
    }
}

pub fn parse_optional_millis(value: Option<&Value>) -> Option<u64> {
    let wire: Option<MillisWire> =
        value.and_then(|value| serde_json::from_value(value.clone()).ok());
    optional_millis(wire)
}

fn deserialize_optional_millis<'de, D>(deserializer: D) -> Result<Option<u64>, D::Error>
where
    D: Deserializer<'de>,
{
    let wire = Option::<MillisWire>::deserialize(deserializer)?;
    Ok(optional_millis(wire))
}

fn default_schema_version() -> u8 {
    1
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackgroundActivityOverrides {
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "deserialize_optional_millis"
    )]
    pub automatic_git_fetch_interval: Option<u64>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "deserialize_optional_millis"
    )]
    pub provider_health_refresh_interval: Option<u64>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "deserialize_optional_millis"
    )]
    pub host_power_monitor_active_interval: Option<u64>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "deserialize_optional_millis"
    )]
    pub host_power_monitor_idle_interval: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pause_when_host_locked: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pause_when_host_low_power: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pause_when_client_low_power: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pause_when_on_battery: Option<bool>,
}

impl BackgroundActivityOverrides {
    pub fn is_empty(&self) -> bool {
        self == &Self::default()
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackgroundActivitySettings {
    #[serde(default = "default_schema_version")]
    pub schema_version: u8,
    #[serde(default)]
    pub profile: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base_profile: Option<String>,
    #[serde(default)]
    pub overrides: BackgroundActivityOverrides,
}

impl Default for BackgroundActivitySettings {
    fn default() -> Self {
        Self {
            schema_version: 1,
            profile: String::new(),
            base_profile: None,
            overrides: BackgroundActivityOverrides::default(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_custom_background_activity_and_duration_fallbacks() {
        let settings: BackgroundActivitySettings = serde_json::from_value(serde_json::json!({
            "schemaVersion": 1,
            "profile": "custom",
            "baseProfile": "performance",
            "overrides": {
                "providerHealthRefreshInterval": 60000,
                "automaticGitFetchInterval": "15000",
                "hostPowerMonitorActiveInterval": { "millis": 30000 },
                "pauseWhenOnBattery": false
            }
        }))
        .unwrap();
        assert_eq!(settings.profile, "custom");
        assert_eq!(settings.base_profile.as_deref(), Some("performance"));
        assert_eq!(
            settings.overrides.provider_health_refresh_interval,
            Some(60_000)
        );
        assert_eq!(
            settings.overrides.automatic_git_fetch_interval,
            Some(15_000)
        );
        assert_eq!(
            settings.overrides.host_power_monitor_active_interval,
            Some(30_000)
        );
        assert_eq!(settings.overrides.pause_when_on_battery, Some(false));
        let wire = serde_json::to_value(&settings).unwrap();
        assert_eq!(
            wire.pointer("/overrides/providerHealthRefreshInterval")
                .and_then(Value::as_u64),
            Some(60_000)
        );
    }

    #[test]
    fn parse_optional_millis_accepts_numbers_and_strings() {
        assert_eq!(
            parse_optional_millis(Some(&Value::from(300000))),
            Some(300000)
        );
        assert_eq!(
            parse_optional_millis(Some(&Value::String("45000".into()))),
            Some(45000)
        );
        assert_eq!(parse_optional_millis(None), None);
    }
}
