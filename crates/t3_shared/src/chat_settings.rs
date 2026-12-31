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
}
