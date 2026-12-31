//! Settings → Chat → File links（对齐上游 `subsection("file-links")`）。

use rune::{El, Tx};
use rune_kit::Select;

use crate::app::{AppState, persist_ui};
use crate::settings::{SettingsSection, settings_row_with_reset};
use crate::theme::{self, Palette};
use t3_shared::chat_settings::FILE_LINK_OPEN_TARGET_OPTIONS;

use super::{chat_select, defaults};

pub(super) fn select(s: &AppState) -> Select {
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

pub(super) fn section(s: &AppState, p: Palette) -> El {
    let k = theme::kit(&p);
    let chat = &s.chat_prefs;
    let default = defaults();
    SettingsSection::new("settings-chat-file-links-section", "File links")
        .rows(vec![settings_row_with_reset(
            "settings-chat-file-link-open-target",
            "Open file links in",
            "Where a click on a file in the chat opens it. The dialog leaves the side panel as it is.",
            select(s).build_trigger(&k),
            chat.file_link_open_target == default.file_link_open_target,
            "Reset where file links open to default",
            p,
            move |s: &mut AppState, _: &mut Tx| {
                s.chat_prefs.file_link_open_target = default.file_link_open_target.clone();
                persist_ui(s);
            },
        )])
        .build(&k)
}
