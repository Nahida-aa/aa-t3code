//! t3code `AccessClientsSettings`：`Clients` 区块。
//!
//! 对齐 `apps/web/src/components/settings/AccessClientsSettings.tsx:179-271`：
//! 标题 `Clients`、说明 `Every device and browser that can connect, and when each
//! environment last saw it.`。表格、配对链接与撤销对话框依赖尚未接线的
//! access / pairing 协议，见 `docs/t3code/settings/sharing_access/todo.md`。

use rune::El;

use crate::app::AppState;
use crate::settings::{settings_row, settings_section_with_icon};
use crate::theme::Palette;

pub(crate) fn view(s: &AppState, p: Palette, _overlays: &mut Vec<El>) -> El {
    settings_section_with_icon(
        "access-clients-section",
        None,
        "Clients",
        Some("Every device and browser that can connect, and when each environment last saw it."),
        None,
        None,
        vec![settings_row(
            "access-clients-empty",
            &super::super::info_label(s),
            "Waiting for access list from the environment.",
            None,
            None,
            p,
        )],
        p,
    )
}
