//! t3code `ConnectionsSettingsContent` 的单环境区块（`connections-environment`）。
//!
//! 对齐 `apps/web/src/components/settings/ConnectionsSettings.tsx:1185-1300`：
//! 带 `EnvironmentMachineIcon` 的 16pt 标题，标题为环境 label（无则 `This machine`），
//! 右侧 `More actions for this machine` 菜单（`EllipsisIcon`），区块内 `Version` 等行。

use rune::{El, Tx, icon, row, text};

use crate::app::AppState;
use crate::settings::{
    environments::rename_environment_dialog, selection_color, settings_row,
    settings_section_with_icon,
};
use crate::theme::{self, Palette};
use aa_ui_rune::icons;
use rune::tok::type_;
use rune_kit::{PopupItem, PopupList};

const MORE_ANCHOR: &str = "access-machine-more";

/// `More actions for this machine` 的 `EllipsisIcon` 按钮（`size="icon-xs"`）。
fn more_actions_button(p: Palette) -> El {
    row()
        .key(MORE_ANCHOR)
        .w(22.0)
        .h(22.0)
        .radius(5.0)
        .center()
        .hover(p.hover)
        .role("button")
        .label("More actions for this machine")
        .on_press(|s: &mut AppState, _: &mut Tx| {
            s.access_machine_menu_open = if s.access_machine_menu_open.is_some() {
                None
            } else {
                Some(MORE_ANCHOR.to_owned())
            };
        })
        .child(icon(&icons::ELLIPSIS_1, 14.0).color(p.icon_muted))
}

pub(crate) fn view(s: &AppState, p: Palette) -> El {
    let label = super::super::info_label(s);
    let version = if s.server_info.server_version.is_empty() {
        "Loading…".to_owned()
    } else if s.server_info.hostname.is_empty() {
        s.server_info.server_version.clone()
    } else {
        format!(
            "{} · {}",
            s.server_info.server_version, s.server_info.hostname
        )
    };
    settings_section_with_icon(
        "access-connections-section",
        Some(s.server_info.machine_kind.icon()),
        &label,
        None,
        None,
        Some(more_actions_button(p)),
        vec![settings_row(
            "access-connections-version",
            "Version",
            &version,
            None,
            None,
            p,
        )],
        p,
    )
}

/// `More actions for this machine` 的 `MenuPopup`，复用环境的 Rename 对话框。
pub(crate) fn menu(s: &AppState, p: Palette, layer: &mut Vec<El>) {
    let Some(anchor) = s.access_machine_menu_open.clone() else {
        return;
    };
    let env_id = s.server_info.environment_id.clone();
    let items = vec![
        PopupItem::new("rename", "Rename…").label_with(
            text("Rename…")
                .key("access-machine-rename")
                .font(theme::ui_font(type_::LABEL, false))
                .color(p.fg)
                .selectable(true)
                .selection_color(selection_color(p)),
        ),
    ];
    PopupList::<AppState>::new("access-machine-menu", &anchor)
        .anchored(&anchor, rune::Side::Bottom, rune::Align::End, 4.0)
        .width(220.0)
        .open(true)
        .label("More actions for this machine")
        .items(items)
        .on_choose(move |s: &mut AppState, id: &str, _: &mut Tx| {
            if id == "rename" {
                rename_environment_dialog::open_from_menu(s, &env_id);
            }
            s.access_machine_menu_open = None;
        })
        .on_close(|s: &mut AppState| s.access_machine_menu_open = None)
        .build(&crate::theme::kit(&p), layer);
}
