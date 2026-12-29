//! Providers → Advanced：对齐 t3code `/settings/providers` 的 Advanced 分组：
//! - `Automatically update provider CLIs`；
//! - `Provider health check interval`（30s 步进、0 为禁用、可 Reset 为预设值）。

use rune::tok::type_;
use rune::{El, Tx, el, row, text};

use crate::app::AppState;
use crate::settings::primitives::{
    ROW_DESC, action_button, selection_color, settings_row, settings_section, switch_el_default,
};
use crate::theme::{self, Palette};
use t3_shared::background_activity::{
    PROVIDER_HEALTH_INTERVAL_STEP_SECONDS, background_activity_override_settings,
    provider_health_interval_is_overridden, provider_health_interval_seconds,
    resolve_server_background_activity,
};

use super::send_settings_update;

pub(crate) fn view(s: &AppState, p: Palette) -> El {
    let auto_update = s.provider_snapshot.auto_update_providers;
    let snapshot = &s.provider_snapshot;
    let resolved = resolve_server_background_activity(
        &snapshot.background_activity,
        snapshot.legacy_background_activity_profile.as_deref(),
        snapshot.legacy_provider_health_refresh_interval_ms,
    );
    let seconds = provider_health_interval_seconds(&resolved);
    let overridden = provider_health_interval_is_overridden(&resolved);

    let mut interval_control = row()
        .key("provider-health-interval-control")
        .gap(6.0)
        .items_center()
        .child(stepper_button(
            "provider-health-decrease",
            "-",
            "Decrease provider health check interval",
            seconds == 0,
            p,
            move |s: &mut AppState, _: &mut Tx| {
                update_health_interval(
                    s,
                    Some(seconds.saturating_sub(PROVIDER_HEALTH_INTERVAL_STEP_SECONDS)),
                );
            },
        ))
        .child(
            el().key("provider-health-value")
                .w(56.0)
                .h(28.0)
                .radius(6.0)
                .border(1.0, p.input)
                .center()
                .child(
                    text(seconds.to_string())
                        .font(theme::ui_font(type_::LABEL, false))
                        .color(p.fg)
                        .selectable(true)
                        .selection_color(selection_color(p)),
                ),
        )
        .child(stepper_button(
            "provider-health-increase",
            "+",
            "Increase provider health check interval",
            false,
            p,
            move |s: &mut AppState, _: &mut Tx| {
                update_health_interval(
                    s,
                    Some(seconds.saturating_add(PROVIDER_HEALTH_INTERVAL_STEP_SECONDS)),
                );
            },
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

    settings_section(
        "providers-advanced-section",
        "Advanced",
        None,
        vec![
            settings_row(
                "provider-auto-update",
                "Automatically update provider CLIs",
                "Install newer provider CLIs when no agent is working. Needs provider update checks; pinned or manually installed CLIs are left alone.",
                None,
                Some(switch_el_default(
                    "provider-auto-update-switch".into(),
                    "Automatically update provider CLIs",
                    auto_update,
                    p,
                    move |s: &mut AppState, _: &mut Tx| {
                        let next = !s.provider_snapshot.auto_update_providers;
                        s.provider_snapshot.auto_update_providers = next;
                        send_settings_update(
                            s,
                            serde_json::json!({ "patch": { "autoUpdateProviders": next } }),
                            "更新 provider 自动更新设置…".into(),
                        );
                    },
                )),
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
        ],
        p,
    )
    .key("providers-advanced")
}

fn stepper_button(
    key: &'static str,
    glyph: &'static str,
    aria_label: &'static str,
    dimmed: bool,
    p: Palette,
    handler: impl Fn(&mut AppState, &mut Tx) + 'static,
) -> El {
    row()
        .key(key)
        .w(28.0)
        .h(28.0)
        .radius(6.0)
        .border(1.0, p.input)
        .center()
        .fill(p.card)
        .hover(p.hover)
        .role("button")
        .label(aria_label)
        .on_press(handler)
        .child(
            text(glyph)
                .font(theme::ui_font(type_::BODY, false))
                .color(if dimmed { p.muted.alpha(0.45) } else { p.fg }),
        )
}

fn update_health_interval(s: &mut AppState, seconds: Option<u64>) {
    let current = s.provider_snapshot.background_activity.clone();
    let resolved = resolve_server_background_activity(
        &current,
        s.provider_snapshot
            .legacy_background_activity_profile
            .as_deref(),
        s.provider_snapshot
            .legacy_provider_health_refresh_interval_ms,
    );
    let next = background_activity_override_settings(&current, &resolved, Some(seconds));
    s.provider_snapshot.background_activity = next.clone();
    send_settings_update(
        s,
        serde_json::json!({ "patch": { "backgroundActivity": next } }),
        "更新 provider 健康检查间隔…".into(),
    );
}

fn reset_health_interval(s: &mut AppState) {
    let current = s.provider_snapshot.background_activity.clone();
    let resolved = resolve_server_background_activity(
        &current,
        s.provider_snapshot
            .legacy_background_activity_profile
            .as_deref(),
        s.provider_snapshot
            .legacy_provider_health_refresh_interval_ms,
    );
    let next = background_activity_override_settings(&current, &resolved, Some(None));
    s.provider_snapshot.background_activity = next.clone();
    send_settings_update(
        s,
        serde_json::json!({ "patch": { "backgroundActivity": next } }),
        "重置 provider 健康检查间隔…".into(),
    );
}
