//! Settings → General → Display：用量条方向、语言与时间格式。

use rune::{El, Tx};
use rune_kit::{Select, SelectAppearance, SelectOption};

use crate::app::{AppState, persist_ui};
use crate::settings::{SettingsSection, settings_row_with_reset_action};
use crate::theme::{self, Palette};
use rune_kit::{ControlSize, Switch};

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
/// 触发器在 `section()` 中挂载，打开后的 listbox 统一挂到窗口根 layer。
pub(crate) fn display_select_menu(s: &AppState, p: Palette, layer: &mut Vec<El>) {
    let kit = theme::kit(&p);
    language_select(s).build_overlay(&kit, layer);
    time_format_select(s).build_overlay(&kit, layer);
}

pub(crate) fn section(s: &AppState, p: Palette) -> El {
    SettingsSection::new("general-display-section", "Display")
        .rows(vec![
            settings_row_with_reset_action(
                "display-usage-consumed",
                "Show usage consumed",
                "Fill usage limit bars from 0% to 100% used instead of draining the remaining allowance.",
                !s.usage_limits_show_used,
                "Reset usage consumed display to default",
                p,
                |s: &mut AppState, _: &mut Tx| {
                    s.usage_limits_show_used = false;
                    persist_ui(s);
                },
                Some(
                    Switch::new(s.usage_limits_show_used)
                        .key("display-usage-consumed-switch")
                        .label("Show usage consumed")
                        .hide_label()
                        .control_size(ControlSize::Small)
                        .track_on_color(p.action)
                        .on_toggle_tx(|s: &mut AppState, _: &mut Tx| {
                            s.usage_limits_show_used = !s.usage_limits_show_used;
                            persist_ui(s);
                        })
                        .build(&theme::kit(&p)),
                ),
            ),
            settings_row_with_reset_action(
                "display-language",
                "Language",
                "System default follows your browser or OS language.",
                s.language == "system",
                "Reset language to default",
                p,
                |s: &mut AppState, _: &mut Tx| {
                    s.language = "system".to_owned();
                    persist_ui(s);
                },
                Some(language_select(s).build_trigger(&theme::kit(&p))),
            ),
            settings_row_with_reset_action(
                "display-time-format",
                "Time format",
                "System default follows your browser or OS clock preference.",
                s.timestamp_format == "locale",
                "Reset time format to default",
                p,
                |s: &mut AppState, _: &mut Tx| {
                    s.timestamp_format = "locale".to_owned();
                    crate::app::refresh_shell_rows(s);
                    persist_ui(s);
                },
                Some(time_format_select(s).build_trigger(&theme::kit(&p))),
            ),
        ])
        .build(&crate::theme::kit(&p))
}
