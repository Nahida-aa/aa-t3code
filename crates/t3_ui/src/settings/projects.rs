//! `/settings/projects`（对齐上游 `ProjectsSettings.tsx`）：
//! 项目范围选择、导入项目与项目列表。
//!
//! 当前客户端仍处于单连接阶段，scope 句子先按真实 `s.projects` / `s.server_info`
//! 展示「Applying settings for <Project> across <Environment>」，
//! 多环境项目分组与 checkout 轴待 environments 对齐后接入。

use aa_ui_rune::icons;
use rune::{Color, El, Tx, col, el, icon, row, text};

use crate::app::AppState;
use crate::chrome::project_tile_for;
use crate::settings::primitives::{
    SettingsSection, action_button, action_button_with_glyph, selection_color,
    settings_page_container, settings_row,
};
use crate::theme::{self, Palette};
use rune::tok::type_;

/// 对齐上游 `SettingsScopeSentence` 的「Applying settings for … across …」句子。
/// 项目与环境两轴复用同一个 `projects_menu` 构造器，避免第二份选择器实现。
fn scope_sentence(s: &AppState, p: Palette) -> El {
    let project = s
        .projects
        .iter()
        .find(|p| s.project_scope.as_deref() == Some(p.id.as_str()))
        .map(|p| p.title.as_str())
        .unwrap_or("All projects");
    let environment = if s.server_info.label.trim().is_empty() {
        "All environments"
    } else {
        s.server_info.label.as_str()
    };
    row()
        .key("settings-scope-sentence")
        .w_full()
        .gap(6.0)
        .items_center()
        .child(
            text("Applying settings for")
                .font(theme::ui_font(type_::BODY, false))
                .color(p.muted)
                .selectable(true)
                .selection_color(selection_color(p)),
        )
        .child(
            row()
                .key("settings-scope-project")
                .gap(6.0)
                .px(8.0)
                .py(4.0)
                .radius(6.0)
                .border(1.0, p.input)
                .hover(p.hover)
                .role("button")
                .label("Project scope")
                .on_press(|s: &mut AppState, _: &mut Tx| {
                    s.projects_menu_open = true;
                    s.projects_menu_anchor = "settings-scope-project";
                })
                .child(
                    text(project.to_owned())
                        .font(theme::ui_font(type_::BODY, false))
                        .color(p.fg),
                )
                .child(icon(&icons::CHEVRON_DOWN_1, 14.0).color(p.icon_muted)),
        )
        .child(
            text("across")
                .font(theme::ui_font(type_::BODY, false))
                .color(p.muted)
                .selectable(true)
                .selection_color(selection_color(p)),
        )
        .child(
            text(environment.to_owned())
                .font(theme::ui_font(type_::BODY, false))
                .color(p.fg)
                .selectable(true)
                .selection_color(selection_color(p)),
        )
}

/// 上游 `PageEmptyState` 的「Choose a project」空态 + `Add project` 按钮。
fn choose_project_empty(p: Palette) -> El {
    col()
        .key("projects-choose-empty")
        .w_full()
        .items_center()
        .gap(12.0)
        .py(48.0)
        .child(icon(&icons::FOLDER_OPEN, 32.0).color(p.icon_muted))
        .child(
            text("Choose a project")
                .font(theme::ui_font(type_::TITLE, false))
                .color(p.fg),
        )
        .child(
            text("Choose a project to manage its name, icon, checkouts and actions.")
                .font(theme::ui_font(type_::BODY, false))
                .color(p.muted),
        )
        .child(action_button_with_glyph(
            "projects-add-button",
            "Add project",
            12.0,
            p.card,
            Some(&icons::FOLDER_PLUS),
            p,
            |s: &mut AppState, _: &mut Tx| {
                s.projects_menu_open = true;
                s.projects_menu_anchor = "projects-add-button";
            },
        ))
}

/// 上游 `ImportProjectsSection`：`SettingsSection` 带 `hideTitle`，只渲染同名 `SettingsRow` + `Open`。
fn import_projects_section(s: &AppState, p: Palette) -> El {
    let env_label = if s.server_info.label.trim().is_empty() {
        "Current environment".to_owned()
    } else {
        s.server_info.label.clone()
    };
    settings_row(
        "projects-import-row",
        "Import projects and their threads",
        &env_label,
        None,
        Some(action_button(
            "projects-import-open",
            "Open",
            p,
            |s: &mut AppState, _: &mut Tx| {
                s.project_scope = None;
            },
        )),
        p,
    )
}

/// 上游 `Your projects` 列表：复用侧边栏项目图标与 `project_scope`。
fn project_list(s: &AppState, p: Palette) -> El {
    let mut list = col().key("projects-list").w_full().gap(4.0);
    for (idx, project) in s.projects.iter().enumerate() {
        let scoped = s.project_scope.as_deref() == Some(project.id.as_str());
        let id = project.id.clone();
        let threads = s
            .threads
            .iter()
            .filter(|t| t.project_id == project.id)
            .count();
        let subtitle = format!("{threads} thread{}", if threads == 1 { "" } else { "s" });
        list = list.child(
            row()
                .key(format!("projects-list-row-{idx}"))
                .w_full()
                .px(12.0)
                .py(8.0)
                .gap(10.0)
                .radius(8.0)
                .items_center()
                .fill(if scoped {
                    p.selected
                } else {
                    Color::TRANSPARENT
                })
                .hover(p.hover)
                .role("button")
                .label(project.title.clone())
                .on_press(move |s: &mut AppState, _: &mut Tx| {
                    s.project_scope = Some(id.clone());
                })
                .child(project_tile_for(s, &project.id, &project.title, 24.0))
                .child(
                    col()
                        .gap(2.0)
                        .child(
                            text(project.title.clone())
                                .font(theme::ui_font(type_::BODY, false))
                                .color(p.fg),
                        )
                        .child(
                            text(subtitle)
                                .font(theme::ui_font(type_::LABEL, false))
                                .color(p.muted),
                        ),
                )
                .child(el().grow(1.0))
                .child(if scoped {
                    icon(&icons::CHECK, 14.0).color(p.action)
                } else {
                    el()
                }),
        );
    }
    list
}

pub(crate) fn view(s: &AppState, p: Palette) -> El {
    let mut page = col()
        .key("projects-page")
        .w(super::SETTINGS_PAGE_W)
        .gap(20.0);
    page = page.child(scope_sentence(s, p));
    if s.project_scope.is_some() {
        page = page.child(action_button(
            "projects-show-all",
            "Show all projects",
            p,
            |s: &mut AppState, _: &mut Tx| {
                s.project_scope = None;
            },
        ));
    }
    page = page.child(choose_project_empty(p));
    page = page.child(import_projects_section(s, p));
    if !s.projects.is_empty() {
        page = page.child(
            SettingsSection::new("projects-your-section", "Your projects")
                .rows(vec![project_list(s, p)])
                .build(&theme::kit(&p)),
        );
    }
    settings_page_container("projects-page", page)
}
