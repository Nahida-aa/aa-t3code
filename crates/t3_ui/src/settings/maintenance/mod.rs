//! Settings → Maintenance：Updates / Background / Diagnostics（对齐 t3code `MaintenanceSettingsPanel`）。

pub(crate) mod background_activity;

use rune::{El, Tx, col};

use crate::app::AppState;
use crate::settings::primitives::{
    SettingsSection, settings_page_container, settings_row, settings_row_with_title_actions,
};
use crate::settings::scoped_settings::server_setting_title_actions;
use crate::settings::send_settings_update;
use crate::theme::{self, Palette};
use rune_kit::{ControlSize, Switch};

pub(crate) fn view(s: &AppState, p: Palette, overlays: &mut Vec<rune::El>) -> El {
    let info = &s.server_info;

    let updates = SettingsSection::new("maintenance-updates-section", "Updates")
    .rows(vec![
            settings_row(
                "maintenance-provider-update-checks",
                "Provider update checks",
                "Check installed provider CLIs for newer available versions and fetch model catalog updates. When off, new models may not appear.",
                None,
                Some(
                    Switch::new(s.server_settings.enable_provider_update_checks)
                        .key("maintenance-provider-update-checks-switch")
                        .label("Provider update checks")
                        .hide_label()
                        .control_size(ControlSize::Small)
                        .track_on_color(p.action)
                        .on_toggle_tx(|s: &mut AppState, _: &mut Tx| {
                            let next = !s.server_settings.enable_provider_update_checks;
                            s.server_settings.enable_provider_update_checks = next;
                            send_settings_update(
                                s,
                                serde_json::json!({ "patch": { "enableProviderUpdateChecks": next } }),
                                "更新 provider 更新检查设置…".into(),
                            );
                        })
                        .build(&theme::kit(&p)),
                ),
                p,
            ),
            settings_row_with_title_actions(
                "maintenance-continue-threads",
                "Continue threads after restarts",
                "Automatically resume interrupted threads after an update, crash, or machine restart on the selected environments.",
                server_setting_title_actions(
                    s,
                    "maintenance-continue-threads",
                    "continueThreadsAfterServerUpdate",
                    s.server_settings.continue_threads_after_server_update
                        != t3_contracts::server_settings::ServerSettingsSnapshot::default()
                            .continue_threads_after_server_update,
                    "Reset continue threads after restarts to default",
                    "Reset continue threads after restarts to inherited value",
                    [(
                        "continueThreadsAfterServerUpdate".to_owned(),
                        serde_json::Value::Bool(true),
                    )]
                    .into_iter()
                    .collect(),
                    p,
                    |s: &mut AppState, _: &mut Tx, patch| {
                        send_settings_update(s, patch, "更新重启后继续线程设置…".into());
                    },
                ),
                Some(
                    Switch::new(s.server_settings.continue_threads_after_server_update)
                        .key("maintenance-continue-threads-switch")
                        .label("Continue threads after restarts")
                        .hide_label()
                        .control_size(ControlSize::Small)
                        .track_on_color(p.action)
                        .on_toggle_tx(|s: &mut AppState, _: &mut Tx| {
                            let next = !s.server_settings.continue_threads_after_server_update;
                            s.server_settings.continue_threads_after_server_update = next;
                            send_settings_update(
                                s,
                                serde_json::json!({ "patch": { "continueThreadsAfterServerUpdate": next } }),
                                "更新重启后继续线程设置…".into(),
                            );
                        })
                        .build(&theme::kit(&p)),
                ),
                p,
            ),
        ])
    .build(&crate::theme::kit(&p));

    let background = SettingsSection::new("maintenance-background-section", "Background")
    .rows(vec![
            background_activity::view_row(s, p, overlays),
            settings_row(
                "maintenance-keep-awake",
                "Keep awake while agents work",
                "Stop the computer from going to sleep while agents are working, and let it sleep once they finish. Closing a laptop lid still puts it to sleep.",
                None,
                Some(
                    Switch::new(s.server_settings.keep_awake_while_agents_work)
                        .key("maintenance-keep-awake-switch")
                        .label("Keep awake while agents work")
                        .hide_label()
                        .control_size(ControlSize::Small)
                        .track_on_color(p.action)
                        .on_toggle_tx(|s: &mut AppState, _: &mut Tx| {
                            let next = !s.server_settings.keep_awake_while_agents_work;
                            s.server_settings.keep_awake_while_agents_work = next;
                            send_settings_update(
                                s,
                                serde_json::json!({ "patch": { "keepAwakeWhileAgentsWork": next } }),
                                "更新 agent 工作时保持唤醒设置…".into(),
                            );
                        })
                        .build(&theme::kit(&p)),
                ),
                p,
            ),
        ])
    .build(&crate::theme::kit(&p));

    let diagnostics = SettingsSection::new("maintenance-section", "Diagnostics")
        .rows(vec![
            settings_row(
                "maintenance-connection-status",
                "Connection status",
                &s.status,
                Some(if s.rx.is_some() {
                    "Connected"
                } else {
                    "Disconnected"
                }),
                None,
                p,
            ),
            settings_row(
                "maintenance-server-version",
                "Server version",
                "来自 config snapshot。",
                Some(&info.server_version),
                None,
                p,
            ),
            settings_row(
                "maintenance-platform-protocol",
                "Platform / protocol",
                "运行平台与 orchestration protocol 版本。",
                Some(&format!(
                    "{} · v{}",
                    info.platform,
                    info.orchestration_protocol_version.unwrap_or(0)
                )),
                None,
                p,
            ),
            settings_row(
                "maintenance-host-cwd",
                "Host / cwd",
                &info.cwd,
                Some(&info.hostname),
                None,
                p,
            ),
        ])
        .build(&crate::theme::kit(&p));

    settings_page_container(
        "maintenance-page",
        col()
            .key("maintenance-page")
            .w(crate::settings::SETTINGS_PAGE_W)
            .gap(32.0)
            .child(updates)
            .child(background)
            .child(diagnostics),
    )
}
