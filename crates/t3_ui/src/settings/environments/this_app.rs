//! Settings → Environments 的 `This app` 区块：本机环境开关、说明与确认弹窗。

use rune::{El, TextStyle, Tx, col, el, row, text};
use rune_kit::headless;

use crate::app::{AppState, persist_ui};
use crate::settings::{SettingsSection, glass_scrim_alpha, selection_color, settings_row};
use crate::theme::{self, Palette, color};
use rune_kit::{ControlSize, Switch};

/// t3code `LocalEnvironmentSetting` 行说明文案（按开关状态切换）。
pub(crate) fn local_env_description(enabled: bool) -> &'static str {
    if enabled {
        "Run agents on this computer. Turn off to use T3 Code only with remote environments."
    } else {
        "Turned off. Agents only run in remote environments."
    }
}

/// t3code `LocalEnvironmentSetting` 确认弹窗文案：(标题, 描述, 确认按钮)。
pub(crate) fn local_env_confirm_copy(enabled: bool) -> (&'static str, &'static str, &'static str) {
    if enabled {
        (
            "Turn off local environment?",
            "T3 Code will restart without running a server on this computer. Any agents and terminals running here will stop, and other devices will no longer be able to connect to this computer. Your projects, history, and remote environments are unaffected.",
            "Restart and turn off",
        )
    } else {
        (
            "Turn on local environment?",
            "T3 Code will restart and start running a server on this computer again.",
            "Restart and turn on",
        )
    }
}

/// t3code `LocalEnvironmentSetting`（`ConnectionsSettings.tsx:1623` 的 `This app` 区块）：
/// `Local environment` 行 + Switch，切换先弹出 `AlertDialog` 确认。
pub(crate) fn section(s: &AppState, p: Palette) -> El {
    let enabled = s.local_environment_enabled;
    let description = local_env_description(enabled);
    let control = Switch::new(enabled)
        .key("local-environment-switch")
        .label("Local environment")
        .hide_label()
        .control_size(ControlSize::Small)
        .track_on_color(p.action)
        .on_toggle_tx(|s: &mut AppState, _: &mut Tx| {
            s.local_env_confirm_open = true;
        })
        .build(&theme::kit(&p));
    SettingsSection::new("this-app", "This app")
        .rows(vec![settings_row(
            "local-environment",
            "Local environment",
            description,
            None,
            Some(control),
            p,
        )])
        .build(&crate::theme::kit(&p))
}

/// t3code `LocalEnvironmentSetting` 的确认弹窗（`AlertDialog`）：
/// 标题/描述按当前开关状态切换，底部 Cancel + `Restart and turn off/on`。
/// 确认后更新本机偏好并持久化（headless 不落盘）；当前原生客户端没有 Electron 的
/// 本地 server 重启流程，因此只切换并保存本地环境开关状态。
pub(crate) fn confirm_dialog(s: &AppState, p: Palette, layer: &mut Vec<El>) {
    if !s.settings_open || !s.local_env_confirm_open {
        return;
    }
    let enabled = s.local_environment_enabled;
    let (title, description, confirm_label) = local_env_confirm_copy(enabled);

    let header = col()
        .key("local-env-confirm-header")
        .w_full()
        .px(24.0)
        .py(24.0)
        .gap(8.0)
        .child(
            text(title.to_owned())
                .key("local-env-confirm-title")
                .font(theme::ui_font(TextStyle::new(20.0, 600.0), false))
                .color(p.fg)
                .wrap()
                .selectable(true)
                .selection_color(selection_color(p)),
        )
        .child(
            text(description.to_owned())
                .key("local-env-confirm-description")
                .font(theme::ui_font(TextStyle::new(14.0, 400.0), false))
                .color(p.muted)
                .wrap()
                .selectable(true)
                .selection_color(selection_color(p)),
        );

    let cancel = row()
        .key("local-env-confirm-cancel")
        .h(32.0)
        .px(12.0)
        .radius(8.0)
        .center()
        .border(1.0, p.input)
        .fill(p.selected)
        .hover(p.hover)
        .role("button")
        .label("Cancel")
        .on_press(|s: &mut AppState, _: &mut Tx| {
            s.local_env_confirm_open = false;
        })
        .child(
            text("Cancel")
                .font(theme::ui_font(TextStyle::new(14.0, 500.0), false))
                .color(p.fg)
                .selectable(true)
                .selection_color(selection_color(p)),
        );

    let confirm = row()
        .key("local-env-confirm-submit")
        .h(32.0)
        .px(12.0)
        .radius(8.0)
        .center()
        .border(1.0, if enabled { p.destructive } else { p.accent })
        .fill(if enabled { p.destructive } else { p.accent })
        .hover(if enabled { p.destructive } else { p.action })
        .role("button")
        .label(confirm_label)
        .on_press(|s: &mut AppState, _: &mut Tx| {
            s.local_environment_enabled = !s.local_environment_enabled;
            s.local_env_confirm_open = false;
            persist_ui(s);
        })
        .child(
            text(confirm_label.to_owned())
                .font(theme::ui_font(TextStyle::new(14.0, 500.0), false))
                .color(p.action_fg)
                .selectable(true)
                .selection_color(selection_color(p)),
        );

    let footer = row()
        .key("local-env-confirm-footer")
        .w_full()
        .justify_end()
        .gap(8.0)
        .px(24.0)
        .py(16.0)
        .border_sides([1.0, 0.0, 0.0, 0.0], p.border)
        .fill(p.selected)
        .child(cancel)
        .child(confirm);

    let panel = col()
        .key("local-env-confirm-panel")
        .w(512.0)
        .radius(16.0)
        .border_layout()
        .border(1.0, p.border)
        .clip_rounded(16.0)
        .shadow(24.0, 72.0, color("#000000").alpha(0.9))
        .fill(p.bg)
        .child(header)
        .child(footer);

    let scrim = el()
        .fill(p.bg.alpha(glass_scrim_alpha(s.glass_opacity)))
        .backdrop_blur(4.0);
    headless::AlertDialog::new("local-env-confirm")
        .open(true)
        .label(title)
        .description(description)
        .scrim(scrim)
        .layer_box(col().padding(16.0).center())
        .content(panel)
        .on_close(|s: &mut AppState| {
            s.local_env_confirm_open = false;
        })
        .build(layer);
}
