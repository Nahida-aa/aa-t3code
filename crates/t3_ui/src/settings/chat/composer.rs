//! Settings → Chat → Composer（对齐上游 `ChatSettingsPanel` 的 `subsection("composer")`）。

use rune::{El, Tx};
use rune_kit::{ControlSize, Select, SelectAppearance, SelectOption, Switch};

use crate::app::{AppState, persist_ui};
use crate::settings::{SettingsSection, folded_settings_section, settings_row_with_reset};
use crate::theme::{self, Palette};
use t3_shared::chat_settings::send_shortcut_options;
use t3_shared::prefs::ChatSettingsPrefs;

pub(super) fn modifier_label() -> &'static str {
    if cfg!(target_os = "macos") {
        "⌘"
    } else {
        "Ctrl"
    }
}

pub(super) fn send_shortcut_select(s: &AppState) -> Select {
    let options = send_shortcut_options(modifier_label());
    Select::options(
        "settings-chat-send-shortcut",
        options
            .iter()
            .map(|(id, label)| SelectOption::new(*id, label.clone())),
    )
    .current(Some(s.chat_prefs.send_shortcut.as_str()))
    .label("Send shortcut")
    .appearance(SelectAppearance::Field)
    .width(220.0)
    .open_state(&s.chat_send_shortcut_select, |s: &mut AppState| {
        &mut s.chat_send_shortcut_select
    })
    .on_choose(|s: &mut AppState, id: &str, _: &mut Tx| {
        if matches!(id, "enter" | "mod-enter-multiline" | "mod-enter") {
            s.chat_prefs.send_shortcut = id.to_owned();
            persist_ui(s);
        }
    })
}

pub(super) fn switch_control(
    key: &'static str,
    label: &'static str,
    checked: bool,
    p: Palette,
    apply: fn(&mut AppState),
) -> El {
    Switch::new(checked)
        .key(key)
        .label(label)
        .hide_label()
        .control_size(ControlSize::Small)
        .on_toggle_tx(move |s: &mut AppState, _: &mut Tx| {
            apply(s);
            persist_ui(s);
        })
        .build(&theme::kit(&p))
}

fn toggle_composer_rich_text(s: &mut AppState) {
    s.chat_prefs.composer_rich_text_enabled = !s.chat_prefs.composer_rich_text_enabled;
}
fn toggle_resize_image_attachments(s: &mut AppState) {
    s.chat_prefs.resize_image_attachments = !s.chat_prefs.resize_image_attachments;
}
fn toggle_show_skills_in_slash_menu(s: &mut AppState) {
    s.chat_prefs.show_skills_in_slash_menu = !s.chat_prefs.show_skills_in_slash_menu;
}

pub(super) fn section(s: &AppState, defaults: &'static ChatSettingsPrefs, p: Palette) -> El {
    let chat = &s.chat_prefs;
    let rows = vec![
        settings_row_with_reset(
            "settings-chat-composer-rich-text",
            "Rich text composer",
            "Show formatted Markdown as you type.",
            switch_control(
                "settings-chat-composer-rich-text-switch",
                "Rich text composer",
                chat.composer_rich_text_enabled,
                p,
                toggle_composer_rich_text,
            ),
            chat.composer_rich_text_enabled == defaults.composer_rich_text_enabled,
            "Reset rich text composer to default",
            p,
            move |s: &mut AppState, _: &mut Tx| {
                s.chat_prefs.composer_rich_text_enabled = defaults.composer_rich_text_enabled;
                persist_ui(s);
            },
        ),
        settings_row_with_reset(
            "settings-chat-send-shortcut",
            "Send shortcut",
            "Choose when Enter sends a prompt or inserts a new line",
            send_shortcut_select(s).build_trigger(&theme::kit(&p)),
            chat.send_shortcut == defaults.send_shortcut,
            "Reset send shortcut to default",
            p,
            move |s: &mut AppState, _: &mut Tx| {
                s.chat_prefs.send_shortcut = defaults.send_shortcut.clone();
                persist_ui(s);
            },
        ),
        settings_row_with_reset(
            "settings-chat-resize-image-attachments",
            "Resize image attachments",
            "Scale attached images to at most 2000px on the longest edge. Turn off to keep original dimensions up to 10 MB; some providers reject oversized images in long threads. Saved on this device.",
            switch_control(
                "settings-chat-resize-image-attachments-switch",
                "Resize image attachments",
                chat.resize_image_attachments,
                p,
                toggle_resize_image_attachments,
            ),
            chat.resize_image_attachments == defaults.resize_image_attachments,
            "Reset image attachment resizing to default",
            p,
            move |s: &mut AppState, _: &mut Tx| {
                s.chat_prefs.resize_image_attachments = defaults.resize_image_attachments;
                persist_ui(s);
            },
        ),
    ];

    // 上游 `AdvancedSettings targetIds=[setting("skills-in-slash-menu").id]`：默认折叠。
    let advanced_body = if s.chat_advanced_open {
        Some(settings_row_with_reset(
            "settings-chat-skills-in-slash-menu",
            "Show skills in slash menu",
            "Also include skills in the / command menu. Skills always appear when you type $.",
            switch_control(
                "settings-chat-skills-in-slash-menu-switch",
                "Show skills in slash menu",
                chat.show_skills_in_slash_menu,
                p,
                toggle_show_skills_in_slash_menu,
            ),
            chat.show_skills_in_slash_menu == defaults.show_skills_in_slash_menu,
            "Reset skills in slash menu to default",
            p,
            move |s: &mut AppState, _: &mut Tx| {
                s.chat_prefs.show_skills_in_slash_menu = defaults.show_skills_in_slash_menu;
                persist_ui(s);
            },
        ))
    } else {
        None
    };
    let advanced = folded_settings_section(
        "settings-chat-composer-advanced",
        "Advanced",
        if chat.show_skills_in_slash_menu == defaults.show_skills_in_slash_menu {
            ""
        } else {
            "Show skills in slash menu"
        },
        p,
        |s: &mut AppState, _: &mut Tx| {
            s.chat_advanced_open = !s.chat_advanced_open;
        },
        None,
        advanced_body,
    );

    // 上游 AdvancedSettings 位于 SettingsSection 下方独立渲染（不在 SettingsGroup 内）。
    let main = SettingsSection::new("settings-chat-composer-section", "Composer")
        .rows(rows)
        .build(&theme::kit(&p));
    rune::col()
        .key("settings-chat-composer-part")
        .w_full()
        .gap(10.0)
        .child(main)
        .child(advanced)
}
