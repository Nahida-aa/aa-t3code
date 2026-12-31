//! Settings → Chat → Screen reader（对齐上游 `subsection("screen-reader")`）。

use rune::{El, Tx};
use rune_kit::Select;

use crate::app::{AppState, persist_ui};
use crate::settings::{SettingsSection, settings_row_with_reset};
use crate::theme::{self, Palette};
use t3_shared::chat_settings::SCREEN_READER_ANNOUNCEMENTS_OPTIONS;

use super::{chat_select, composer::switch_control, defaults};

pub(super) fn select(s: &AppState) -> Select {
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

fn toggle_window_title(s: &mut AppState) {
    s.chat_prefs.screen_reader_window_title = !s.chat_prefs.screen_reader_window_title;
}

pub(super) fn section(s: &AppState, p: Palette) -> El {
    let k = theme::kit(&p);
    let chat = &s.chat_prefs;
    let default = defaults();
    SettingsSection::new("settings-chat-screen-reader-section", "Screen reader")
        .rows(vec![
            settings_row_with_reset(
                "settings-chat-screen-reader-announcements",
                "Screen reader announcements",
                "What a screen reader hears from the open thread: a turn starting, needing you, and ending. Status and messages adds what the agent writes before its last message. Everything adds each step.",
                select(s).build_trigger(&k),
                chat.screen_reader_announcements == default.screen_reader_announcements,
                "Reset screen reader announcements to default",
                p,
                move |s: &mut AppState, _: &mut Tx| {
                    s.chat_prefs.screen_reader_announcements =
                        default.screen_reader_announcements.clone();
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
                    toggle_window_title,
                ),
                chat.screen_reader_window_title == default.screen_reader_window_title,
                "Reset screen reader window title to default",
                p,
                move |s: &mut AppState, _: &mut Tx| {
                    s.chat_prefs.screen_reader_window_title = default.screen_reader_window_title;
                    persist_ui(s);
                },
            ),
        ])
        .build(&k)
}
