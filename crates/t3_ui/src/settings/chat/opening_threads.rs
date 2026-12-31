//! Settings → Chat → Opening threads（对齐上游 `SettingsSection id="opening-threads"`）。

use rune::{El, Tx};

use crate::app::{AppState, persist_ui};
use crate::settings::{SettingsSection, settings_row_with_reset};
use crate::theme::{self, Palette};

use super::{composer::switch_control, defaults};

fn toggle(s: &mut AppState) {
    s.chat_prefs.open_threads_at_last_user_message =
        !s.chat_prefs.open_threads_at_last_user_message;
}

pub(super) fn section(s: &AppState, p: Palette) -> El {
    let k = theme::kit(&p);
    let chat = &s.chat_prefs;
    let default = defaults();
    SettingsSection::new("settings-chat-opening-threads-section", "Opening threads")
        .rows(vec![settings_row_with_reset(
            "settings-chat-open-threads-at-last-user-message",
            "Open threads at your last message",
            "Show your last message at the top with the reply below it, instead of jumping to the end.",
            switch_control(
                "settings-chat-open-threads-at-last-user-message-switch",
                "Open threads at your last message",
                chat.open_threads_at_last_user_message,
                p,
                toggle,
            ),
            chat.open_threads_at_last_user_message == default.open_threads_at_last_user_message,
            "Reset open threads at your last message to default",
            p,
            move |s: &mut AppState, _: &mut Tx| {
                s.chat_prefs.open_threads_at_last_user_message =
                    default.open_threads_at_last_user_message;
                persist_ui(s);
            },
        )])
        .build(&k)
}
