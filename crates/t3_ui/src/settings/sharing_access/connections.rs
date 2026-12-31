//! t3code `ConnectionsSettingsContent` 的单环境区块（`connections-environment`）。
//!
//! 对齐 `apps/web/src/components/settings/ConnectionsSettings.tsx:1185-1285`：
//! 带 `EnvironmentMachineIcon` 的 16pt 标题，标题为环境 label（无则 `This machine`），
//! 右侧 `More actions for this machine` 按钮（`ghost-muted` `size="icon-xs"` +
//! `EllipsisIcon`），菜单含 `Pin`/`Unpin`、`<EnvironmentIconMenu />`、`Rename…`；
//! 区块内 `Version` 行显示 `serverVersion · displayUrl`。

use rune::{El, Tx, icon, row};

use crate::app::{AppState, persist_env_catalog};
use crate::settings::{
    SettingsMenu, SettingsSection, environments::rename_environment_dialog, send_settings_update,
    settings_row,
};
use crate::shared::environment_machine_icon::{EnvironmentKind, EnvironmentMachineIcon};
use crate::theme::{self, Palette};
use aa_ui_rune::icons;
use rune_kit::{Menu, MenuEntry, MenuItem, Placement};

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
                Some(SettingsMenu::MachineMore { .. }) => None,
                _ => Some(SettingsMenu::MachineMore { icon_open: false }),
            };
        })
        .child(icon(&icons::ELLIPSIS_1, 14.0).color(p.icon_muted))
}

/// `ConnectionsSettings.tsx:1243-1285` 的 `Version` 行描述：
/// `[serverVersion, displayUrl].filter(Boolean).join(" · ") || "Loading…"`。
pub(crate) fn version_description(server_version: &str, display_url: &str) -> String {
    let mut parts = Vec::new();
    if !server_version.is_empty() {
        parts.push(server_version);
    }
    if !display_url.is_empty() {
        parts.push(display_url);
    }
    if parts.is_empty() {
        "Loading…".to_owned()
    } else {
        parts.join(" · ")
    }
}

/// 对齐 `connectionCatalogDisplayUrl` 的 `PrimaryConnectionTarget` 分支：`httpBaseUrl`。
/// catalog 存的是 HTTP base URL；旧文档回退到从 `s.server_url`（WS URL）还原。
fn display_url(s: &AppState) -> String {
    crate::settings::environments::environment_entries(s)
        .into_iter()
        .find(|entry| entry.target.environment_id() == s.server_info.environment_id)
        .and_then(|entry| {
            t3_client::connection::presentation::connection_catalog_display_url(&entry)
        })
        .filter(|url| !url.is_empty() && !url.starts_with("ws"))
        .unwrap_or_else(|| t3_protocol::http_base_url(&s.server_url))
}

pub(crate) fn view(s: &AppState, p: Palette, layer: &mut Vec<El>) -> El {
    let label = super::super::info_label(s);
    let version = version_description(&s.server_info.server_version, &display_url(s));
    SettingsSection::new("access-connections-section", &label)
        .icon(s.server_info.machine_kind.icon())
        .header_action(menu_trigger(s, p, layer))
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

/// `Menu` + `EnvironmentIconMenu` 的 `MenuSub` / `MenuRadioGroup`
/// （`ConnectionsSettings.tsx:1205-1240`、`EnvironmentIconPicker.tsx:27-88`）。
fn menu_trigger(s: &AppState, p: Palette, layer: &mut Vec<El>) -> El {
    let Some(SettingsMenu::MachineMore { icon_open }) = &s.settings_menu else {
        return more_actions_button(p);
    };
    let k = theme::kit(&p);
    let env_id = s.server_info.environment_id.clone();
    let known = s.env_catalog.is_pinned(&env_id);
    // primary 也作为派生 entry 存在（`environment_entries`），当前环境总有 access entry。
    let in_catalog = !env_id.is_empty();
    let mut items = Vec::new();
    // 上游仅在 `accessEnvironment` 存在时显示 Pin/Unpin；当前环境即 catalog 中的本机目标。
    if in_catalog {
        let (id, label, glyph) = if known {
            ("unpin", "Unpin", &icons::PIN_OFF)
        } else {
            ("pin", "Pin", &icons::PIN)
        };
        let env_id = env_id.clone();
        items.push(
            MenuItem::new(label)
                .key(format!("access-machine-menu-option-{id}"))
                .icon(glyph)
                .on_select(move |s: &mut AppState| {
                    s.env_catalog.set_pinned(&env_id, id == "pin");
                    persist_env_catalog(s);
                    s.settings_menu = None;
                }),
        );
    }
    let detected = s.server_info.detected_machine_kind;
    let resolved = s.server_info.machine_kind;
    let icon_entries = EnvironmentKind::ALL
        .iter()
        .map(|kind| {
            let suffix = if Some(*kind) == detected {
                Some(if detected.is_some() {
                    "detected"
                } else {
                    "default"
                })
            } else {
                None
            };
            let id = kind.as_setting_str().unwrap_or("desktop").to_owned();
            let mut item = MenuItem::new(kind.label())
                .key(format!("access-machine-icon-menu-option-{id}"))
                .lead(EnvironmentMachineIcon::new(*kind).build(&k))
                // 上游 MenuRadioItem 用 data-checked:bg-foreground/[0.08] 表示选中，
                // 不渲染 radio 圆点；MenuItem::selected 实现同款持久背景填充。
                .selected(*kind == resolved);
            if let Some(suffix) = suffix {
                // 上游 `EnvironmentIconPicker.tsx:74-80` 把 `detected` / `default`
                // 作为同行右侧的 muted 小字；`MenuItem::description` 会换行，
                // `shortcut` 在同一行单选指示器左侧渲染纯文本。
                item = item.shortcut(suffix);
            }
            let item = item.on_select(move |s: &mut AppState| {
                let value = if Some(kind) == s.server_info.detected_machine_kind.as_ref() {
                    serde_json::Value::Null
                } else {
                    serde_json::json!(id)
                };
                send_settings_update(
                    s,
                    serde_json::json!({ "environmentIcon": value }),
                    "Updating machine icon…".to_owned(),
                );
                s.settings_menu = None;
            });
            MenuEntry::item(item)
        })
        .collect::<Vec<_>>();
    items.push(
        MenuItem::new("Icon")
            .key("access-machine-menu-option-icon")
            .lead(EnvironmentMachineIcon::new(s.server_info.machine_kind).build(&k))
            .submenu(icon_entries, *icon_open)
            .on_submenu(|s: &mut AppState, open| {
                if let Some(SettingsMenu::MachineMore { icon_open }) = &mut s.settings_menu {
                    *icon_open = open;
                }
            }),
    );
    let env_id_for_rename = env_id.clone();
    items.push(
        MenuItem::new("Rename…")
            .key("access-machine-menu-option-rename")
            .icon(&icons::PENCIL)
            .on_select(move |s: &mut AppState| {
                rename_environment_dialog::open_from_menu(s, &env_id_for_rename);
                s.settings_menu = None;
            }),
    );
    let mut menu = Menu::new("access-machine-menu")
        .trigger(more_actions_button(p))
        .placement(Placement::BottomEnd)
        .selected_fill(p.fg.alpha(0.08))
        .open(true)
        .on_close(|s: &mut AppState| s.settings_menu = None);
    for entry in items {
        menu = menu.item(entry);
    }
    menu.build(&theme::kit(&p), layer)
}

#[cfg(test)]
mod tests {
    use super::version_description;

    #[test]
    fn version_description_joins_server_version_and_display_url() {
        assert_eq!(
            version_description("1.2.3", "http://127.0.0.1:13773"),
            "1.2.3 · http://127.0.0.1:13773"
        );
        assert_eq!(version_description("1.2.3", ""), "1.2.3");
        assert_eq!(
            version_description("", "http://127.0.0.1:13773"),
            "http://127.0.0.1:13773"
        );
        assert_eq!(version_description("", ""), "Loading…");
    }
}
