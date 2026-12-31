//! Settings → Chat（对齐上游
//! [SettingsPanels.tsx:1345](/home/aa/repos/ade_ls/learn_ls/t3code/apps/web/src/components/settings/SettingsPanels.tsx:1345)
//! 的 `ChatSettingsPanel`）。
//!
//! 这些字段属于上游 `ClientSettingsSchema`，客户端本地持久化在 `UiPrefs.chat`，
//! 不通过 `server.updateSettings` 写入 server。

pub(crate) mod composer;

use rune::{El, Tx, col};
use rune_kit::{Select, SelectAppearance, SelectOption, SelectState};

use crate::app::{AppState, persist_ui};
use crate::settings::{
    SETTINGS_PAGE_W, SettingsSection, settings_page_container, settings_row_with_reset,
};
use crate::theme::{self, Palette};
use t3_shared::chat_settings::{
    CHAT_SEARCH_TERMS, FILE_LINK_OPEN_TARGET_OPTIONS, FOLLOW_UP_BEHAVIOR_OPTIONS,
    SCREEN_READER_ANNOUNCEMENTS_OPTIONS, SIDE_THREAD_OPEN_TARGET_OPTIONS,
    TOOL_CALL_VISIBILITY_OPTIONS, follow_up_behavior_description,
    side_thread_open_target_description,
};
use t3_shared::prefs::ChatSettingsPrefs;

use composer::switch_control;

/// 上游 `DEFAULT_UNIFIED_SETTINGS` 的 Chat 字段（`ClientSettingsSchema` 默认值）。
/// 用 `'static` 引用以便重置按钮闭包捕获。
static DEFAULT_CHAT: std::sync::LazyLock<ChatSettingsPrefs> =
    std::sync::LazyLock::new(ChatSettingsPrefs::default);

/// 所有 Chat Select 的唯一构造器，避免每项重复一遍 `rune_kit::Select` 装配。
#[allow(clippy::too_many_arguments)]
fn chat_select(
    id: &'static str,
    label: &'static str,
    options: &'static [(&'static str, &'static str)],
    current: &str,
    width: f32,
    state: &SelectState,
    access: fn(&mut AppState) -> &mut SelectState,
    on_choose: fn(&mut AppState, &str, &mut Tx),
) -> Select {
    Select::options(
        id,
        options
            .iter()
            .map(|(value, text)| SelectOption::new(*value, *text)),
    )
    .current(Some(current))
    .label(label)
    .appearance(SelectAppearance::Field)
    .width(width)
    .open_state(state, access)
    .on_choose(on_choose)
}

fn follow_up_behavior_select(s: &AppState) -> Select {
    chat_select(
        "settings-chat-follow-up-behavior",
        "Follow-up behavior",
        FOLLOW_UP_BEHAVIOR_OPTIONS,
        &s.chat_prefs.follow_up_behavior,
        140.0,
        &s.chat_follow_up_behavior_select,
        |s| &mut s.chat_follow_up_behavior_select,
        |s, id, _| {
            if matches!(id, "queue" | "steer") {
                s.chat_prefs.follow_up_behavior = id.to_owned();
                persist_ui(s);
            }
        },
    )
}

fn side_thread_open_target_select(s: &AppState) -> Select {
    chat_select(
        "settings-chat-side-thread-open-target",
        "Open subagents and side chats in",
        SIDE_THREAD_OPEN_TARGET_OPTIONS,
        &s.chat_prefs.side_thread_open_target,
        150.0,
        &s.chat_side_thread_open_target_select,
        |s| &mut s.chat_side_thread_open_target_select,
        |s, id, _| {
            if matches!(id, "panel" | "main") {
                s.chat_prefs.side_thread_open_target = id.to_owned();
                persist_ui(s);
            }
        },
    )
}

fn file_link_open_target_select(s: &AppState) -> Select {
    chat_select(
        "settings-chat-file-link-open-target",
        "Open file links in",
        FILE_LINK_OPEN_TARGET_OPTIONS,
        &s.chat_prefs.file_link_open_target,
        150.0,
        &s.chat_file_link_open_target_select,
        |s| &mut s.chat_file_link_open_target_select,
        |s, id, _| {
            if matches!(id, "dialog" | "panel") {
                s.chat_prefs.file_link_open_target = id.to_owned();
                persist_ui(s);
            }
        },
    )
}

fn tool_call_visibility_select(s: &AppState) -> Select {
    chat_select(
        "settings-chat-tool-call-visibility",
        "Tool calls in chat",
        TOOL_CALL_VISIBILITY_OPTIONS,
        &s.chat_prefs.tool_call_visibility,
        160.0,
        &s.chat_tool_call_visibility_select,
        |s| &mut s.chat_tool_call_visibility_select,
        |s, id, _| {
            if TOOL_CALL_VISIBILITY_OPTIONS.iter().any(|(v, _)| *v == id) {
                s.chat_prefs.tool_call_visibility = id.to_owned();
                persist_ui(s);
            }
        },
    )
}

fn screen_reader_announcements_select(s: &AppState) -> Select {
    chat_select(
        "settings-chat-screen-reader-announcements",
        "Screen reader announcements",
        SCREEN_READER_ANNOUNCEMENTS_OPTIONS,
        &s.chat_prefs.screen_reader_announcements,
        180.0,
        &s.chat_screen_reader_announcements_select,
        |s| &mut s.chat_screen_reader_announcements_select,
        |s, id, _| {
            if SCREEN_READER_ANNOUNCEMENTS_OPTIONS
                .iter()
                .any(|(v, _)| *v == id)
            {
                s.chat_prefs.screen_reader_announcements = id.to_owned();
                persist_ui(s);
            }
        },
    )
}

fn toggle_open_threads_at_last_user_message(s: &mut AppState) {
    s.chat_prefs.open_threads_at_last_user_message =
        !s.chat_prefs.open_threads_at_last_user_message;
}
fn toggle_screen_reader_window_title(s: &mut AppState) {
    s.chat_prefs.screen_reader_window_title = !s.chat_prefs.screen_reader_window_title;
}

/// Chat Select 下拉列表统一挂到窗口根 layer（与 General → Display 同样的方式）。
pub(crate) fn chat_select_menu(s: &AppState, p: Palette, layer: &mut Vec<El>) {
    let k = theme::kit(&p);
    composer::send_shortcut_select(s).build_overlay(&k, layer);
    follow_up_behavior_select(s).build_overlay(&k, layer);
    side_thread_open_target_select(s).build_overlay(&k, layer);
    file_link_open_target_select(s).build_overlay(&k, layer);
    tool_call_visibility_select(s).build_overlay(&k, layer);
    screen_reader_announcements_select(s).build_overlay(&k, layer);
}

pub(crate) fn view(s: &AppState, p: Palette) -> El {
    let defaults = &*DEFAULT_CHAT;
    let chat = &s.chat_prefs;
    let modifier = composer::modifier_label();
    let k = theme::kit(&p);

    let follow_ups = SettingsSection::new("settings-chat-follow-ups-section", "Follow-ups")
        .rows(vec![settings_row_with_reset(
            "settings-chat-follow-up-behavior",
            "Follow-up behavior",
            &follow_up_behavior_description(&chat.send_shortcut, modifier),
            follow_up_behavior_select(s).build_trigger(&k),
            chat.follow_up_behavior == defaults.follow_up_behavior,
            "Reset follow-up behavior to default",
            p,
            move |s: &mut AppState, _: &mut Tx| {
                s.chat_prefs.follow_up_behavior = defaults.follow_up_behavior.clone();
                persist_ui(s);
            },
        )])
        .build(&k);

    let side_threads = SettingsSection::new(
        "settings-chat-side-threads-section",
        "Subagents and side chats",
    )
    .rows(vec![settings_row_with_reset(
        "settings-chat-side-thread-open-target",
        "Open subagents and side chats in",
        &side_thread_open_target_description(&chat.side_thread_open_target, modifier),
        side_thread_open_target_select(s).build_trigger(&k),
        chat.side_thread_open_target == defaults.side_thread_open_target,
        "Reset where subagents and side chats open to default",
        p,
        move |s: &mut AppState, _: &mut Tx| {
            s.chat_prefs.side_thread_open_target = defaults.side_thread_open_target.clone();
            persist_ui(s);
        },
    )])
    .build(&k);

    let file_links = SettingsSection::new("settings-chat-file-links-section", "File links")
        .rows(vec![settings_row_with_reset(
            "settings-chat-file-link-open-target",
            "Open file links in",
            "Where a click on a file in the chat opens it. The dialog leaves the side panel as it is.",
            file_link_open_target_select(s).build_trigger(&k),
            chat.file_link_open_target == defaults.file_link_open_target,
            "Reset where file links open to default",
            p,
            move |s: &mut AppState, _: &mut Tx| {
                s.chat_prefs.file_link_open_target = defaults.file_link_open_target.clone();
                persist_ui(s);
            },
        )])
        .build(&k);

    let opening_threads = SettingsSection::new(
        "settings-chat-opening-threads-section",
        "Opening threads",
    )
    .rows(vec![settings_row_with_reset(
        "settings-chat-open-threads-at-last-user-message",
        "Open threads at your last message",
        "Show your last message at the top with the reply below it, instead of jumping to the end.",
        switch_control(
            "settings-chat-open-threads-at-last-user-message-switch",
            "Open threads at your last message",
            chat.open_threads_at_last_user_message,
            p,
            toggle_open_threads_at_last_user_message,
        ),
        chat.open_threads_at_last_user_message == defaults.open_threads_at_last_user_message,
        "Reset open threads at your last message to default",
        p,
        move |s: &mut AppState, _: &mut Tx| {
            s.chat_prefs.open_threads_at_last_user_message =
                defaults.open_threads_at_last_user_message;
            persist_ui(s);
        },
    )])
    .build(&k);

    let activity = SettingsSection::new("settings-chat-activity-section", "Activity")
        .rows(vec![settings_row_with_reset(
            "settings-chat-tool-call-visibility",
            "Tool calls in chat",
            "Hide the commands, edits, and searches agents run. Hide successful keeps failures. Zen shows only final answers. Approvals, questions, and errors always show.",
            tool_call_visibility_select(s).build_trigger(&k),
            chat.tool_call_visibility == defaults.tool_call_visibility,
            "Reset tool calls in chat to default",
            p,
            move |s: &mut AppState, _: &mut Tx| {
                s.chat_prefs.tool_call_visibility = defaults.tool_call_visibility.clone();
                persist_ui(s);
            },
        )])
        .build(&k);

    let screen_reader = SettingsSection::new("settings-chat-screen-reader-section", "Screen reader")
        .rows(vec![
            settings_row_with_reset(
                "settings-chat-screen-reader-announcements",
                "Screen reader announcements",
                "What a screen reader hears from the open thread: a turn starting, needing you, and ending. Status and messages adds what the agent writes before its last message. Everything adds each step.",
                screen_reader_announcements_select(s).build_trigger(&k),
                chat.screen_reader_announcements == defaults.screen_reader_announcements,
                "Reset screen reader announcements to default",
                p,
                move |s: &mut AppState, _: &mut Tx| {
                    s.chat_prefs.screen_reader_announcements =
                        defaults.screen_reader_announcements.clone();
                    persist_ui(s);
                },
            ),
            settings_row_with_reset(
                "settings-chat-screen-reader-window-title",
                "Screen reader window title",
                "Start the window title with the thread's status, like Needs approval, and its name, so screen readers read them first when you switch apps. Taskbars, shared screens, and time trackers see it too.",
                switch_control(
                    "settings-chat-screen-reader-window-title-switch",
                    "Screen reader window title",
                    chat.screen_reader_window_title,
                    p,
                    toggle_screen_reader_window_title,
                ),
                chat.screen_reader_window_title == defaults.screen_reader_window_title,
                "Reset screen reader window title to default",
                p,
                move |s: &mut AppState, _: &mut Tx| {
                    s.chat_prefs.screen_reader_window_title =
                        defaults.screen_reader_window_title;
                    persist_ui(s);
                },
            ),
        ])
        .build(&k);

    settings_page_container(
        "settings-chat-page",
        col()
            .key("settings-chat-page")
            .w(SETTINGS_PAGE_W)
            .gap(32.0)
            .child(composer::section(s, defaults, p))
            .child(follow_ups)
            .child(side_threads)
            .child(file_links)
            .child(opening_threads)
            .child(activity)
            .child(screen_reader),
    )
}

/// 对齐 `settingsSearch.ts` 的 Chat 设置项搜索词，供设置导航过滤使用。
pub(crate) const SEARCH_TERMS: &str = CHAT_SEARCH_TERMS;
