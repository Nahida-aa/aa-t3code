//! Settings → General：侧边栏/显示/时间格式设置。

/// t3code `SUPPORTED_LOCALES` (`apps/web/gt.config.json`) 的原生名称。
const LANGUAGE_OPTIONS: &[(&str, &str)] = &[
    ("system", "System default"),
    ("en", "English"),
    ("de", "Deutsch"),
    ("es", "Español"),
    ("fr", "Français"),
    ("ja", "日本語"),
    ("ko", "한국어"),
    ("pl", "Polski"),
    ("pt-BR", "Português (Brasil)"),
    ("ru", "Русский"),
    ("sv", "Svenska"),
    ("zh", "中文"),
];

const TIME_FORMAT_OPTIONS: &[(&str, &str)] = &[
    ("locale", "System default"),
    ("12-hour", "12-hour"),
    ("24-hour", "24-hour"),
];

use super::{SETTINGS_PAGE_W, select_trigger};
use rune::tok::type_;
use rune::{El, Tx, col, el, icon, row, text};
use rune_kit::{Kit, PopupItem, PopupList};

use aa_ui_rune::icons;
use t3_ui::settings::{
    action_button, setting_row, settings_page_container, settings_row, settings_section,
    switch_el_default,
};
use t3_ui::theme::{self, Palette};

use crate::app::{AppState, persist_ui, restore_device_defaults};

/// t3code `SelectPopup` 的 General → Display 下拉项（Language / Time format）。
pub(crate) fn display_select_menu(s: &AppState, layer: &mut Vec<El>) {
    let Some(anchor) = s.display_select_open else {
        return;
    };
    let (label, options, current) = match anchor {
        "display-language-trigger" => ("Language", LANGUAGE_OPTIONS, s.language.as_str()),
        "display-time-format-trigger" => (
            "Timestamp format",
            TIME_FORMAT_OPTIONS,
            s.timestamp_format.as_str(),
        ),
        _ => return,
    };
    let items: Vec<PopupItem> = options
        .iter()
        .map(|(id, title)| {
            PopupItem::new(*id, *title)
                .label_with(
                    row()
                        .gap(8.0)
                        .center_y()
                        .child(
                            text(*title)
                                .font(theme::ui_font(type_::LABEL, false))
                                .color(s.theme().colors.fg),
                        )
                        .child(el().grow(1.0))
                        .child(
                            icon(&icons::CHECK, 14.0)
                                .color(s.theme().colors.fg)
                                .opacity(if *id == current { 1.0 } else { 0.0 }),
                        )
                        .key(format!("{anchor}-option-{id}")),
                )
                .selected(*id == current)
        })
        .collect();
    PopupList::<AppState>::new(format!("{anchor}-menu"), anchor)
        .anchored(anchor, rune::Side::Bottom, rune::Align::End, 4.0)
        .width(160.0)
        .max_height(320.0)
        .open(true)
        .label(label)
        .items(items)
        .on_choose(move |s: &mut AppState, id: &str, _: &mut Tx| {
            if anchor == "display-language-trigger" {
                s.language = id.to_owned();
            } else {
                s.timestamp_format = id.to_owned();
                crate::app::refresh_shell_rows(s);
            }
            persist_ui(s);
            s.display_select_open = None;
        })
        .on_close(|s: &mut AppState| s.display_select_open = None)
        .build(&Kit::neutral(true), layer);
}

/// t3code `GeneralSettingsPanel` 的 Sidebar 与 Display 两段
/// （[SettingsPanels.tsx:1209](/home/aa/repos/ade_ls/learn_ls/t3code/apps/web/src/components/settings/SettingsPanels.tsx:1209)）。
pub(crate) fn view(s: &AppState, p: Palette) -> El {
    let sidebar_section = settings_section(
        "general-section",
        "Sidebar",
        None,
        vec![
            setting_row(
                "Sidebar width",
                "拖动侧边栏右缘调整；双击右缘复位默认宽度。",
                &format!("{:.0} pt", s.sidebar_width),
                p,
            ),
            settings_row(
                "settings-sidebar-actions",
                "Sidebar layout",
                "快速调整或恢复本机默认布局。",
                None,
                Some(
                    row()
                        .gap(8.0)
                        .child(action_button(
                            "settings-sidebar-narrow",
                            "− 16pt",
                            p,
                            |s: &mut AppState, _: &mut Tx| {
                                crate::app::nudge_sidebar_width(s, -16.0);
                            },
                        ))
                        .child(action_button(
                            "settings-sidebar-wide",
                            "+ 16pt",
                            p,
                            |s: &mut AppState, _: &mut Tx| {
                                crate::app::nudge_sidebar_width(s, 16.0);
                            },
                        ))
                        .child(action_button(
                            "settings-reset-defaults",
                            "恢复设备默认",
                            p,
                            |s: &mut AppState, _: &mut Tx| restore_device_defaults(s),
                        )),
                ),
                p,
            ),
            setting_row(
                "Sidebar visibility",
                "侧边栏折叠状态会保存在本机。",
                if s.sidebar_open { "展开" } else { "折叠" },
                p,
            ),
        ],
        p,
    );

    let language_label = LANGUAGE_OPTIONS
        .iter()
        .find(|(id, _)| *id == s.language)
        .map(|(_, label)| *label)
        .unwrap_or("System default");
    let time_label = TIME_FORMAT_OPTIONS
        .iter()
        .find(|(id, _)| *id == s.timestamp_format)
        .map(|(_, label)| *label)
        .unwrap_or("System default");

    let display_section = settings_section(
        "general-display-section",
        "Display",
        None,
        vec![
            settings_row(
                "display-usage-consumed",
                "Show usage consumed",
                "Fill usage limit bars from 0% to 100% used instead of draining the remaining allowance.",
                None,
                Some(switch_el_default(
                    "display-usage-consumed-switch".to_owned(),
                    "Show usage consumed",
                    s.usage_limits_show_used,
                    p,
                    |s: &mut AppState, _: &mut Tx| {
                        s.usage_limits_show_used = !s.usage_limits_show_used;
                        persist_ui(s);
                    },
                )),
                p,
            ),
            settings_row(
                "display-language",
                "Language",
                "System default follows your browser or OS language.",
                None,
                Some(select_trigger(
                    "display-language-trigger",
                    "Language",
                    language_label,
                    s.display_select_open == Some("display-language-trigger"),
                    p,
                )),
                p,
            ),
            settings_row(
                "display-time-format",
                "Time format",
                "System default follows your browser or OS clock preference.",
                None,
                Some(select_trigger(
                    "display-time-format-trigger",
                    "Timestamp format",
                    time_label,
                    s.display_select_open == Some("display-time-format-trigger"),
                    p,
                )),
                p,
            ),
        ],
        p,
    );

    settings_page_container(
        "general-page",
        col()
            .key("general-page")
            .w(SETTINGS_PAGE_W)
            .gap(32.0)
            .child(sidebar_section)
            .child(display_section),
    )
}
