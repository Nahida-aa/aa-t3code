//! Settings → General：侧边栏/显示/时间格式设置。
//!
//! 按上游 [SettingsPanels.tsx:887](/home/aa/repos/ade_ls/learn_ls/t3code/apps/web/src/components/settings/SettingsPanels.tsx:887)
//! 的 `GeneralSettingsPanel` 分段：`notifications`、`sidebar`、`confirmations`、
//! `display`、`privacy`。其中 `notifications` / `confirmations` / `privacy_telemetry`
//! 为已标注的上游对齐预留模块（见各模块文档与 `docs/t3code/settings/general/`）。

pub(crate) mod confirmations;
pub(crate) mod display;
pub(crate) mod notifications;
pub(crate) mod privacy_telemetry;
pub(crate) mod sidebar;

pub(crate) use display::display_select_menu;

use rune::{El, col};

use crate::app::AppState;
use crate::settings::{SETTINGS_PAGE_W, settings_page_container};
use crate::theme::Palette;

/// t3code `GeneralSettingsPanel` 的 Sidebar 与 Display 两段
/// （[SettingsPanels.tsx:1209](/home/aa/repos/ade_ls/learn_ls/t3code/apps/web/src/components/settings/SettingsPanels.tsx:1209)）。
pub(crate) fn view(s: &AppState, p: Palette) -> El {
    settings_page_container(
        "general-page",
        col()
            .key("general-page")
            .w(SETTINGS_PAGE_W)
            .gap(32.0)
            .child(sidebar::section(s, p))
            .child(display::section(s, p)),
    )
}
