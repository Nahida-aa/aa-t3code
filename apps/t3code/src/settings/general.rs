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

use super::SETTINGS_PAGE_W;
use rune::{El, Tx, col, row};
use rune_kit::{Select, SelectAppearance, SelectOption};

use t3_ui::settings::{
    action_button, setting_row, settings_page_container, settings_row, settings_section,
    switch_el_default,
};
use t3_ui::theme::{self, Palette};

use crate::app::{AppState, persist_ui, restore_device_defaults};

fn language_select(s: &AppState) -> Select {
    Select::options(
        "display-language",
        LANGUAGE_OPTIONS
            .iter()
            .map(|(id, label)| SelectOption::new(*id, *label)),
    )
    .current(Some(s.language.as_str()))
    .label("Language")
    .appearance(SelectAppearance::Field)
    .width(160.0)
    .open_state(&s.language_select, |s: &mut AppState| {
        &mut s.language_select
    })
    .on_choose(|s: &mut AppState, id: &str, _: &mut Tx| {
        s.language = id.to_owned();
        persist_ui(s);
    })
}

fn time_format_select(s: &AppState) -> Select {
    Select::options(
        "display-time-format",
        TIME_FORMAT_OPTIONS
            .iter()
            .map(|(id, label)| SelectOption::new(*id, *label)),
    )
    .current(Some(s.timestamp_format.as_str()))
    .label("Timestamp format")
    .appearance(SelectAppearance::Field)
    .width(160.0)
    .open_state(&s.time_format_select, |s: &mut AppState| {
        &mut s.time_format_select
    })
    .on_choose(|s: &mut AppState, id: &str, _: &mut Tx| {
        s.timestamp_format = id.to_owned();
        crate::app::refresh_shell_rows(s);
        persist_ui(s);
    })
}

/// t3code `SelectPopup` 的 General → Display 下拉项（Language / Time format）。
/// 触发器在 `view()` 中挂载，打开后的 listbox 统一挂到窗口根 layer。
pub(crate) fn display_select_menu(s: &AppState, p: Palette, layer: &mut Vec<El>) {
    let kit = theme::kit(&p);
    language_select(s).build_overlay(&kit, layer);
    time_format_select(s).build_overlay(&kit, layer);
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
                Some(language_select(s).build_trigger(&theme::kit(&p))),
                p,
            ),
            settings_row(
                "display-time-format",
                "Time format",
                "System default follows your browser or OS clock preference.",
                None,
                Some(time_format_select(s).build_trigger(&theme::kit(&p))),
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
