//! Providers → Advanced：对齐 t3code `/settings/providers` 的 Advanced 分组：
//! - `Automatically update provider CLIs`；
//! - `Provider health check interval`（30s 步进、0 为禁用、可 Reset 为预设值）。

use rune::{El, Tx, row, text};

use crate::app::AppState;
use crate::settings::primitives::{
    IntervalFieldLabels, ROW_DESC, SettingsSection, action_button, interval_seconds_field,
    settings_row,
};
use crate::settings::send_settings_update;
use crate::theme::{self, Palette};
use rune_kit::{ControlSize, Switch};
use t3_shared::background_activity::{
    PROVIDER_HEALTH_INTERVAL_STEP_SECONDS, background_activity_override_settings,
    provider_health_interval_is_overridden, provider_health_interval_seconds,
    resolve_server_background_activity,
};

pub(crate) fn view(s: &AppState, p: Palette) -> El {
    let auto_update = s.server_settings.auto_update_providers;
    let settings = &s.server_settings;
    let resolved = resolve_server_background_activity(
        &settings.background_activity,
        settings.legacy_background_activity_profile.as_deref(),
        settings.legacy_provider_health_refresh_interval_ms,
    );
    let seconds = provider_health_interval_seconds(&resolved);
    let overridden = provider_health_interval_is_overridden(&resolved);

    let mut interval_control = row()
        .gap(6.0)
        .items_center()
        .child(interval_seconds_field(
            "provider-health",
            seconds,
            0,
            PROVIDER_HEALTH_INTERVAL_STEP_SECONDS,
            IntervalFieldLabels {
                decrease: "Decrease provider health check interval",
                input: "Provider health check interval in seconds",
                increase: "Increase provider health check interval",
            },
            p,
            |s: &mut AppState, value: u64| update_health_interval(s, Some(value)),
        ))
        .child(
            text(if seconds == 1 { "second" } else { "seconds" })
                .font(theme::ui_font(ROW_DESC, false))
                .color(p.muted),
        );
    if overridden {
        interval_control = interval_control.child(action_button(
            "provider-health-reset",
            "Reset",
            p,
            move |s: &mut AppState, _: &mut Tx| reset_health_interval(s),
        ));
    }

    SettingsSection::new("providers-advanced-section", "Advanced")
    .rows(vec![
            settings_row(
                "provider-auto-update",
                "Automatically update provider CLIs",
                "Install newer provider CLIs when no agent is working. Needs provider update checks; pinned or manually installed CLIs are left alone.",
                None,
                Some(
                    Switch::new(auto_update)
                        .key("provider-auto-update-switch")
                        .label("Automatically update provider CLIs")
                        .hide_label()
                        .control_size(ControlSize::Small)
                        .track_on_color(p.action)
                        .on_toggle_tx(move |s: &mut AppState, _: &mut Tx| {
                            let next = !s.server_settings.auto_update_providers;
                            s.server_settings.auto_update_providers = next;
                            send_settings_update(
                                s,
                                serde_json::json!({ "patch": { "autoUpdateProviders": next } }),
                                "更新 provider 自动更新设置…".into(),
                            );
                        })
                        .build(&theme::kit(&p)),
                ),
                p,
            ),
            settings_row(
                "provider-health-interval",
                "Provider health check interval",
                "Refresh provider status, versions, and models in the background. Set to 0 to disable.",
                None,
                Some(interval_control),
                p,
            ),
        ])
    .build(&crate::theme::kit(&p))
    .key("providers-advanced")
}

fn update_health_interval(s: &mut AppState, seconds: Option<u64>) {
    let current = s.server_settings.background_activity.clone();
    let resolved = resolve_server_background_activity(
        &current,
        s.server_settings
            .legacy_background_activity_profile
            .as_deref(),
        s.server_settings.legacy_provider_health_refresh_interval_ms,
    );
    let next = background_activity_override_settings(&current, &resolved, Some(seconds));
    s.server_settings.background_activity = next.clone();
    send_settings_update(
        s,
        serde_json::json!({ "patch": { "backgroundActivity": next } }),
        "更新 provider 健康检查间隔…".into(),
    );
}

fn reset_health_interval(s: &mut AppState) {
    let current = s.server_settings.background_activity.clone();
    let resolved = resolve_server_background_activity(
        &current,
        s.server_settings
            .legacy_background_activity_profile
            .as_deref(),
        s.server_settings.legacy_provider_health_refresh_interval_ms,
    );
    let next = background_activity_override_settings(&current, &resolved, Some(None));
    s.server_settings.background_activity = next.clone();
    send_settings_update(
        s,
        serde_json::json!({ "patch": { "backgroundActivity": next } }),
        "重置 provider 健康检查间隔…".into(),
    );
}
