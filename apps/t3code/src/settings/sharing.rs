//! Settings → Sharing & access：配对与远程访问设置。

use super::environments_page::env_action_button;
use super::info_label;
use super::{SETTINGS_PAGE_W, SettingsSection};
use rune::tok::type_;
use rune::{El, Tx, col, icon, row, text};

use aa_ui_rune::icons;
use t3_ui::settings::{
    selection_color, setting_row, settings_page_container, settings_row, settings_section,
};
use t3_ui::theme::{self, Palette};

use crate::app::AppState;

/// t3code `/settings/access`（`Sharing & access`）：`Clients` + `Settings` 两个
/// `SettingsSection`；访问授权与设备配对相关控制都在此页，而不是 Environments。
pub(crate) fn sharing_access_page(s: &AppState, p: Palette) -> El {
    let current_label = info_label(s);
    let clients_action = row()
        .key("access-create-link")
        .h(28.0)
        .px(10.0)
        .gap(6.0)
        .radius(6.0)
        .center()
        .hover(p.hover)
        .role("button")
        .label("Create link")
        .on_press(|s: &mut AppState, _: &mut Tx| {
            s.settings_section = SettingsSection::Environments;
            s.env_add_open = true;
        })
        .child(icon(&icons::PLUS, 14.0).color(p.fg))
        .child(
            text("Create link")
                .font(theme::ui_font(type_::LABEL, false))
                .color(p.fg)
                .selectable(true)
                .selection_color(selection_color(p)),
        );

    let page = col()
        .key("access-page")
        .w(SETTINGS_PAGE_W)
        .gap(32.0)
        .child(settings_section(
            "access-clients-section",
            "Clients",
            Some(clients_action),
            vec![
                setting_row(
                    "This client",
                    "Every device and browser that can connect, and when each environment last saw it.",
                    &current_label,
                    p,
                ),
                settings_row(
                    "access-connect-row",
                    "Pairing",
                    "Pair another environment or device to share access.",
                    None,
                    Some(env_action_button(
                        "access-pair-device",
                        "Pair device",
                        p,
                        |s: &mut AppState, _: &mut Tx| {
                            s.settings_section = SettingsSection::Environments;
                            s.env_add_open = true;
                        },
                    )),
                    p,
                ),
            ],
            p,
        ))
        .child(settings_section(
            "access-settings-section",
            "Settings",
            None,
            vec![
                setting_row(
                    "Require device approval",
                    "Devices that sign in to your T3 Connect account wait until someone already connected approves them.",
                    "Off",
                    p,
                ),
                setting_row(
                    "Preview tunnel",
                    "Lets other devices open an environment's local servers. Off: browser tabs stream from it instead.",
                    "Off",
                    p,
                ),
                setting_row(
                    "Publish agent activity",
                    "Sends activity to mobile notifications and Live Activities. Works without T3 Connect.",
                    "Off",
                    p,
                ),
            ],
            p,
        ));
    settings_page_container("access-page", page)
}
