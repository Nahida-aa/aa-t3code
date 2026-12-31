//! Settings → Appearance：主题、外观对比度与 Typography。
//!
//! 按上游 [AppearanceSettingsPanel.tsx:161](/home/aa/repos/ade_ls/learn_ls/t3code/apps/web/src/components/settings/AppearanceSettingsPanel.tsx:161)
//! 拆为 `themes`（内含 `color_scheme` + `Themes` 两个 `<h3>` 子标题）、`interface`、`typography` 三段。

pub(crate) mod color_scheme;
pub(crate) mod font_picker;
pub(crate) mod interface;
pub(crate) mod themes;
pub(crate) mod typography;

use rune::{El, col};

use crate::app::AppState;
use crate::settings::{SETTINGS_PAGE_W, settings_page_container};
use crate::theme::{self, Palette};

/// t3code `AppearanceSettingsPanel` 的三段设置：Colors & themes、Interface、Typography。
pub(crate) fn view(
    s: &AppState,
    p: Palette,
    resolved_appearance: theme::Appearance,
    overlays: &mut Vec<El>,
) -> El {
    settings_page_container(
        "appearance-page",
        col()
            .key("appearance-page")
            .w(SETTINGS_PAGE_W)
            .gap(32.0)
            .child(themes::section(s, p, resolved_appearance))
            .child(interface::section(s, p))
            .child(typography::section(s, p, overlays)),
    )
}
