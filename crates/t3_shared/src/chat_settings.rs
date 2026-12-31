//! Settings → Chat 的纯文案与选项逻辑（对齐上游
//! `apps/web/src/components/settings/SettingsPanels.tsx:1345` 的 `ChatSettingsPanel`）。
//!
//! 不依赖 Rune 或平台 API；`modifier_label` 由宿主按平台传入（`⌘` / `Ctrl`）。

/// 上游 `sendShortcutOptions` 的三项 id 与已格式化 label。
pub fn send_shortcut_options(modifier_label: &str) -> [(&'static str, String); 3] {
    [
        ("enter", "Enter".to_owned()),
        (
            "mod-enter-multiline",
            format!("{modifier_label} + Enter for multiline prompts"),
        ),
        ("mod-enter", format!("{modifier_label} + Enter always")),
    ]
}

/// 上游 `Follow-up behavior` 的说明文案，随 `sendShortcut` 变化。
pub fn follow_up_behavior_description(send_shortcut: &str, modifier_label: &str) -> String {
    let prefix = "Queue follow-ups while the agent runs or steer the current run.";
    match send_shortcut {
        "mod-enter-multiline" => format!(
            "{prefix} Press {modifier_label} + Enter for single-line prompts or {modifier_label} + Shift + Enter for multiline prompts to do the opposite for one message."
        ),
        "mod-enter" => format!(
            "{prefix} Press {modifier_label} + Shift + Enter to do the opposite for one message."
        ),
        _ => format!("{prefix} Press {modifier_label} + Enter to do the opposite for one message."),
    }
}

/// 上游 `Open subagents and side chats in` 的说明文案，随当前值变化。
pub fn side_thread_open_target_description(value: &str, modifier_label: &str) -> String {
    let prefix =
        "Where a click opens a subagent, a side chat, or a thread on a linked environment.";
    match value {
        "main" => format!(
            "{prefix} {modifier_label}-click or middle-click opens it in the side panel instead."
        ),
        _ => format!(
            "{prefix} {modifier_label}-click or middle-click opens it in the main view instead."
        ),
    }
}

/// 上游 `ToolCallVisibility.literals` 顺序与 label。
pub const TOOL_CALL_VISIBILITY_OPTIONS: &[(&str, &str)] = &[
    ("showAll", "Show all"),
    ("hideSuccessful", "Hide successful"),
    ("hideAll", "Hide all"),
    ("zen", "Zen"),
];

/// 上游 `ScreenReaderAnnouncements.literals` 顺序与 label。
pub const SCREEN_READER_ANNOUNCEMENTS_OPTIONS: &[(&str, &str)] = &[
    ("status", "Status only"),
    ("messages", "Status and messages"),
    ("everything", "Everything"),
];

pub const FOLLOW_UP_BEHAVIOR_OPTIONS: &[(&str, &str)] = &[("queue", "Queue"), ("steer", "Steer")];
pub const SIDE_THREAD_OPEN_TARGET_OPTIONS: &[(&str, &str)] =
    &[("panel", "Side panel"), ("main", "Main view")];
pub const FILE_LINK_OPEN_TARGET_OPTIONS: &[(&str, &str)] =
    &[("dialog", "Dialog"), ("panel", "Side panel")];

/// 上游 `composerRequiresModifier`：Enter 单独是否不发送。
///
/// - `mod-enter`：任何输入都需要修饰键 + Enter；
/// - `mod-enter-multiline`：仅当草稿含换行时需要修饰键 + Enter。
pub fn composer_requires_modifier(send_shortcut: &str, prompt: &str) -> bool {
    send_shortcut == "mod-enter"
        || (send_shortcut == "mod-enter-multiline" && prompt.contains(['\r', '\n']))
}

/// 一次 Enter 按键是否应发送（对齐上游 `composerSubmissionIntentForKey` 的 foreground/alternate）。
///
/// 返回 `None` 表示仅换行；`Some(alternate)` 表示这次发送要用与默认相反的
/// `followUpBehavior`（`⌘/Ctrl + Enter`）。
pub fn enter_submission_intent(
    send_shortcut: &str,
    prompt: &str,
    modifier: bool,
    shift_or_alt: bool,
) -> Option<bool> {
    if shift_or_alt {
        return None;
    }
    if modifier {
        return Some(true);
    }
    if composer_requires_modifier(send_shortcut, prompt) {
        None
    } else {
        Some(false)
    }
}

/// 上游 `resolveComposerDispatchMode`：运行时默认 queue / steer，修饰键取反。
/// 非运行态一律返回 `auto`（即 `start_immediately`）。
pub fn resolve_composer_dispatch_mode(
    running: bool,
    can_steer: bool,
    follow_up_behavior: &str,
    alternate_modifier: bool,
) -> &'static str {
    if !running {
        return "auto";
    }
    if !can_steer {
        return "queue";
    }
    let default_action = if follow_up_behavior == "queue" {
        "queue"
    } else {
        "steer"
    };
    if alternate_modifier {
        if default_action == "queue" {
            "steer"
        } else {
            "queue"
        }
    } else {
        default_action
    }
}

/// 上游 `DEFAULT_COMPOSER_PLACEHOLDER`（`apps/web/src/composerPlaceholder.ts`）。
pub const DEFAULT_COMPOSER_PLACEHOLDER: &str = "Ask anything. @ files, $ skills, / commands";

/// 上游 `ComposerPrimaryActions.tsx` 的 `submitLabel`：运行态按当前跟进行为显示队列/引导。
pub fn submit_button_label(running: bool, follow_up_behavior: &str) -> &'static str {
    if !running {
        return "Submit message";
    }
    if follow_up_behavior == "queue" {
        "Queue message"
    } else {
        "Steer message"
    }
}

/// 从 `ServerConfig.settings.textGenerationModelSelection` 解析 Composer 模型选择器显示文案。
/// 上游该字段既可能是 `ModelSelection` 对象，也可能是裸模型字符串（`auto` 等）。
pub fn composer_model_label(settings: Option<&serde_json::Value>) -> String {
    let model = settings
        .and_then(|value| value.get("textGenerationModelSelection"))
        .and_then(|selection| {
            selection
                .as_str()
                .or_else(|| selection.get("model").and_then(serde_json::Value::as_str))
        })
        .unwrap_or("auto");
    if model.is_empty() || model == "auto" {
        // 对齐上游 `ProviderModelPicker.tsx:271-272` 的无选中模型文案（`Automatic`
        // 只是 providerSettingsForm 的空值占位，不是 Composer 触发器文案）。
        "Choose model".to_owned()
    } else {
        model.to_owned()
    }
}

/// 对齐上游 `resolveProjectDefaultProviderModelSelection` / `defaultModelSelection`：
/// 新线程默认模型优先取 server 设置的 `defaultModelSelection`，否则取第一个已启用、
/// 已安装且提供文本生成模型的 provider 的第一个模型。
pub fn composer_default_model_selection(
    settings: Option<&serde_json::Value>,
    snapshot: &t3_contracts::provider::ProviderSnapshot,
) -> Option<ComposerModelOption> {
    let default = settings
        .and_then(|value| value.get("defaultModelSelection"))
        .and_then(|selection| {
            Some((
                selection
                    .get("instanceId")
                    .and_then(serde_json::Value::as_str)?,
                selection.get("model").and_then(serde_json::Value::as_str)?,
            ))
        });
    let options = composer_model_options(snapshot);
    if let Some((instance_id, model)) = default {
        if let Some(option) = options
            .iter()
            .find(|option| option.instance_id == instance_id && option.model == model)
        {
            return Some(option.clone());
        }
        return Some(ComposerModelOption {
            instance_id: instance_id.to_owned(),
            model: model.to_owned(),
            label: model.to_owned(),
        });
    }
    for provider in &snapshot.providers {
        if !provider.enabled
            || !provider.installed
            || provider.status != "ready"
            || provider.supports_text_generation == Some(false)
        {
            continue;
        }
        if let Some(option) = options
            .iter()
            .find(|option| option.instance_id == provider.instance_id)
        {
            return Some(option.clone());
        }
    }
    None
}

/// Composer 模型选择器中的一项（`instanceId` + `model`）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ComposerModelOption {
    pub instance_id: String,
    pub model: String,
    pub label: String,
}

/// 从 `ProviderSnapshot` 派生可选择的文本生成模型（对齐上游 `ComposerModelPicker`
/// 的 `modelOptionsByInstance`），按 provider 顺序展开；不支持文本生成的 provider 跳过。
pub fn composer_model_options(
    snapshot: &t3_contracts::provider::ProviderSnapshot,
) -> Vec<ComposerModelOption> {
    let mut options = Vec::new();
    for provider in &snapshot.providers {
        if provider.supports_text_generation == Some(false) || provider.instance_id.is_empty() {
            continue;
        }
        for model in &provider.models {
            if model.slug.is_empty() {
                continue;
            }
            let label = if model.name.is_empty() {
                model.slug.clone()
            } else {
                model.name.clone()
            };
            options.push(ComposerModelOption {
                instance_id: provider.instance_id.clone(),
                model: model.slug.clone(),
                label,
            });
        }
    }
    options
}

/// 供 `settingsSearch.ts` 同步的 Chat 设置项 id / 标题 / 搜索词。
pub const CHAT_SEARCH_TERMS: &str = "chat composer rich text tiptap bold italic markdown styled wysiwyg send shortcut enter return command ctrl multiline prompt new line resize image attachments downscale scale 2000px original full resolution photo screenshot upload follow-up behavior follow-ups queue steer running turn default side-thread-open-target subagent side chat linked thread click right panel main view middle click file-link-open-target click file path chip preview dialog popup modal open threads at your last message tool-call-visibility hide tool calls commands edits searches work log activity quiet zen final answers only screen-reader-announcements status messages everything window title needs approval taskbars shared screens time trackers";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn send_shortcut_options_match_upstream_and_modifier() {
        assert_eq!(
            send_shortcut_options("⌘"),
            [
                ("enter", "Enter".to_owned()),
                (
                    "mod-enter-multiline",
                    "⌘ + Enter for multiline prompts".to_owned()
                ),
                ("mod-enter", "⌘ + Enter always".to_owned()),
            ]
        );
        assert_eq!(
            send_shortcut_options("Ctrl")[1].1,
            "Ctrl + Enter for multiline prompts"
        );
    }

    #[test]
    fn dynamic_descriptions_match_upstream_for_all_branches() {
        assert_eq!(
            follow_up_behavior_description("enter", "⌘"),
            "Queue follow-ups while the agent runs or steer the current run. Press ⌘ + Enter to do the opposite for one message."
        );
        assert_eq!(
            follow_up_behavior_description("mod-enter", "Ctrl"),
            "Queue follow-ups while the agent runs or steer the current run. Press Ctrl + Shift + Enter to do the opposite for one message."
        );
        assert_eq!(
            follow_up_behavior_description("mod-enter-multiline", "⌘"),
            "Queue follow-ups while the agent runs or steer the current run. Press ⌘ + Enter for single-line prompts or ⌘ + Shift + Enter for multiline prompts to do the opposite for one message."
        );
        assert_eq!(
            side_thread_open_target_description("panel", "⌘"),
            "Where a click opens a subagent, a side chat, or a thread on a linked environment. ⌘-click or middle-click opens it in the main view instead."
        );
        assert_eq!(
            side_thread_open_target_description("main", "Ctrl"),
            "Where a click opens a subagent, a side chat, or a thread on a linked environment. Ctrl-click or middle-click opens it in the side panel instead."
        );
    }

    #[test]
    fn option_lists_match_upstream_literals_order() {
        assert_eq!(
            TOOL_CALL_VISIBILITY_OPTIONS,
            &[
                ("showAll", "Show all"),
                ("hideSuccessful", "Hide successful"),
                ("hideAll", "Hide all"),
                ("zen", "Zen"),
            ]
        );
        assert_eq!(
            SCREEN_READER_ANNOUNCEMENTS_OPTIONS,
            &[
                ("status", "Status only"),
                ("messages", "Status and messages"),
                ("everything", "Everything"),
            ]
        );
    }

    #[test]
    fn composer_requires_modifier_matches_upstream() {
        assert!(!composer_requires_modifier("enter", "hello"));
        assert!(composer_requires_modifier("mod-enter", "hello"));
        assert!(!composer_requires_modifier("mod-enter-multiline", "hello"));
        assert!(composer_requires_modifier(
            "mod-enter-multiline",
            "line1\nline2"
        ));
        assert!(composer_requires_modifier(
            "mod-enter-multiline",
            "line1\rline2"
        ));
    }

    #[test]
    fn enter_submission_intent_respects_shortcut_and_modifier() {
        assert_eq!(
            enter_submission_intent("enter", "hi", false, false),
            Some(false)
        );
        assert_eq!(
            enter_submission_intent("enter", "hi", true, false),
            Some(true)
        );
        assert_eq!(enter_submission_intent("enter", "hi", false, true), None);
        assert_eq!(
            enter_submission_intent("mod-enter", "hi", false, false),
            None
        );
        assert_eq!(
            enter_submission_intent("mod-enter", "hi", true, false),
            Some(true)
        );
        assert_eq!(
            enter_submission_intent("mod-enter-multiline", "a\nb", false, false),
            None
        );
        assert_eq!(
            enter_submission_intent("mod-enter-multiline", "a\nb", true, false),
            Some(true)
        );
    }

    #[test]
    fn composer_dispatch_mode_flips_with_alternate_modifier() {
        assert_eq!(
            resolve_composer_dispatch_mode(false, true, "queue", false),
            "auto"
        );
        assert_eq!(
            resolve_composer_dispatch_mode(true, true, "queue", false),
            "queue"
        );
        assert_eq!(
            resolve_composer_dispatch_mode(true, true, "queue", true),
            "steer"
        );
        assert_eq!(
            resolve_composer_dispatch_mode(true, true, "steer", false),
            "steer"
        );
        assert_eq!(
            resolve_composer_dispatch_mode(true, true, "steer", true),
            "queue"
        );
        assert_eq!(
            resolve_composer_dispatch_mode(true, false, "steer", true),
            "queue"
        );
    }

    #[test]
    fn submit_button_label_matches_upstream_copy() {
        assert_eq!(submit_button_label(false, "steer"), "Submit message");
        assert_eq!(submit_button_label(false, "queue"), "Submit message");
        assert_eq!(submit_button_label(true, "steer"), "Steer message");
        assert_eq!(submit_button_label(true, "queue"), "Queue message");
    }

    #[test]
    fn composer_model_label_handles_selection_object_string_and_auto() {
        assert_eq!(composer_model_label(None), "Choose model");
        assert_eq!(
            composer_model_label(Some(&serde_json::json!({}))),
            "Choose model"
        );
        assert_eq!(
            composer_model_label(Some(&serde_json::json!({
                "textGenerationModelSelection": "auto"
            }))),
            "Choose model"
        );
        assert_eq!(
            composer_model_label(Some(&serde_json::json!({
                "textGenerationModelSelection": {
                    "instanceId": "pi",
                    "model": "aimock/mock"
                }
            }))),
            "aimock/mock"
        );
        assert_eq!(
            composer_model_label(Some(&serde_json::json!({
                "textGenerationModelSelection": "gpt-6-luna"
            }))),
            "gpt-6-luna"
        );
    }

    #[test]
    fn composer_model_options_skip_non_text_providers_and_empty_slugs() {
        use t3_contracts::provider::{ProviderSnapshot, ServerProvider, ServerProviderModel};
        let snapshot = ProviderSnapshot {
            providers: vec![
                ServerProvider {
                    instance_id: "pi".into(),
                    supports_text_generation: Some(true),
                    models: vec![
                        ServerProviderModel {
                            slug: "aimock/mock".into(),
                            name: "Mock model".into(),
                            ..Default::default()
                        },
                        ServerProviderModel::default(),
                    ],
                    ..Default::default()
                },
                ServerProvider {
                    instance_id: "tts".into(),
                    supports_text_generation: Some(false),
                    models: vec![ServerProviderModel {
                        slug: "voice".into(),
                        ..Default::default()
                    }],
                    ..Default::default()
                },
            ],
            instances: Default::default(),
        };
        assert_eq!(
            composer_model_options(&snapshot),
            vec![ComposerModelOption {
                instance_id: "pi".into(),
                model: "aimock/mock".into(),
                label: "Mock model".into(),
            }]
        );
    }
    #[test]
    fn composer_default_model_selection_prefers_settings_then_first_ready_provider() {
        use t3_contracts::provider::{ProviderSnapshot, ServerProvider, ServerProviderModel};
        let snapshot = ProviderSnapshot {
            providers: vec![
                ServerProvider {
                    instance_id: "off".into(),
                    enabled: false,
                    installed: true,
                    status: "ready".into(),
                    supports_text_generation: Some(true),
                    models: vec![ServerProviderModel {
                        slug: "off/model".into(),
                        ..Default::default()
                    }],
                    ..Default::default()
                },
                ServerProvider {
                    instance_id: "pi".into(),
                    enabled: true,
                    installed: true,
                    status: "ready".into(),
                    supports_text_generation: Some(true),
                    models: vec![ServerProviderModel {
                        slug: "aimock/mock".into(),
                        name: "Mock".into(),
                        ..Default::default()
                    }],
                    ..Default::default()
                },
            ],
            instances: Default::default(),
        };
        assert_eq!(
            composer_default_model_selection(None, &snapshot)
                .map(|option| (option.instance_id, option.model)),
            Some(("pi".into(), "aimock/mock".into()))
        );
        let settings = serde_json::json!({
            "defaultModelSelection": { "instanceId": "pi", "model": "aimock/mock" }
        });
        assert_eq!(
            composer_default_model_selection(Some(&settings), &snapshot).map(|option| option.label),
            Some("Mock".into())
        );
        let settings = serde_json::json!({
            "defaultModelSelection": { "instanceId": "codex", "model": "gpt-5.3-codex" }
        });
        assert_eq!(
            composer_default_model_selection(Some(&settings), &snapshot).map(|option| (
                option.instance_id,
                option.model,
                option.label
            )),
            Some((
                "codex".into(),
                "gpt-5.3-codex".into(),
                "gpt-5.3-codex".into()
            ))
        );
    }
}
