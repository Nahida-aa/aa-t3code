//! Settings → Chat → Subagents and side chats（对齐上游 `SettingsSection id="side-threads"`）。

use rune::{El, Tx};
use rune_kit::Select;

use crate::app::{AppState, persist_ui};
use crate::settings::{SettingsSection, settings_row_with_reset};
use crate::theme::{self, Palette};
use t3_shared::chat_settings::{
    SIDE_THREAD_OPEN_TARGET_OPTIONS, side_thread_open_target_description,
};

use super::{chat_select, composer, defaults};

pub(super) fn select(s: &AppState) -> Select {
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

pub(super) fn section(s: &AppState, p: Palette) -> El {
    let k = theme::kit(&p);
    let chat = &s.chat_prefs;
    let default = defaults();
    SettingsSection::new(
        "settings-chat-side-threads-section",
        "Subagents and side chats",
    )
    .rows(vec![settings_row_with_reset(
        "settings-chat-side-thread-open-target",
        "Open subagents and side chats in",
        &side_thread_open_target_description(
            &chat.side_thread_open_target,
            composer::modifier_label(),
        ),
        select(s).build_trigger(&k),
        chat.side_thread_open_target == default.side_thread_open_target,
        "Reset where subagents and side chats open to default",
        p,
        move |s: &mut AppState, _: &mut Tx| {
            s.chat_prefs.side_thread_open_target = default.side_thread_open_target.clone();
            persist_ui(s);
        },
    )])
    .build(&k)
}
