//! Settings → Maintenance：Updates / Background / Diagnostics（对齐 t3code `MaintenanceSettingsPanel`）。

use rune::{El, Tx, col};

use crate::app::AppState;
use crate::settings::background_activity;
use crate::settings::primitives::{
    settings_page_container, settings_row, settings_section, switch_el_default,
};
use crate::settings::send_settings_update;
use crate::theme::Palette;

pub(crate) fn view(s: &AppState, p: Palette, overlays: &mut Vec<rune::El>) -> El {
    let info = &s.server_info;

    let updates = settings_section(
        "maintenance-updates-section",
        "Updates",
        None,
        vec![
            settings_row(
                "maintenance-provider-update-checks",
                "Provider update checks",
                "Check installed provider CLIs for newer available versions and fetch model catalog updates. When off, new models may not appear.",
                None,
                Some(switch_el_default(
                    "maintenance-provider-update-checks-switch".into(),
                    "Provider update checks",
                    s.server_settings.enable_provider_update_checks,
                    p,
                    |s: &mut AppState, _: &mut Tx| {
                        let next = !s.server_settings.enable_provider_update_checks;
                        s.server_settings.enable_provider_update_checks = next;
                        send_settings_update(
                            s,
                            serde_json::json!({ "patch": { "enableProviderUpdateChecks": next } }),
                            "更新 provider 更新检查设置…".into(),
                        );
                    },
                )),
                p,
            ),
            settings_row(
                "maintenance-continue-threads",
                "Continue threads after restarts",
                "Automatically resume interrupted threads after an update, crash, or machine restart on the selected environments.",
                None,
                Some(switch_el_default(
                    "maintenance-continue-threads-switch".into(),
                    "Continue threads after restarts",
                    s.server_settings.continue_threads_after_server_update,
                    p,
                    |s: &mut AppState, _: &mut Tx| {
                        let next = !s.server_settings.continue_threads_after_server_update;
                        s.server_settings.continue_threads_after_server_update = next;
                        send_settings_update(
                            s,
                            serde_json::json!({ "patch": { "continueThreadsAfterServerUpdate": next } }),
                            "更新重启后继续线程设置…".into(),
                        );
                    },
                )),
                p,
            ),
        ],
        p,
    );

    let background = settings_section(
        "maintenance-background-section",
        "Background",
        None,
        vec![
            background_activity::view_row(s, p, overlays),
            settings_row(
                "maintenance-keep-awake",
                "Keep awake while agents work",
                "Stop the computer from going to sleep while agents are working, and let it sleep once they finish. Closing a laptop lid still puts it to sleep.",
                None,
                Some(switch_el_default(
                    "maintenance-keep-awake-switch".into(),
                    "Keep awake while agents work",
                    s.server_settings.keep_awake_while_agents_work,
                    p,
                    |s: &mut AppState, _: &mut Tx| {
                        let next = !s.server_settings.keep_awake_while_agents_work;
                        s.server_settings.keep_awake_while_agents_work = next;
                        send_settings_update(
                            s,
                            serde_json::json!({ "patch": { "keepAwakeWhileAgentsWork": next } }),
                            "更新 agent 工作时保持唤醒设置…".into(),
                        );
                    },
                )),
                p,
            ),
        ],
        p,
    );

    let diagnostics = settings_section(
        "maintenance-section",
        "Diagnostics",
        None,
        vec![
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
        ],
        p,
    );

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
