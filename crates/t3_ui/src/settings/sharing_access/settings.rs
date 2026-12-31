//! t3code `AccessSettingsSection`：多环境且未选中时的 `Settings` 区块。
//!
//! 对齐 `apps/web/src/components/settings/AccessSettingsSection.tsx:120-205` 与
//! `packages/client-runtime/src/accessSettings.ts:50-81` 的顺序与文案：
//! `Require approval for new devices`、`T3 Connect`、`Preview tunnel`、
//! `Publish agent activity`、`Hold webhooks while offline`。
//! T3 Connect / Agent activity / Hold webhooks 的开关需要 cloud-link 协议，见 todo.md。

use rune::{El, Tx};
use serde_json::json;

use crate::app::AppState;
use crate::settings::{
    send_settings_update, settings_row, settings_section_with_icon, switch_el_default,
};
use crate::theme::Palette;

pub(crate) fn view(s: &AppState, p: Palette) -> El {
    let approval = s.server_settings.require_connect_device_approval;
    let preview = s.server_settings.preview_tunnel;

    let rows = vec![
        settings_row(
            "access-setting-approval",
            "Require approval for new devices",
            "Devices that sign in to your T3 Connect account wait until someone already connected approves them.",
            None,
            Some(switch_el_default(
                "access-setting-approval-switch".into(),
                "Require approval for new devices",
                approval,
                p,
                |s: &mut AppState, _: &mut Tx| {
                    let next = !s.server_settings.require_connect_device_approval;
                    send_settings_update(
                        s,
                        json!({ "requireConnectDeviceApproval": next }),
                        "Updating device approval…".into(),
                    );
                },
            )),
            p,
        ),
        settings_row(
            "access-setting-tunnel",
            "T3 Connect",
            "Makes environments available to your other devices through T3 Connect.",
            None,
            None,
            p,
        ),
        settings_row(
            "access-setting-preview",
            "Preview tunnel",
            "Lets other devices open an environment's local servers. Off: browser tabs stream from it instead.",
            None,
            Some(switch_el_default(
                "access-setting-preview-switch".into(),
                "Preview tunnel",
                preview,
                p,
                |s: &mut AppState, _: &mut Tx| {
                    let next = !s.server_settings.preview_tunnel;
                    send_settings_update(
                        s,
                        json!({ "enablePreviewTunnel": next }),
                        "Updating preview tunnel…".into(),
                    );
                },
            )),
            p,
        ),
        settings_row(
            "access-setting-activity",
            "Publish agent activity",
            "Sends activity to mobile notifications and Live Activities. Works without T3 Connect.",
            None,
            None,
            p,
        ),
        settings_row(
            "access-setting-webhooks",
            "Hold webhooks while offline",
            "Keeps webhook requests for up to 24 hours while an environment is offline, then delivers them.",
            None,
            None,
            p,
        ),
    ];

    settings_section_with_icon(
        "access-settings-section",
        None,
        "Settings",
        Some("A change applies to every environment that is connected and allows it."),
        None,
        None,
        rows,
        p,
    )
}
