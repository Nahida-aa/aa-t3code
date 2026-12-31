//! t3code `SidebarProjectScopeMenu`：锚定在 Projects 按钮下方的弹出菜单。

use aa_ui_rune::icons;
use rune::{Align, Color, El, Side, Tx, el, icon, row, text};
use rune_kit::{PopupItem, PopupList};

use crate::app::{AppState, select_project_scope};
use crate::theme::Theme;

use crate::chrome::project_tile;

/// t3code `SidebarProjectScopeMenu`：锚定在 Projects 按钮下方的弹出菜单。
/// `baseKeys` 顺序为 Add project、All projects、各项目（含 monogram 与选中标记）。
pub(crate) fn projects_menu(s: &AppState, theme: &Theme, layer: &mut Vec<El>) {
    if !s.projects_menu_open {
        return;
    }
    let check = icon(&icons::CHECK, 12.0).color(Color::WHITE);
    let mut items = vec![
        PopupItem::new("add-project", "Add project")
            .label_with(text("Add project").key("projects-menu-item-add"))
            .leading(icon(&icons::FOLDER_PLUS, 16.0).color(Color::WHITE)),
        PopupItem::new("all", "All projects")
            .selected(s.project_scope.is_none())
            .label_with(text("All projects").key("projects-menu-item-all"))
            .leading(
                row()
                    .size(16.0, 16.0)
                    .center()
                    .child(icon(&icons::FOLDER_1, 16.0).color(Color::WHITE))
                    .child(
                        el().key("projects-menu-all-check")
                            .pin(Some(11.0), Some(11.0), None, None)
                            .size(8.0, 8.0)
                            .radius(4.0)
                            .fill(if s.project_scope.is_none() {
                                theme.palette.action
                            } else {
                                Color::TRANSPARENT
                            }),
                    ),
            ),
    ];
    for (idx, project) in s.projects.iter().enumerate() {
        let selected = s.project_scope.as_deref() == Some(project.id.as_str());
        items.push(
            PopupItem::new(project.id.clone(), project.title.clone())
                .selected(selected)
                .label_with(
                    text(project.title.clone())
                        .key(format!("projects-menu-project-{idx}"))
                        .selectable(true),
                )
                .leading(project_tile(project, 16.0))
                .trailing(if selected { check.clone() } else { el() }),
        );
    }
    let anchor = s.projects_menu_anchor;
    PopupList::<AppState>::new("projects-menu", anchor)
        .anchored(anchor, Side::Bottom, Align::Start, 4.0)
        .width(260.0)
        .max_height(320.0)
        .open(true)
        .label("Projects")
        .items(items)
        .on_choose(|s: &mut AppState, id: &str, _: &mut Tx| {
            if id != "add-project" {
                select_project_scope(s, id);
            } else {
                s.projects_menu_open = false;
                s.projects_menu_anchor = "sidebar-projects";
            }
        })
        .on_close(|s: &mut AppState| {
            s.projects_menu_open = false;
            s.projects_menu_anchor = "sidebar-projects";
        })
        .build(&crate::theme::kit(&theme.palette), layer);
}
