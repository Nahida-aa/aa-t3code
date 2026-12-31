//! Settings → Chat → Activity（对齐上游 `ToolCallVisibilityRow`）。

use rune::{El, Tx};
use rune_kit::Select;

use crate::app::{AppState, persist_ui};
use crate::settings::{SettingsSection, settings_row_with_reset};
use crate::theme::{self, Palette};
use t3_shared::chat_settings::TOOL_CALL_VISIBILITY_OPTIONS;

use super::{chat_select, defaults};

pub(super) fn select(s: &AppState) -> Select {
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

pub(super) fn section(s: &AppState, p: Palette) -> El {
    let k = theme::kit(&p);
    let chat = &s.chat_prefs;
    let default = defaults();
    SettingsSection::new("settings-chat-activity-section", "Activity")
        .rows(vec![settings_row_with_reset(
            "settings-chat-tool-call-visibility",
            "Tool calls in chat",
            "Hide the commands, edits, and searches agents run. Hide successful keeps failures. Zen shows only final answers. Approvals, questions, and errors always show.",
            select(s).build_trigger(&k),
            chat.tool_call_visibility == default.tool_call_visibility,
            "Reset tool calls in chat to default",
            p,
            move |s: &mut AppState, _: &mut Tx| {
                s.chat_prefs.tool_call_visibility = default.tool_call_visibility.clone();
                persist_ui(s);
            },
        )])
        .build(&k)
}
