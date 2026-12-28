//! 客户端设置契约，对应 t3code `packages/contracts/src/settings.ts` 的 `ClientSettingsSchema`。
//!
//! 当前只声明与 Environments 相关的字段子集；未知字段忽略，解码缺省值对齐上游
//! `loadBalancingEnabled=false`、`loadBalancingWeights={}`。

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// 对齐 t3code `ClientSettingsSchema` 中与 Environments 相关的字段。
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ClientSettings {
    pub load_balancing_enabled: bool,
    pub load_balancing_weights: BTreeMap<String, u16>,
}

impl ClientSettings {
    /// 未设置权重的环境使用默认值 50（`Normal`）。
    pub fn weight_for(&self, environment_id: &str) -> u16 {
        self.load_balancing_weights
            .get(environment_id)
            .copied()
            .unwrap_or(50)
    }

    /// 权重回到默认 50 时移除条目，保持持久化结果与上游默认值一致。
    pub fn set_weight(&mut self, environment_id: &str, weight: u16) {
        if weight == 50 {
            self.load_balancing_weights.remove(environment_id);
        } else {
            self.load_balancing_weights
                .insert(environment_id.to_owned(), weight);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_match_client_settings_schema() {
        let settings = ClientSettings::default();
        assert!(!settings.load_balancing_enabled);
        assert!(settings.load_balancing_weights.is_empty());
        assert_eq!(settings.weight_for("env-1"), 50);
    }

    #[test]
    fn set_weight_removes_default_value() {
        let mut settings = ClientSettings::default();
        settings.set_weight("env-1", 100);
        assert_eq!(settings.weight_for("env-1"), 100);
        assert_eq!(settings.load_balancing_weights.get("env-1"), Some(&100));
        settings.set_weight("env-1", 50);
        assert_eq!(settings.weight_for("env-1"), 50);
        assert!(settings.load_balancing_weights.is_empty());
    }

    #[test]
    fn serde_uses_camel_case_and_defaults_missing_fields() {
        let raw = r#"{"loadBalancingEnabled":true,"loadBalancingWeights":{"env-1":100}}"#;
        let settings: ClientSettings = serde_json::from_str(raw).unwrap();
        assert!(settings.load_balancing_enabled);
        assert_eq!(settings.weight_for("env-1"), 100);
        let encoded = serde_json::to_value(&settings).unwrap();
        assert_eq!(
            encoded,
            serde_json::json!({
                "loadBalancingEnabled": true,
                "loadBalancingWeights": { "env-1": 100 }
            })
        );

        let empty: ClientSettings = serde_json::from_str("{}").unwrap();
        assert_eq!(empty, ClientSettings::default());
    }
}
