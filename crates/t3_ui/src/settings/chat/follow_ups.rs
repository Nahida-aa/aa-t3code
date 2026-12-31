//! Settings → Chat → Follow-ups（对齐上游 `SettingsSection id="follow-ups"`）。

use rune::{El, Tx};
use rune_kit::Select;

use crate::app::{AppState, persist_ui};
use crate::settings::{SettingsSection, settings_row_with_reset};
use crate::theme::{self, Palette};
use t3_shared::chat_settings::{FOLLOW_UP_BEHAVIOR_OPTIONS, follow_up_behavior_description};

use super::{chat_select, composer, defaults};

pub(super) fn select(s: &AppState) -> Select {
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

pub(super) fn section(s: &AppState, p: Palette) -> El {
    let k = theme::kit(&p);
    let chat = &s.chat_prefs;
    let default = defaults();
    SettingsSection::new("settings-chat-follow-ups-section", "Follow-ups")
        .rows(vec![settings_row_with_reset(
            "settings-chat-follow-up-behavior",
            "Follow-up behavior",
            &follow_up_behavior_description(&chat.send_shortcut, composer::modifier_label()),
            select(s).build_trigger(&k),
            chat.follow_up_behavior == default.follow_up_behavior,
            "Reset follow-up behavior to default",
            p,
            move |s: &mut AppState, _: &mut Tx| {
                s.chat_prefs.follow_up_behavior = default.follow_up_behavior.clone();
                persist_ui(s);
            },
        )])
        .build(&k)
}
