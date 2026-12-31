//! Settings → Sharing & access（`/settings/access`）。
//!
//! 对齐 t3code `ConnectionsSettings.tsx:198-292` 的分支：
//! - 单环境（当前客户端直连单个 server，即选中状态）：`clients` + `connections`
//!   （带 `EnvironmentMachineIcon` 的环境区块，标题为环境 label / `This machine`）。
//! - 多环境且未选中：`clients` + `settings`（`AccessSettingsSection`）。
//!
//! 子模块：`clients` = `Clients` 区块，`connections` = 单环境机器区块，
//! `settings` = 跨环境开关区块。

mod clients;
mod connections;
mod settings;

use rune::{El, col};

use crate::app::AppState;
use crate::settings::{SETTINGS_PAGE_W, settings_page_container};
use crate::theme::Palette;

pub(crate) fn view(s: &AppState, p: Palette, overlays: &mut Vec<El>) -> El {
    let mut page = col()
        .key("access-page")
        .w(SETTINGS_PAGE_W)
        .gap(32.0)
        .child(clients::view(s, p, overlays));
    if s.env_catalog.targets.len() > 1 {
        page = page.child(settings::view(s, p));
    } else {
        page = page.child(connections::view(s, p));
        connections::menu(s, p, overlays);
    }
    settings_page_container("access-page", page)
}
