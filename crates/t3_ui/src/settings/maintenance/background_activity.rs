//! Settings → Maintenance / Background activity：对齐 t3code
//! `BackgroundActivitySettingsRow` 与 `BackgroundActivitySettingsDialog`。

use rune::{El, TextStyle, Tx, col, el, row, text};
use rune_kit::{Select, SelectAppearance, SelectOption, headless};

use crate::app::AppState;
use crate::settings::primitives::{
    IntervalFieldLabels, ROW_DESC, ROW_TITLE, action_button, interval_seconds_field,
    selection_color, settings_row,
};
use crate::settings::{glass_scrim_alpha, send_settings_update};
use crate::theme::{self, Palette, color};
use rune_kit::{ControlSize, Switch};
use t3_contracts::background_activity::BackgroundActivitySettings;
use t3_shared::background_activity::{
    BackgroundActivityOverridePatch, ResolvedBackgroundActivity,
    automatic_git_fetch_interval_seconds, background_activity_override_patch,
    background_activity_profile_option, background_activity_profile_settings,
    background_activity_shared_policy_settings, host_power_monitor_active_interval_seconds,
    host_power_monitor_idle_interval_seconds, provider_health_interval_seconds,
    reset_background_activity_settings, resolve_server_background_activity,
};

const PROFILE_OPTIONS: &[(&str, &str)] = &[
    ("balanced", "Balanced"),
    ("performance", "Performance"),
    ("battery-saver", "Battery saver"),
    ("advanced", "Advanced"),
];

fn profile_label(option: &str) -> &'static str {
    PROFILE_OPTIONS
        .iter()
        .find(|(id, _)| *id == option)
        .map(|(_, label)| *label)
        .unwrap_or("Balanced")
}

fn profile_description(resolved: &ResolvedBackgroundActivity, option: &str) -> String {
    match option {
        "advanced" => format!(
            "Uses custom intervals. Shared policy: {}.",
            profile_label(&resolved.profile)
        ),
        "performance" => {
            "Allows scoped background probes while any subscribed client remains connected.".into()
        }
        "battery-saver" => {
            "Also pauses background probes when the host or client is on battery.".into()
        }
        _ => "Pauses probes for idle clients, locked hosts, or low power mode.".into(),
    }
}

fn resolved_for(s: &AppState) -> ResolvedBackgroundActivity {
    let settings = &s.server_settings;
    resolve_server_background_activity(
        &settings.background_activity,
        settings.legacy_background_activity_profile.as_deref(),
        settings.legacy_provider_health_refresh_interval_ms,
    )
}

fn apply_settings(s: &mut AppState, next: BackgroundActivitySettings, status: &str) {
    s.server_settings.background_activity = next.clone();
    send_settings_update(
        s,
        serde_json::json!({ "patch": { "backgroundActivity": next } }),
        status.into(),
    );
}

fn apply_preset(s: &mut AppState, profile: &str) {
    let next = background_activity_profile_settings(profile);
    apply_settings(s, next, "更新 background activity 策略…");
}

fn apply_patch(s: &mut AppState, patch: BackgroundActivityOverridePatch) {
    let resolved = resolved_for(s);
    let current = s.server_settings.background_activity.clone();
    let next = background_activity_override_patch(&current, &resolved, patch);
    apply_settings(s, next, "更新 background activity 设置…");
}

fn profile_select(s: &AppState, resolved: &ResolvedBackgroundActivity) -> Select {
    let option = background_activity_profile_option(resolved);
    Select::options(
        "maintenance-background-profile".to_owned(),
        PROFILE_OPTIONS
            .iter()
            .map(|(id, label)| SelectOption::new(*id, *label)),
    )
    .current(Some(option))
    .label("Background activity profile")
    .appearance(SelectAppearance::Field)
    .width(150.0)
    .open_state(
        &s.maintenance_background_profile_select,
        |s: &mut AppState| &mut s.maintenance_background_profile_select,
    )
    .on_choose(|s: &mut AppState, id: &str, _: &mut Tx| {
        if id == "advanced" {
            s.background_activity_dialog_open = true;
        } else {
            apply_preset(s, id);
        }
    })
}

fn policy_select(s: &AppState, resolved: &ResolvedBackgroundActivity) -> Select {
    Select::options(
        "background-activity-policy".to_owned(),
        PROFILE_OPTIONS[..3]
            .iter()
            .map(|(id, label)| SelectOption::new(*id, *label)),
    )
    .current(Some(resolved.profile.as_str()))
    .label("Shared background policy")
    .appearance(SelectAppearance::Field)
    .width(150.0)
    .open_state(&s.background_activity_policy_select, |s: &mut AppState| {
        &mut s.background_activity_policy_select
    })
    .on_choose(|s: &mut AppState, id: &str, _: &mut Tx| {
        let resolved = resolved_for(s);
        let current = s.server_settings.background_activity.clone();
        let next = background_activity_shared_policy_settings(&current, &resolved, id);
        apply_settings(s, next, "更新 background activity 策略…");
    })
}

/// Maintenance → Background 的 `Background activity` 行。
pub(crate) fn view_row(s: &AppState, p: Palette, overlays: &mut Vec<El>) -> El {
    let resolved = resolved_for(s);
    let option = background_activity_profile_option(&resolved);
    let kit = theme::kit(&p);
    let trigger = profile_select(s, &resolved).build_trigger(&kit);
    profile_select(s, &resolved).build_overlay(&kit, overlays);

    let control = row()
        .gap(8.0)
        .items_center()
        .child(trigger)
        .child(action_button(
            "maintenance-background-configure",
            "Configure",
            p,
            |s: &mut AppState, _: &mut Tx| {
                s.background_activity_dialog_open = true;
            },
        ));

    settings_row(
        "maintenance-background-activity",
        "Background activity",
        &profile_description(&resolved, option),
        None,
        Some(control),
        p,
    )
}

fn field_row(key: &str, title: &str, description: &str, control: El, p: Palette) -> El {
    row()
        .key(key)
        .w_full()
        .px(20.0)
        .py(12.0)
        .gap(16.0)
        .items_center()
        .border_sides([1.0, 0.0, 0.0, 0.0], p.border)
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(2.0)
                .child(
                    text(title.to_owned())
                        .font(theme::ui_font(ROW_TITLE, false))
                        .color(p.fg)
                        .wrap()
                        .selectable(true)
                        .selection_color(selection_color(p)),
                )
                .child(
                    text(description.to_owned())
                        .font(theme::ui_font(ROW_DESC, false))
                        .color(p.muted)
                        .wrap()
                        .selectable(true)
                        .selection_color(selection_color(p)),
                ),
        )
        .child(control)
}

fn with_unit(control: El, seconds: u64, p: Palette) -> El {
    row().gap(6.0).items_center().child(control).child(
        text(if seconds == 1 { "second" } else { "seconds" })
            .font(theme::ui_font(ROW_DESC, false))
            .color(p.muted),
    )
}

/// Background activity 弹窗（对齐上游 `BackgroundActivitySettingsDialog`）。
pub(crate) fn dialog(s: &AppState, p: Palette, layer: &mut Vec<El>) {
    if !s.settings_open || !s.background_activity_dialog_open {
        return;
    }
    let resolved = resolved_for(s);
    let kit = theme::kit(&p);
    let mut dialog_overlays = Vec::new();

    let policy_trigger = policy_select(s, &resolved).build_trigger(&kit);
    policy_select(s, &resolved).build_overlay(&kit, &mut dialog_overlays);

    let header = col()
        .key("background-activity-dialog-header")
        .w_full()
        .px(24.0)
        .py(20.0)
        .gap(6.0)
        .child(
            text("Background Activity".to_owned())
                .key("background-activity-dialog-title")
                .font(theme::ui_font(TextStyle::new(18.0, 600.0), false))
                .color(p.fg)
                .selectable(true)
                .selection_color(selection_color(p)),
        )
        .child(
            text(
                "Tune the shared power policy and the background intervals that feed it."
                    .to_owned(),
            )
            .font(theme::ui_font(TextStyle::new(13.0, 400.0), false))
            .color(p.muted)
            .wrap()
            .selectable(true)
            .selection_color(selection_color(p)),
        );

    let policy_row = field_row(
        "background-activity-policy-row",
        "Shared policy",
        "Controls whether background work may run after a subscribed interval fires.",
        policy_trigger,
        p,
    );

    let git_seconds = automatic_git_fetch_interval_seconds(&resolved);
    let git_row = field_row(
        "background-activity-git-fetch-row",
        "Git fetch interval",
        "Refresh remote branch status in the background.",
        with_unit(
            interval_seconds_field(
                "background-activity-git-fetch",
                git_seconds,
                0,
                5,
                IntervalFieldLabels {
                    decrease: "Decrease Git fetch interval",
                    input: "Git fetch interval in seconds",
                    increase: "Increase Git fetch interval",
                },
                p,
                |s: &mut AppState, value: u64| {
                    apply_patch(
                        s,
                        BackgroundActivityOverridePatch {
                            automatic_git_fetch_interval_seconds: Some(value),
                            ..Default::default()
                        },
                    );
                },
            ),
            git_seconds,
            p,
        ),
        p,
    );

    let provider_seconds = provider_health_interval_seconds(&resolved);
    let provider_row = field_row(
        "background-activity-provider-health-row",
        "Provider health interval",
        "Refresh provider availability, versions, and auth state. Model catalog updates follow Provider update checks.",
        with_unit(
            interval_seconds_field(
                "background-activity-provider-health",
                provider_seconds,
                0,
                30,
                IntervalFieldLabels {
                    decrease: "Decrease provider health interval",
                    input: "Provider health interval in seconds",
                    increase: "Increase provider health interval",
                },
                p,
                |s: &mut AppState, value: u64| {
                    apply_patch(
                        s,
                        BackgroundActivityOverridePatch {
                            provider_health_refresh_interval_seconds: Some(value),
                            ..Default::default()
                        },
                    );
                },
            ),
            provider_seconds,
            p,
        ),
        p,
    );

    let host_active_seconds = host_power_monitor_active_interval_seconds(&resolved);
    let host_active_row = field_row(
        "background-activity-host-active-row",
        "Host power monitor",
        "Poll host power state while clients are active.",
        with_unit(
            interval_seconds_field(
                "background-activity-host-active",
                host_active_seconds,
                5,
                5,
                IntervalFieldLabels {
                    decrease: "Decrease active host power interval",
                    input: "Active host power interval in seconds",
                    increase: "Increase active host power interval",
                },
                p,
                |s: &mut AppState, value: u64| {
                    apply_patch(
                        s,
                        BackgroundActivityOverridePatch {
                            host_power_monitor_active_interval_seconds: Some(value),
                            ..Default::default()
                        },
                    );
                },
            ),
            host_active_seconds,
            p,
        ),
        p,
    );

    let host_idle_seconds = host_power_monitor_idle_interval_seconds(&resolved);
    let host_idle_row = field_row(
        "background-activity-host-idle-row",
        "Idle host monitor",
        "Poll host power state when no foreground client is active.",
        with_unit(
            interval_seconds_field(
                "background-activity-host-idle",
                host_idle_seconds,
                5,
                30,
                IntervalFieldLabels {
                    decrease: "Decrease idle host power interval",
                    input: "Idle host power interval in seconds",
                    increase: "Increase idle host power interval",
                },
                p,
                |s: &mut AppState, value: u64| {
                    apply_patch(
                        s,
                        BackgroundActivityOverridePatch {
                            host_power_monitor_idle_interval_seconds: Some(value),
                            ..Default::default()
                        },
                    );
                },
            ),
            host_idle_seconds,
            p,
        ),
        p,
    );

    let boolean_row =
        |key: &'static str,
         label: &'static str,
         checked: bool,
         field: fn(&mut BackgroundActivityOverridePatch, bool)| {
            row()
                .key(format!("{key}-row"))
                .w_full()
                .gap(8.0)
                .items_center()
                .child(
                    text(label.to_owned())
                        .font(theme::ui_font(TextStyle::new(13.0, 500.0), false))
                        .color(p.fg)
                        .grow(1.0)
                        .min_w(0.0)
                        .selectable(true)
                        .selection_color(selection_color(p)),
                )
                .child(
                    Switch::new(checked)
                        .key(format!("{key}-switch"))
                        .label(label)
                        .hide_label()
                        .control_size(ControlSize::Small)
                        .track_on_color(p.action)
                        .on_toggle_tx(move |s: &mut AppState, _: &mut Tx| {
                            let mut patch = BackgroundActivityOverridePatch::default();
                            field(&mut patch, !checked);
                            apply_patch(s, patch);
                        })
                        .build(&theme::kit(&p)),
                )
        };
    let boolean_grid = row()
        .key("background-activity-booleans")
        .w_full()
        .px(20.0)
        .py(12.0)
        .gap(16.0)
        .border_sides([1.0, 0.0, 0.0, 0.0], p.border)
        .child(
            col()
                .grow(1.0)
                .gap(8.0)
                .child(boolean_row(
                    "background-activity-pause-host-locked",
                    "Pause when host is locked",
                    resolved.pause_when_host_locked,
                    |patch, checked| patch.pause_when_host_locked = Some(checked),
                ))
                .child(boolean_row(
                    "background-activity-pause-host-low-power",
                    "Pause on host low power",
                    resolved.pause_when_host_low_power,
                    |patch, checked| patch.pause_when_host_low_power = Some(checked),
                )),
        )
        .child(
            col()
                .grow(1.0)
                .gap(8.0)
                .child(boolean_row(
                    "background-activity-pause-client-low-power",
                    "Pause on client low power",
                    resolved.pause_when_client_low_power,
                    |patch, checked| patch.pause_when_client_low_power = Some(checked),
                ))
                .child(boolean_row(
                    "background-activity-pause-on-battery",
                    "Pause on battery",
                    resolved.pause_when_on_battery,
                    |patch, checked| patch.pause_when_on_battery = Some(checked),
                )),
        );

    let footer = row()
        .key("background-activity-dialog-footer")
        .w_full()
        .justify_end()
        .gap(8.0)
        .px(24.0)
        .py(14.0)
        .border_sides([1.0, 0.0, 0.0, 0.0], p.border)
        .fill(p.selected)
        .child(action_button(
            "background-activity-reset",
            "Reset all",
            p,
            |s: &mut AppState, _: &mut Tx| {
                apply_settings(
                    s,
                    reset_background_activity_settings(),
                    "重置 background activity 设置…",
                );
            },
        ))
        .child(action_button(
            "background-activity-done",
            "Done",
            p,
            |s: &mut AppState, _: &mut Tx| {
                s.background_activity_dialog_open = false;
            },
        ));

    let panel = col()
        .key("background-activity-dialog")
        .w(620.0)
        .radius(16.0)
        .border_layout()
        .border(1.0, p.border)
        .clip_rounded(16.0)
        .shadow(24.0, 72.0, color("#000000").alpha(0.9))
        .fill(p.bg)
        .child(header)
        .child(policy_row)
        .child(git_row)
        .child(provider_row)
        .child(host_active_row)
        .child(host_idle_row)
        .child(boolean_grid)
        .child(footer);

    let scrim = el()
        .fill(p.bg.alpha(glass_scrim_alpha(s.glass_opacity)))
        .backdrop_blur(4.0);
    headless::Dialog::new("background-activity")
        .open(true)
        .modal(true)
        .click_outside(true)
        .label("Background Activity")
        .description("Tune the shared power policy and the background intervals that feed it.")
        .scrim(scrim)
        .layer_box(col().padding(16.0).center())
        .content(panel)
        .content_key("background-activity-dialog")
        .on_close(|s: &mut AppState| {
            s.background_activity_dialog_open = false;
        })
        .build(layer);
    layer.extend(dialog_overlays);
}
