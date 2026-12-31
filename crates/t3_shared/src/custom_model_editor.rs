//! 对齐 t3code `packages/client-runtime/src/customModelEditor.ts` 与
//! `packages/shared/src/model.ts` 的自定义模型纯逻辑。

use std::collections::HashSet;

use serde_json::Value;
use t3_contracts::model::{ModelCapabilities, ProviderOptionChoice, ProviderOptionDescriptor};
use t3_contracts::provider::{ProviderInstanceConfig, ServerProviderModel};

pub const MAX_CUSTOM_MODEL_LENGTH: usize = 256;

#[derive(Clone, Debug, PartialEq)]
pub struct CustomModelDefinition {
    pub slug: String,
    pub name: String,
    pub capabilities: Option<ModelCapabilities>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EditorChoice {
    pub key: String,
    pub id: String,
    pub label: String,
    pub is_default: bool,
    pub description: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EditorDescriptor {
    pub key: String,
    /// `"select"` 或 `"boolean"`。
    pub kind: String,
    pub id: String,
    pub label: String,
    pub choices: Vec<EditorChoice>,
    pub current_boolean_value: Option<bool>,
    pub description: Option<String>,
}

impl EditorDescriptor {
    pub fn is_select(&self) -> bool {
        self.kind == "select"
    }

    pub fn is_boolean(&self) -> bool {
        self.kind == "boolean"
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CustomModelDraft {
    pub slug: String,
    pub name: String,
    pub descriptors: Vec<EditorDescriptor>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DescriptorPresetChoice {
    pub id: &'static str,
    pub label: &'static str,
    pub is_default: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DescriptorPreset {
    pub id: &'static str,
    pub label: &'static str,
    pub kind: &'static str,
    pub choices: &'static [DescriptorPresetChoice],
}

const EFFORT_CHOICES: &[DescriptorPresetChoice] = &[
    DescriptorPresetChoice {
        id: "low",
        label: "Low",
        is_default: false,
    },
    DescriptorPresetChoice {
        id: "medium",
        label: "Medium",
        is_default: true,
    },
    DescriptorPresetChoice {
        id: "high",
        label: "High",
        is_default: false,
    },
    DescriptorPresetChoice {
        id: "xhigh",
        label: "Extra High",
        is_default: false,
    },
];

const CLAUDE_EFFORT_CHOICES: &[DescriptorPresetChoice] = &[
    DescriptorPresetChoice {
        id: "low",
        label: "Low",
        is_default: false,
    },
    DescriptorPresetChoice {
        id: "medium",
        label: "Medium",
        is_default: false,
    },
    DescriptorPresetChoice {
        id: "high",
        label: "High",
        is_default: true,
    },
    DescriptorPresetChoice {
        id: "xhigh",
        label: "Extra High",
        is_default: false,
    },
    DescriptorPresetChoice {
        id: "max",
        label: "Max",
        is_default: false,
    },
];

const PI_THINKING_CHOICES: &[DescriptorPresetChoice] = &[
    DescriptorPresetChoice {
        id: "off",
        label: "Off",
        is_default: false,
    },
    DescriptorPresetChoice {
        id: "minimal",
        label: "Minimal",
        is_default: false,
    },
    DescriptorPresetChoice {
        id: "low",
        label: "Low",
        is_default: false,
    },
    DescriptorPresetChoice {
        id: "medium",
        label: "Medium",
        is_default: true,
    },
    DescriptorPresetChoice {
        id: "high",
        label: "High",
        is_default: false,
    },
    DescriptorPresetChoice {
        id: "xhigh",
        label: "Extra High",
        is_default: false,
    },
    DescriptorPresetChoice {
        id: "max",
        label: "Max",
        is_default: false,
    },
];

const CODEX_PRESETS: &[DescriptorPreset] = &[
    DescriptorPreset {
        id: "reasoningEffort",
        label: "Reasoning",
        kind: "select",
        choices: EFFORT_CHOICES,
    },
    DescriptorPreset {
        id: "serviceTier",
        label: "Speed",
        kind: "select",
        choices: &[
            DescriptorPresetChoice {
                id: "default",
                label: "Standard",
                is_default: true,
            },
            DescriptorPresetChoice {
                id: "fast",
                label: "Fast",
                is_default: false,
            },
        ],
    },
];

const CLAUDE_PRESETS: &[DescriptorPreset] = &[
    DescriptorPreset {
        id: "effort",
        label: "Reasoning",
        kind: "select",
        choices: CLAUDE_EFFORT_CHOICES,
    },
    DescriptorPreset {
        id: "fastMode",
        label: "Fast Mode",
        kind: "boolean",
        choices: &[],
    },
    DescriptorPreset {
        id: "thinking",
        label: "Thinking",
        kind: "boolean",
        choices: &[],
    },
];

const CURSOR_PRESETS: &[DescriptorPreset] = &[
    DescriptorPreset {
        id: "reasoning",
        label: "Reasoning",
        kind: "select",
        choices: EFFORT_CHOICES,
    },
    DescriptorPreset {
        id: "fastMode",
        label: "Fast Mode",
        kind: "boolean",
        choices: &[],
    },
    DescriptorPreset {
        id: "thinking",
        label: "Thinking",
        kind: "boolean",
        choices: &[],
    },
];

const COPILOT_PRESETS: &[DescriptorPreset] = &[DescriptorPreset {
    id: "reasoningEffort",
    label: "Reasoning",
    kind: "select",
    choices: EFFORT_CHOICES,
}];

const PI_PRESETS: &[DescriptorPreset] = &[DescriptorPreset {
    id: "thinking",
    label: "Thinking",
    kind: "select",
    choices: PI_THINKING_CHOICES,
}];

const OPENCODE_PRESETS: &[DescriptorPreset] = &[
    DescriptorPreset {
        id: "variant",
        label: "Reasoning",
        kind: "select",
        choices: EFFORT_CHOICES,
    },
    DescriptorPreset {
        id: "agent",
        label: "Agent",
        kind: "select",
        choices: &[
            DescriptorPresetChoice {
                id: "build",
                label: "Build",
                is_default: true,
            },
            DescriptorPresetChoice {
                id: "plan",
                label: "Plan",
                is_default: false,
            },
        ],
    },
];

/// 当前 draft 中所有 key 的最大编号 + 1。
fn next_editor_key(draft: &CustomModelDraft) -> String {
    fn key_number(key: &str) -> Option<u64> {
        key.strip_prefix('k')?.parse().ok()
    }
    let mut max = 0;
    for descriptor in &draft.descriptors {
        if let Some(number) = key_number(&descriptor.key) {
            max = max.max(number);
        }
        for choice in &descriptor.choices {
            if let Some(number) = key_number(&choice.key) {
                max = max.max(number);
            }
        }
    }
    format!("k{}", max + 1)
}

fn choice_from_preset(preset: &DescriptorPresetChoice, key: String) -> EditorChoice {
    EditorChoice {
        key,
        id: preset.id.to_owned(),
        label: preset.label.to_owned(),
        is_default: preset.is_default,
        description: None,
    }
}

fn descriptor_from_preset(preset: &DescriptorPreset, key: String) -> EditorDescriptor {
    let choices = preset
        .choices
        .iter()
        .enumerate()
        .map(|(index, choice)| choice_from_preset(choice, format!("{key}c{index}")))
        .collect();
    EditorDescriptor {
        key,
        kind: preset.kind.to_owned(),
        id: preset.id.to_owned(),
        label: preset.label.to_owned(),
        choices,
        current_boolean_value: None,
        description: None,
    }
}

fn descriptor_to_editor(descriptor: &ProviderOptionDescriptor, key: String) -> EditorDescriptor {
    let prompt_injected = descriptor
        .prompt_injected_values
        .clone()
        .unwrap_or_default();
    let type_name = if descriptor.is_boolean() {
        "boolean"
    } else {
        "select"
    };
    let mut choices: Vec<ProviderOptionChoice> = if descriptor.is_select() {
        descriptor
            .options
            .iter()
            .filter(|option| !prompt_injected.contains(&option.id))
            .cloned()
            .collect()
    } else {
        Vec::new()
    };
    let current_value = descriptor
        .current_value
        .as_ref()
        .and_then(Value::as_str)
        .map(str::to_owned);
    let default_index = choices
        .iter()
        .position(|option| Some(&option.id) == current_value.as_ref())
        .or_else(|| {
            choices
                .iter()
                .position(|option| option.is_default == Some(true))
        });
    let editor_choices = choices
        .iter()
        .enumerate()
        .map(|(index, option)| EditorChoice {
            key: format!("{key}c{index}"),
            id: option.id.clone(),
            label: option.label.clone(),
            is_default: default_index == Some(index),
            description: option.description.clone(),
        })
        .collect();
    choices.clear();
    EditorDescriptor {
        key,
        kind: type_name.to_owned(),
        id: descriptor.id.clone(),
        label: descriptor.label.clone(),
        choices: editor_choices,
        current_boolean_value: descriptor
            .current_value
            .as_ref()
            .and_then(Value::as_bool)
            .filter(|_| descriptor.is_boolean()),
        description: descriptor.description.clone(),
    }
}

fn descriptors_from_capabilities(
    capabilities: Option<&ModelCapabilities>,
    driver: Option<&str>,
) -> Vec<EditorDescriptor> {
    capabilities
        .map(|capabilities| capabilities.option_descriptors.as_slice())
        .unwrap_or_default()
        .iter()
        .filter(|descriptor| driver != Some("claudeAgent") || descriptor.id != "contextWindow")
        .enumerate()
        .map(|(index, descriptor)| descriptor_to_editor(descriptor, format!("k{}", index + 1)))
        .collect()
}

pub fn custom_model_draft_from_definition(entry: &CustomModelDefinition) -> CustomModelDraft {
    CustomModelDraft {
        slug: entry.slug.clone(),
        name: if entry.name == entry.slug {
            String::new()
        } else {
            entry.name.clone()
        },
        descriptors: descriptors_from_capabilities(entry.capabilities.as_ref(), None),
    }
}

pub fn empty_custom_model_draft() -> CustomModelDraft {
    CustomModelDraft::default()
}

pub fn custom_model_placeholder(driver: Option<&str>) -> &'static str {
    match driver {
        Some("codex") => "gpt-6.7-codex-ultra-preview",
        Some("claudeAgent") => "claude-sonnet-5",
        Some("cursor") => "claude-sonnet-4-6",
        Some("opencode") => "openai/gpt-5",
        Some("githubCopilot") => "claude-sonnet-5.6",
        Some("pi") => "anthropic/claude-sonnet-5",
        _ => "model-slug",
    }
}

/// Antigravity 的模型只来自它自己的账号。
pub fn supports_custom_models(driver: Option<&str>) -> bool {
    driver != Some("antigravity")
}

pub fn option_presets(driver: Option<&str>) -> &'static [DescriptorPreset] {
    match driver {
        Some("codex") => CODEX_PRESETS,
        Some("claudeAgent") => CLAUDE_PRESETS,
        Some("cursor") => CURSOR_PRESETS,
        Some("githubCopilot") => COPILOT_PRESETS,
        Some("pi") => PI_PRESETS,
        Some("opencode") => OPENCODE_PRESETS,
        _ => &[],
    }
}

pub fn unused_option_presets<'a>(
    draft: &CustomModelDraft,
    presets: &'a [DescriptorPreset],
) -> Vec<&'a DescriptorPreset> {
    presets
        .iter()
        .filter(|preset| {
            !draft
                .descriptors
                .iter()
                .any(|descriptor| descriptor.id == preset.id)
        })
        .collect()
}

pub fn option_sources(models: &[ServerProviderModel]) -> Vec<&ServerProviderModel> {
    models
        .iter()
        .filter(|model| {
            !model.is_custom
                && model
                    .capabilities
                    .as_ref()
                    .is_some_and(|capabilities| !capabilities.option_descriptors.is_empty())
        })
        .collect()
}

pub fn validate_custom_model_draft(draft: &CustomModelDraft) -> Option<String> {
    let mut seen_ids = HashSet::new();
    for (index, descriptor) in draft.descriptors.iter().enumerate() {
        let position = index + 1;
        let id = descriptor.id.trim();
        if id.is_empty() {
            return Some(format!("Option {position} needs an id."));
        }
        if !seen_ids.insert(id) {
            return Some(format!("Option {position}: id \"{id}\" is used twice."));
        }
        if descriptor.label.trim().is_empty() {
            return Some(format!("Option {position} needs a label."));
        }
        if !descriptor.is_select() {
            continue;
        }
        if descriptor.choices.is_empty() {
            return Some(format!("Option {position} needs at least one choice."));
        }
        let mut seen_choices = HashSet::new();
        for choice in &descriptor.choices {
            let choice_id = choice.id.trim();
            if choice_id.is_empty() {
                return Some(format!("Option {position} has a choice without a value."));
            }
            if !seen_choices.insert(choice_id) {
                return Some(format!(
                    "Option {position}: choice \"{choice_id}\" is used twice."
                ));
            }
        }
    }
    None
}

pub fn custom_model_definition_from_draft(draft: &CustomModelDraft) -> CustomModelDefinition {
    let slug = draft.slug.trim().to_owned();
    let descriptors: Vec<ProviderOptionDescriptor> = draft
        .descriptors
        .iter()
        .map(|descriptor| {
            let id = descriptor.id.trim().to_owned();
            let label = descriptor.label.trim().to_owned();
            if descriptor.is_boolean() {
                ProviderOptionDescriptor {
                    id,
                    label,
                    descriptor_type: "boolean".into(),
                    description: descriptor.description.clone(),
                    current_value: descriptor.current_boolean_value.map(Value::Bool),
                    ..Default::default()
                }
            } else {
                let options: Vec<ProviderOptionChoice> = descriptor
                    .choices
                    .iter()
                    .map(|choice| {
                        let choice_id = choice.id.trim().to_owned();
                        ProviderOptionChoice {
                            label: if choice.label.trim().is_empty() {
                                choice_id.clone()
                            } else {
                                choice.label.trim().to_owned()
                            },
                            is_default: choice.is_default.then_some(true),
                            description: choice.description.clone(),
                            id: choice_id,
                        }
                    })
                    .collect();
                let current_value = options
                    .iter()
                    .find(|option| option.is_default == Some(true))
                    .map(|option| option.id.clone());
                ProviderOptionDescriptor {
                    id,
                    label,
                    descriptor_type: "select".into(),
                    description: descriptor.description.clone(),
                    options,
                    current_value: current_value.map(Value::String),
                    ..Default::default()
                }
            }
        })
        .collect();
    let name = draft.name.trim();
    CustomModelDefinition {
        slug,
        name: if name.is_empty() {
            draft.slug.trim().to_owned()
        } else {
            name.to_owned()
        },
        capabilities: (!descriptors.is_empty()).then_some(ModelCapabilities {
            option_descriptors: descriptors,
            option_profile_id: None,
        }),
    }
}

pub fn custom_model_slug_problem(
    input: &str,
    models: &[ServerProviderModel],
    custom_models: &[CustomModelDefinition],
) -> Option<String> {
    let slug = input.trim();
    if slug.is_empty() {
        return Some("Enter a model ID.".into());
    }
    if models
        .iter()
        .any(|model| !model.is_custom && model.slug == slug)
    {
        return Some("That model is already built in.".into());
    }
    if slug.chars().count() > MAX_CUSTOM_MODEL_LENGTH {
        return Some(format!(
            "Model IDs must be {MAX_CUSTOM_MODEL_LENGTH} characters or fewer."
        ));
    }
    if custom_models.iter().any(|entry| entry.slug == slug) {
        return Some("That custom model is already saved.".into());
    }
    None
}

pub fn read_custom_model_entries(value: Option<&Value>) -> Vec<CustomModelDefinition> {
    let Some(Value::Array(entries)) = value else {
        return Vec::new();
    };
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for raw in entries {
        let (slug, name, capabilities) = match raw {
            Value::String(slug) => (Some(slug.as_str()), None, None),
            Value::Object(object) => (
                object.get("slug").and_then(Value::as_str),
                object.get("name").and_then(Value::as_str),
                object.get("capabilities"),
            ),
            _ => continue,
        };
        let Some(slug) = slug.map(str::trim).filter(|slug| !slug.is_empty()) else {
            continue;
        };
        if !seen.insert(slug.to_owned()) {
            continue;
        }
        let name = name
            .map(str::trim)
            .filter(|name| !name.is_empty())
            .unwrap_or(slug)
            .to_owned();
        let capabilities = capabilities.and_then(|raw| {
            serde_json::from_value::<ModelCapabilities>(raw.clone())
                .ok()
                .map(|parsed| ModelCapabilities {
                    option_descriptors: parsed.option_descriptors,
                    option_profile_id: None,
                })
        });
        out.push(CustomModelDefinition {
            slug: slug.to_owned(),
            name,
            capabilities,
        });
    }
    out
}

pub fn to_custom_model_setting(entry: &CustomModelDefinition) -> Value {
    let descriptors = entry
        .capabilities
        .as_ref()
        .map(|capabilities| capabilities.option_descriptors.as_slice())
        .unwrap_or_default();
    let name = (entry.name != entry.slug).then_some(entry.name.as_str());
    if name.is_none() && descriptors.is_empty() {
        return Value::String(entry.slug.clone());
    }
    let mut object = serde_json::Map::new();
    object.insert("slug".into(), Value::String(entry.slug.clone()));
    if let Some(name) = name {
        object.insert("name".into(), Value::String(name.to_owned()));
    }
    if !descriptors.is_empty() {
        object.insert(
            "capabilities".into(),
            serde_json::to_value(ModelCapabilities {
                option_descriptors: descriptors.to_vec(),
                option_profile_id: None,
            })
            .unwrap_or(Value::Null),
        );
    }
    Value::Object(object)
}

pub fn read_instance_custom_models(
    instance: &ProviderInstanceConfig,
) -> Vec<CustomModelDefinition> {
    if !supports_custom_models(Some(&instance.driver)) {
        return Vec::new();
    }
    instance
        .config
        .as_ref()
        .and_then(|config| config.get("customModels"))
        .map(|value| read_custom_model_entries(Some(value)))
        .unwrap_or_default()
}

/// 空列表也会保留（清空不同于从未有过）。
pub fn with_custom_models(
    mut instance: ProviderInstanceConfig,
    models: &[CustomModelDefinition],
) -> ProviderInstanceConfig {
    let mut config = match instance.config.take() {
        Some(Value::Object(config)) => config,
        _ => serde_json::Map::new(),
    };
    config.insert(
        "customModels".into(),
        Value::Array(models.iter().map(to_custom_model_setting).collect()),
    );
    instance.config = Some(Value::Object(config));
    instance
}

pub fn with_option(
    draft: &CustomModelDraft,
    key: &str,
    patch: impl FnOnce(&mut EditorDescriptor),
) -> CustomModelDraft {
    let mut next = draft.clone();
    if let Some(descriptor) = next.descriptors.iter_mut().find(|item| item.key == key) {
        patch(descriptor);
    }
    next
}

pub fn without_option(draft: &CustomModelDraft, key: &str) -> CustomModelDraft {
    CustomModelDraft {
        descriptors: draft
            .descriptors
            .iter()
            .filter(|descriptor| descriptor.key != key)
            .cloned()
            .collect(),
        ..draft.clone()
    }
}

/// 添加一个预设或空选项，返回更新后的 draft 与新 key（用于展开新选项）。
pub fn with_new_option(
    draft: &CustomModelDraft,
    preset: Option<&DescriptorPreset>,
) -> (CustomModelDraft, String) {
    let key = next_editor_key(draft);
    let added = match preset {
        Some(preset) => descriptor_from_preset(preset, key.clone()),
        None => EditorDescriptor {
            key: key.clone(),
            kind: "select".into(),
            id: String::new(),
            label: String::new(),
            choices: Vec::new(),
            current_boolean_value: None,
            description: None,
        },
    };
    let mut next = draft.clone();
    next.descriptors.push(added);
    (next, key)
}

pub fn with_option_preset(
    draft: &CustomModelDraft,
    key: &str,
    preset: Option<&DescriptorPreset>,
) -> CustomModelDraft {
    let mut next = draft.clone();
    let Some(descriptor) = next.descriptors.iter_mut().find(|item| item.key == key) else {
        return next;
    };
    match preset {
        None => descriptor.id.clear(),
        Some(preset) => {
            let choice_key_prefix = key.to_owned();
            descriptor.id = preset.id.to_owned();
            descriptor.label = preset.label.to_owned();
            descriptor.kind = preset.kind.to_owned();
            descriptor.choices = preset
                .choices
                .iter()
                .enumerate()
                .map(|(index, choice)| {
                    choice_from_preset(choice, format!("{choice_key_prefix}c{index}"))
                })
                .collect();
            descriptor.current_boolean_value = None;
            descriptor.description = None;
        }
    }
    next
}

pub fn with_editor_choice(
    draft: &CustomModelDraft,
    key: &str,
    choice_key: &str,
    is_default: bool,
    update: impl FnOnce(&mut EditorChoice),
) -> CustomModelDraft {
    let mut next = draft.clone();
    let Some(descriptor) = next.descriptors.iter_mut().find(|item| item.key == key) else {
        return next;
    };
    let mut update = Some(update);
    for choice in &mut descriptor.choices {
        if choice.key == choice_key {
            if let Some(update) = update.take() {
                update(choice);
            }
            if is_default {
                choice.is_default = true;
            }
        } else if is_default {
            choice.is_default = false;
        }
    }
    next
}

pub fn with_copied_options(
    draft: &CustomModelDraft,
    model: &ServerProviderModel,
    driver: Option<&str>,
) -> CustomModelDraft {
    CustomModelDraft {
        slug: draft.slug.clone(),
        name: draft.name.clone(),
        descriptors: descriptors_from_capabilities(model.capabilities.as_ref(), driver),
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CustomModelProblemField {
    Slug,
    Options,
    Form,
}

#[derive(Clone, Debug, PartialEq)]
pub enum SettledCustomModel {
    Problem {
        field: CustomModelProblemField,
        text: String,
    },
    Saved,
    Write {
        sent: CustomModelDefinition,
        custom_models: Vec<CustomModelDefinition>,
    },
}

fn saved_form(model: &CustomModelDefinition) -> Value {
    Value::Array(
        read_custom_model_entries(Some(&Value::Array(vec![to_custom_model_setting(model)])))
            .iter()
            .map(to_custom_model_setting)
            .collect(),
    )
}

/// 保存表单时对当前环境的 customModels 做什么；`sent` 为上一次尝试发送的定义。
pub fn settle_custom_model(
    is_add: bool,
    draft: &CustomModelDraft,
    models: &[ServerProviderModel],
    custom_models: &[CustomModelDefinition],
    sent: Option<&CustomModelDefinition>,
) -> SettledCustomModel {
    let slug = draft.slug.trim().to_owned();
    let definition = custom_model_definition_from_draft(&CustomModelDraft {
        slug: slug.clone(),
        ..draft.clone()
    });
    let stored = custom_models.iter().find(|entry| entry.slug == slug);
    let landed = sent
        .is_some_and(|sent| stored.is_some_and(|stored| saved_form(stored) == saved_form(sent)));
    let options_problem = validate_custom_model_draft(draft);
    if landed
        && options_problem.is_none()
        && sent.is_some_and(|sent| saved_form(sent) == saved_form(&definition))
    {
        return SettledCustomModel::Saved;
    }
    if is_add && !landed {
        if let Some(text) = custom_model_slug_problem(&slug, models, custom_models) {
            return SettledCustomModel::Problem {
                field: CustomModelProblemField::Slug,
                text,
            };
        }
    } else if stored.is_none() {
        return SettledCustomModel::Problem {
            field: CustomModelProblemField::Form,
            text: "This custom model no longer exists.".into(),
        };
    }
    if let Some(text) = options_problem {
        return SettledCustomModel::Problem {
            field: CustomModelProblemField::Options,
            text,
        };
    }
    let next_models = match stored {
        None => {
            let mut next = custom_models.to_vec();
            next.push(definition.clone());
            next
        }
        Some(_) => custom_models
            .iter()
            .map(|entry| {
                if entry.slug == slug {
                    definition.clone()
                } else {
                    entry.clone()
                }
            })
            .collect(),
    };
    SettledCustomModel::Write {
        sent: definition,
        custom_models: next_models,
    }
}

/// 关闭表单是否会丢失未保存内容（包含未完成的选项编辑）。
pub fn custom_model_draft_changed(
    is_add: bool,
    draft: &CustomModelDraft,
    original: Option<&CustomModelDefinition>,
) -> bool {
    let initial = if is_add {
        empty_custom_model_draft()
    } else {
        original
            .map(custom_model_draft_from_definition)
            .unwrap_or_default()
    };
    let content = |draft: &CustomModelDraft| {
        Value::Array(
            draft
                .descriptors
                .iter()
                .map(|descriptor| {
                    serde_json::json!([
                        {
                            "type": descriptor.kind,
                            "id": descriptor.id,
                            "label": descriptor.label,
                            "currentBooleanValue": descriptor.current_boolean_value,
                            "description": descriptor.description,
                        },
                        descriptor
                            .choices
                            .iter()
                            .map(|choice| serde_json::json!({
                                "id": choice.id,
                                "label": choice.label,
                                "isDefault": choice.is_default,
                                "description": choice.description,
                            }))
                            .collect::<Vec<_>>()
                    ])
                })
                .collect::<Vec<_>>(),
        )
    };
    serde_json::json!([draft.slug, draft.name, content(draft)])
        != serde_json::json!([initial.slug, initial.name, content(&initial)])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn built_in(slug: &str, capabilities: Option<ModelCapabilities>) -> ServerProviderModel {
        ServerProviderModel {
            slug: slug.into(),
            name: slug.into(),
            capabilities,
            ..Default::default()
        }
    }

    #[test]
    fn presets_match_driver_and_remaining_options() {
        let presets = option_presets(Some("codex"));
        assert_eq!(presets.len(), 2);
        assert_eq!(presets[0].id, "reasoningEffort");
        let draft = with_new_option(&empty_custom_model_draft(), Some(&presets[0])).0;
        let unused = unused_option_presets(&draft, presets);
        assert_eq!(unused.len(), 1);
        assert_eq!(unused[0].id, "serviceTier");
        let claude = option_presets(Some("claudeAgent"));
        assert_eq!(claude.len(), 3);
        assert_eq!(claude[1].kind, "boolean");
        assert!(option_presets(Some("acpRegistry")).is_empty());
        assert!(!supports_custom_models(Some("antigravity")));
        assert!(supports_custom_models(Some("codex")));
        assert_eq!(custom_model_placeholder(Some("opencode")), "openai/gpt-5");
        assert_eq!(custom_model_placeholder(None), "model-slug");
    }

    #[test]
    fn reads_and_serializes_custom_model_entries() {
        let entries = read_custom_model_entries(Some(&serde_json::json!([
            "plain-slug",
            " plain-slug ",
            { "slug": " custom-one ", "name": " Custom One ", "capabilities": {
                "optionDescriptors": [
                    { "id": "reasoningEffort", "label": "Reasoning", "type": "select",
                      "options": [{ "id": "low", "label": "Low", "isDefault": true }],
                      "currentValue": "low" }
                ]
            } },
            { "slug": "   " },
            { "slug": "custom-two" },
            "not-a-slug-ignored-after-dedup"
        ])));
        assert_eq!(entries.len(), 4);
        assert_eq!(entries[0].slug, "plain-slug");
        assert_eq!(entries[0].name, "plain-slug");
        assert_eq!(entries[1].slug, "custom-one");
        assert_eq!(entries[1].name, "Custom One");
        assert!(entries[1].capabilities.is_some());

        assert_eq!(
            to_custom_model_setting(&entries[0]),
            serde_json::json!("plain-slug")
        );
        let with_name = to_custom_model_setting(&entries[1]);
        assert_eq!(with_name["slug"], "custom-one");
        assert_eq!(with_name["name"], "Custom One");
        assert!(with_name["capabilities"]["optionDescriptors"].is_array());
        // round trip saved form
        let round_trip = read_custom_model_entries(Some(&serde_json::json!([with_name])));
        assert_eq!(round_trip, vec![entries[1].clone()]);
    }

    #[test]
    fn instance_custom_models_round_trip_and_ignore_antigravity() {
        let mut instance = ProviderInstanceConfig::new("codex");
        instance.config = Some(serde_json::json!({ "enabled": true, "customModels": ["m1"] }));
        let entries = read_instance_custom_models(&instance);
        assert_eq!(entries.len(), 1);
        let next = with_custom_models(instance.clone(), &entries);
        let config = next.config.as_ref().unwrap();
        assert_eq!(config["enabled"], true);
        assert_eq!(config["customModels"], serde_json::json!(["m1"]));

        let cleared = with_custom_models(instance, &[]);
        assert_eq!(
            cleared.config.as_ref().unwrap()["customModels"],
            serde_json::json!([])
        );

        let mut ag = ProviderInstanceConfig::new("antigravity");
        ag.config = Some(serde_json::json!({ "customModels": ["x"] }));
        assert!(read_instance_custom_models(&ag).is_empty());
    }

    #[test]
    fn draft_from_definition_omits_redundant_name_and_skips_prompt_injected_choices() {
        let definition = CustomModelDefinition {
            slug: "my-model".into(),
            name: "My Model".into(),
            capabilities: Some(ModelCapabilities {
                option_descriptors: vec![ProviderOptionDescriptor {
                    id: "reasoningEffort".into(),
                    label: "Reasoning".into(),
                    descriptor_type: "select".into(),
                    options: vec![
                        ProviderOptionChoice {
                            id: "low".into(),
                            label: "Low".into(),
                            ..Default::default()
                        },
                        ProviderOptionChoice {
                            id: "prompt-only".into(),
                            label: "Prompt".into(),
                            ..Default::default()
                        },
                    ],
                    prompt_injected_values: Some(vec!["prompt-only".into()]),
                    current_value: Some(Value::String("low".into())),
                    ..Default::default()
                }],
                option_profile_id: None,
            }),
        };
        let draft = custom_model_draft_from_definition(&definition);
        assert_eq!(draft.slug, "my-model");
        assert_eq!(draft.name, "My Model");
        assert_eq!(draft.descriptors.len(), 1);
        assert_eq!(draft.descriptors[0].choices.len(), 1);
        assert!(draft.descriptors[0].choices[0].is_default);

        let same_name = CustomModelDefinition {
            name: "my-model".into(),
            ..definition.clone()
        };
        assert_eq!(custom_model_draft_from_definition(&same_name).name, "");
    }

    #[test]
    fn draft_validation_reports_structured_problems() {
        let mut draft = empty_custom_model_draft();
        let preset = &option_presets(Some("codex"))[0];
        let (next, key) = with_new_option(&draft, Some(preset));
        draft = next;
        assert_eq!(validate_custom_model_draft(&draft), None);

        let mut missing_label = draft.clone();
        missing_label.descriptors[0].label.clear();
        assert_eq!(
            validate_custom_model_draft(&missing_label).as_deref(),
            Some("Option 1 needs a label.")
        );

        let mut duplicate_id = draft.clone();
        duplicate_id.descriptors.push(EditorDescriptor {
            key: "k99".into(),
            kind: "boolean".into(),
            id: "reasoningEffort".into(),
            label: "Dup".into(),
            choices: vec![],
            current_boolean_value: None,
            description: None,
        });
        assert_eq!(
            validate_custom_model_draft(&duplicate_id).as_deref(),
            Some("Option 2: id \"reasoningEffort\" is used twice.")
        );

        let mut no_choices = draft.clone();
        no_choices.descriptors[0].choices.clear();
        assert_eq!(
            validate_custom_model_draft(&no_choices).as_deref(),
            Some("Option 1 needs at least one choice.")
        );

        let mut dup_choice = draft.clone();
        dup_choice.descriptors[0].choices[1].id = "low".into();
        assert_eq!(
            validate_custom_model_draft(&dup_choice).as_deref(),
            Some("Option 1: choice \"low\" is used twice.")
        );

        let empty_id = with_new_option(&draft, None).0;
        assert_eq!(
            validate_custom_model_draft(&empty_id).as_deref(),
            Some("Option 2 needs an id.")
        );

        let _ = key;
    }

    #[test]
    fn definition_from_draft_round_trips_capabilities() {
        let preset = &option_presets(Some("codex"))[0];
        let (mut draft, _) = with_new_option(&empty_custom_model_draft(), Some(preset));
        draft.slug = " my-model ".into();
        draft.name = " My Model ".into();
        let definition = custom_model_definition_from_draft(&draft);
        assert_eq!(definition.slug, "my-model");
        assert_eq!(definition.name, "My Model");
        let capabilities = definition.capabilities.as_ref().unwrap();
        let descriptor = &capabilities.option_descriptors[0];
        assert_eq!(descriptor.id, "reasoningEffort");
        assert_eq!(
            descriptor.current_value,
            Some(Value::String("medium".into()))
        );
        assert_eq!(descriptor.options.len(), 4);

        let round_trip = custom_model_draft_from_definition(&definition);
        assert_eq!(round_trip.name, "My Model");
        assert_eq!(round_trip.descriptors[0].choices.len(), 4);
        assert!(
            round_trip.descriptors[0]
                .choices
                .iter()
                .any(|choice| choice.id == "medium" && choice.is_default)
        );

        let no_name = custom_model_definition_from_draft(&CustomModelDraft {
            slug: "slug".into(),
            ..Default::default()
        });
        assert_eq!(no_name.name, "slug");
        assert!(no_name.capabilities.is_none());
    }

    #[test]
    fn option_editing_helpers_keep_keys_stable_and_only_one_default() {
        let preset = &option_presets(Some("codex"))[0];
        let (draft, key) = with_new_option(&empty_custom_model_draft(), Some(preset));
        let edited = with_option(&draft, &key, |descriptor| {
            descriptor.id = "x".into();
            descriptor.label = "X".into();
        });
        assert_eq!(edited.descriptors[0].id, "x");
        assert_eq!(edited.descriptors[0].key, key);

        let choice_key = edited.descriptors[0].choices[0].key.clone();
        let changed = with_editor_choice(&edited, &key, &choice_key, true, |choice| {
            choice.label = "Low!".into();
        });
        let defaults: Vec<_> = changed.descriptors[0]
            .choices
            .iter()
            .filter(|choice| choice.is_default)
            .map(|choice| choice.id.as_str())
            .collect();
        assert_eq!(defaults, ["low"]);

        let swapped =
            with_option_preset(&edited, &key, Some(&option_presets(Some("claudeAgent"))[1]));
        assert_eq!(swapped.descriptors[0].kind, "boolean");
        assert!(swapped.descriptors[0].choices.is_empty());

        let cleared = with_option_preset(&edited, &key, None);
        assert_eq!(cleared.descriptors[0].id, "");

        let removed = without_option(&edited, &key);
        assert!(removed.descriptors.is_empty());

        // 追加第二个选项时生成新 key
        let (second, second_key) = with_new_option(&edited, None);
        assert_eq!(second.descriptors.len(), 2);
        assert_ne!(second_key, key);
    }

    #[test]
    fn copying_options_filters_claude_context_window_and_sources_only_with_options() {
        let capabilities = ModelCapabilities {
            option_descriptors: vec![
                ProviderOptionDescriptor {
                    id: "contextWindow".into(),
                    label: "Context".into(),
                    descriptor_type: "select".into(),
                    ..Default::default()
                },
                ProviderOptionDescriptor {
                    id: "effort".into(),
                    label: "Reasoning".into(),
                    descriptor_type: "select".into(),
                    options: vec![ProviderOptionChoice {
                        id: "high".into(),
                        label: "High".into(),
                        ..Default::default()
                    }],
                    ..Default::default()
                },
            ],
            option_profile_id: None,
        };
        let model = built_in("claude-sonnet", Some(capabilities));
        let draft = with_copied_options(&empty_custom_model_draft(), &model, Some("claudeAgent"));
        assert_eq!(draft.descriptors.len(), 1);
        assert_eq!(draft.descriptors[0].id, "effort");

        let all_models = vec![
            model.clone(),
            built_in("no-caps", None),
            ServerProviderModel {
                slug: "custom".into(),
                is_custom: true,
                capabilities: model.capabilities.clone(),
                ..Default::default()
            },
        ];
        let sources = option_sources(&all_models);
        assert_eq!(sources.len(), 1);
        assert_eq!(sources[0].slug, "claude-sonnet");
    }

    #[test]
    fn slug_problem_checks_builtin_length_and_duplicate() {
        let models = vec![built_in("builtin", None)];
        let custom = vec![CustomModelDefinition {
            slug: "saved".into(),
            name: "saved".into(),
            capabilities: None,
        }];
        assert!(custom_model_slug_problem(" ", &models, &custom).is_some());
        assert_eq!(
            custom_model_slug_problem("builtin", &models, &custom).as_deref(),
            Some("That model is already built in.")
        );
        assert_eq!(
            custom_model_slug_problem("saved", &models, &custom).as_deref(),
            Some("That custom model is already saved.")
        );
        assert!(custom_model_slug_problem(&"x".repeat(257), &models, &custom).is_some());
        assert!(custom_model_slug_problem("fresh", &models, &custom).is_none());
    }

    #[test]
    fn settle_handles_add_edit_lost_reply_and_retry() {
        let models = vec![built_in("builtin", None)];
        let mut draft = empty_custom_model_draft();
        draft.slug = "my-model".into();

        match settle_custom_model(true, &draft, &models, &[], None) {
            SettledCustomModel::Write {
                sent,
                custom_models,
                ..
            } => {
                assert_eq!(sent.name, "my-model");
                assert_eq!(custom_models.len(), 1);

                // 回复丢失但已到达：same form -> Saved
                assert_eq!(
                    settle_custom_model(true, &draft, &models, &custom_models, Some(&sent)),
                    SettledCustomModel::Saved
                );

                // 再次修改后走 edit 分支
                draft.name = "Renamed".into();
                match settle_custom_model(true, &draft, &models, &custom_models, Some(&sent)) {
                    SettledCustomModel::Write {
                        sent,
                        custom_models,
                    } => {
                        assert_eq!(sent.name, "Renamed");
                        assert_eq!(custom_models.len(), 1);
                    }
                    other => panic!("unexpected {other:?}"),
                }
            }
            other => panic!("unexpected {other:?}"),
        }

        // 已保存模型编辑时不存在 -> Form problem
        let edit_draft = CustomModelDraft {
            slug: "missing".into(),
            ..Default::default()
        };
        assert_eq!(
            settle_custom_model(false, &edit_draft, &models, &[], None),
            SettledCustomModel::Problem {
                field: CustomModelProblemField::Form,
                text: "This custom model no longer exists.".into(),
            }
        );

        // 新增重复 slug -> Slug problem
        let dup = CustomModelDraft {
            slug: "builtin".into(),
            ..Default::default()
        };
        assert_eq!(
            settle_custom_model(true, &dup, &models, &[], None),
            SettledCustomModel::Problem {
                field: CustomModelProblemField::Slug,
                text: "That model is already built in.".into(),
            }
        );
    }

    #[test]
    fn draft_changed_detects_unfinished_option_edits() {
        let mut draft = empty_custom_model_draft();
        assert!(!custom_model_draft_changed(true, &draft, None));
        draft.slug = "x".into();
        assert!(custom_model_draft_changed(true, &draft, None));

        let definition = CustomModelDefinition {
            slug: "x".into(),
            name: "x".into(),
            capabilities: None,
        };
        let original = custom_model_draft_from_definition(&definition);
        assert!(!custom_model_draft_changed(
            false,
            &original,
            Some(&definition)
        ));
        let (edited, _) = with_new_option(&original, None);
        assert!(custom_model_draft_changed(
            false,
            &edited,
            Some(&definition)
        ));
    }
}
