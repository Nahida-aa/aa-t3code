//! t3code `ConnectionsSettingsContent` 的单环境区块（`connections-environment`）。
//!
//! 对齐 `apps/web/src/components/settings/ConnectionsSettings.tsx:1185-1240`：
//! 带 `EnvironmentMachineIcon` 的 16pt 标题，标题为环境 label（无则 `This machine`），
//! 右侧 `More actions for this machine` 按钮（`ghost-muted` `size="icon-xs"` +
//! `EllipsisIcon`），菜单含 `Pin`/`Unpin` 与 `Rename…`；区块内 `Version` 行。

use rune::{El, Tx, icon, row};

use crate::app::{AppState, persist_env_catalog};
use crate::settings::{
    SettingsMenu, SettingsSection, environments::rename_environment_dialog, settings_row,
};
use crate::theme::{self, Palette};
use aa_ui_rune::icons;
use rune_kit::{PopupItem, PopupList};

const MORE_ANCHOR: &str = "access-machine-more";

/// `Button variant="ghost-muted" size="icon-xs"` + `EllipsisIcon size-3.5`
/// （`ConnectionsSettings.tsx:1203-1213`）。
fn more_actions_button(p: Palette) -> El {
    row()
        .key(MORE_ANCHOR)
        .w(22.0)
        .h(22.0)
        .radius(6.0)
        .center()
        .hover(p.hover)
        .role("button")
        .label("More actions for this machine")
        .on_press(|s: &mut AppState, _: &mut Tx| {
            s.settings_menu = match &s.settings_menu {
                Some(SettingsMenu::MachineMore { anchor }) if anchor == MORE_ANCHOR => None,
                _ => Some(SettingsMenu::MachineMore {
                    anchor: MORE_ANCHOR.to_owned(),
                }),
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
    SettingsSection::new("access-connections-section", &label)
        .icon(s.server_info.machine_kind.icon())
        .header_action(more_actions_button(p))
        .rows(vec![settings_row(
            "access-connections-version",
            "Version",
            &version,
            None,
            None,
            p,
        )])
        .build(&theme::kit(&p))
}

/// `More actions for this machine` 的 `MenuPopup`（`Pin`/`Unpin` + `Rename…`）。
pub(crate) fn menu(s: &AppState, p: Palette, layer: &mut Vec<El>) {
    let Some(SettingsMenu::MachineMore { anchor }) = s.settings_menu.clone() else {
        return;
    };
    let env_id = s.server_info.environment_id.clone();
    let known = s.env_catalog.is_pinned(&env_id);
    let in_catalog = s
        .env_catalog
        .targets
        .iter()
        .any(|target| target.environment_id == env_id);
    let mut items = Vec::new();
    // 上游仅在 `accessEnvironment` 存在时显示 Pin/Unpin；当前环境即 catalog 中的本机目标。
    if in_catalog {
        let (id, label, glyph) = if known {
            ("unpin", "Unpin", &icons::PIN_OFF)
        } else {
            ("pin", "Pin", &icons::PIN)
        };
        items.push(PopupItem::new(id, label).leading(icon(glyph, 14.0).color(p.icon_muted)));
    }
    items.push(
        PopupItem::new("rename", "Rename…").leading(icon(&icons::PENCIL, 14.0).color(p.icon_muted)),
    );
    PopupList::<AppState>::new("access-machine-menu", &anchor)
        .anchored(&anchor, rune::Side::Bottom, rune::Align::End, 4.0)
        .width(220.0)
        .open(true)
        .label("More actions for this machine")
        .items(items)
        .on_choose(move |s: &mut AppState, id: &str, _: &mut Tx| {
            if id == "pin" || id == "unpin" {
                s.env_catalog.set_pinned(&env_id, id == "pin");
                persist_env_catalog(s);
            } else if id == "rename" {
                rename_environment_dialog::open_from_menu(s, &env_id);
            }
            s.settings_menu = None;
        })
        .on_close(|s: &mut AppState| s.settings_menu = None)
        .build(&theme::kit(&p), layer);
}
