//! Providers → Advanced：对齐 t3code `/settings/providers` 的 provider 自动更新开关。

use rune::{El, Tx};

use crate::app::AppState;
use crate::settings::primitives::{settings_row, settings_section, switch_el_default};
use crate::theme::Palette;

use super::send_settings_update;

pub(crate) fn view(s: &AppState, p: Palette) -> El {
    let enabled = s.provider_snapshot.auto_update_providers;
    settings_section(
        "providers-advanced-section",
        "Advanced",
        None,
        vec![settings_row(
            "provider-auto-update",
            "Automatically update provider CLIs",
            "Install newer provider CLIs when no agent is working. Needs provider update checks; pinned or manually installed CLIs are left alone.",
            None,
            Some(switch_el_default(
                "provider-auto-update-switch".into(),
                "Automatically update provider CLIs",
                enabled,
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
        )],
        p,
    )
    .key("providers-advanced")
}
