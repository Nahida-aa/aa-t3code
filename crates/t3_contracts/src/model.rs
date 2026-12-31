//! 对齐 t3code `packages/contracts/src/model.ts` 的模型能力与选项描述。
//!
//! Provider 设置页用 `optionDescriptors` 判断推理控制、Fast mode 以及自定义模型的可编辑选项。

use serde::{Deserialize, Serialize};
use serde_json::Value;

const REASONING_OPTION_IDS: &[&str] = &[
    "reasoningEffort",
    "effort",
    "reasoning",
    "thinking",
    "variant",
    "thought_level",
];

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderOptionChoice {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub is_default: Option<bool>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderOptionDescriptor {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub label: String,
    #[serde(rename = "type", default, skip_serializing_if = "String::is_empty")]
    pub descriptor_type: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub options: Vec<ProviderOptionChoice>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub current_value: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prompt_injected_values: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<String>,
}

impl ProviderOptionDescriptor {
    pub fn is_select(&self) -> bool {
        self.descriptor_type == "select"
    }

    pub fn is_boolean(&self) -> bool {
        self.descriptor_type == "boolean"
    }

    /// 对齐 `isReasoningControl`：select 且 role=reasoning，或 id 属于已知推理选项。
    pub fn is_reasoning_control(&self) -> bool {
        (self.is_select() && self.role.as_deref() == Some("reasoning"))
            || REASONING_OPTION_IDS.contains(&self.id.as_str())
    }

    /// 对齐 `describeModelCapabilities` 的 Fast mode 判定。
    pub fn offers_fast_mode(&self) -> bool {
        if self.id == "fastMode" {
            return true;
        }
        self.id == "serviceTier"
            && self.is_select()
            && self
                .options
                .iter()
                .any(|option| option.id == "fast" || option.label == "Fast")
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelCapabilities {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub option_descriptors: Vec<ProviderOptionDescriptor>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub option_profile_id: Option<String>,
}

impl ModelCapabilities {
    pub fn has_reasoning_control(&self) -> bool {
        self.option_descriptors
            .iter()
            .any(ProviderOptionDescriptor::is_reasoning_control)
    }

    pub fn has_fast_mode(&self) -> bool {
        self.option_descriptors
            .iter()
            .any(ProviderOptionDescriptor::offers_fast_mode)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ProviderOptionSelectionValue {
    String(String),
    Boolean(bool),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderOptionSelection {
    pub id: String,
    pub value: ProviderOptionSelectionValue,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelSelection {
    #[serde(default)]
    pub instance_id: String,
    #[serde(default)]
    pub model: String,
    #[serde(default)]
    pub options: Vec<ProviderOptionSelection>,
}

impl ModelSelection {
    /// 对齐 `DEFAULT_SERVER_SETTINGS.textGenerationModelSelection`。
    pub fn default_text_generation() -> Self {
        Self {
            instance_id: "codex".into(),
            model: "gpt-6-luna".into(),
            options: vec![ProviderOptionSelection {
                id: "reasoningEffort".into(),
                value: ProviderOptionSelectionValue::String("low".into()),
            }],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_capabilities_and_describes_reasoning_and_fast_mode() {
        let capabilities: ModelCapabilities = serde_json::from_value(serde_json::json!({
            "optionDescriptors": [
                {
                    "id": "reasoningEffort",
                    "label": "Reasoning",
                    "type": "select",
                    "options": [
                        { "id": "low", "label": "Low" },
                        { "id": "high", "label": "High", "isDefault": true }
                    ],
                    "currentValue": "low"
                },
                {
                    "id": "serviceTier",
                    "label": "Speed",
                    "type": "select",
                    "options": [
                        { "id": "default", "label": "Standard" },
                        { "id": "fast", "label": "Fast" }
                    ]
                }
            ]
        }))
        .unwrap();
        assert_eq!(capabilities.option_descriptors.len(), 2);
        assert!(capabilities.has_reasoning_control());
        assert!(capabilities.has_fast_mode());
        assert!(capabilities.option_descriptors[0].is_reasoning_control());

        let round_trip = serde_json::to_value(&capabilities).unwrap();
        assert_eq!(round_trip["optionDescriptors"][0]["id"], "reasoningEffort");
        assert!(round_trip["optionDescriptors"][0].get("type").is_some());
    }

    #[test]
    fn unknown_descriptor_type_still_parses() {
        let capabilities: ModelCapabilities = serde_json::from_value(serde_json::json!({
            "optionDescriptors": [{ "id": "future", "label": "Future", "type": "multiselect" }]
        }))
        .unwrap();
        assert_eq!(
            capabilities.option_descriptors[0].descriptor_type,
            "multiselect"
        );
        assert!(!capabilities.option_descriptors[0].offers_fast_mode());
    }

    #[test]
    fn role_reasoning_select_is_reasoning_control() {
        let descriptor: ProviderOptionDescriptor = serde_json::from_value(serde_json::json!({
            "id": "custom",
            "label": "Thought",
            "type": "select",
            "role": "reasoning",
            "options": []
        }))
        .unwrap();
        assert!(descriptor.is_reasoning_control());
    }
}
