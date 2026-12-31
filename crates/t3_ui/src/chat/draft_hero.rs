//! 空会话欢迎区（对齐上游 `DraftHeroHeadline` / `DraftHeroProjectHeading`）。
//!
//! 上游 `DraftHeroHeadline.tsx:78-285` 在无时间线时显示居中标题：
//! - 已选定项目：`What should we build in <project>?`（项目名 medium + 可点击选择器）；
//! - 有项目但未选定：`<project picker> to start`；
//! - 无项目：`Add a project to start`。
//!
//! 本客户端以 `s.project_scope` / 单项目作为 `activeProjectRef` 的就近来源，
//! 项目选择器复用侧边栏的 `projects_menu`（通过动态 anchor）。

use rune::{El, TextStyle, Tx, col, row, text};

use crate::app::{AppState, select_project_scope};
use crate::theme;

const HEADING_SIZE: f32 = 30.0; // 上游 text-3xl（sm+，proof 视口 1200pt）
const BODY_SIZE: f32 = 14.0; // 上游 text-sm

pub(crate) fn draft_hero(s: &AppState, theme: &theme::Theme) -> El {
    let t = theme.tok();
    let heading_font = theme::ui_font(TextStyle::new(HEADING_SIZE, 400.0), false);
    let medium_font = theme::ui_font(TextStyle::new(HEADING_SIZE, 500.0), false);
    let body_font = theme::ui_font(TextStyle::new(BODY_SIZE, 400.0), false);

    let active = s
        .project_scope
        .as_deref()
        .and_then(|id| s.projects.iter().find(|p| p.id == id))
        .or_else(|| (s.projects.len() == 1).then(|| s.projects.first().unwrap()));

    let mut hero = col()
        .key("draft-hero")
        .w_full()
        .grow(1.0)
        .items_center()
        .justify_center()
        .gap(8.0);

    let heading = if let Some(project) = active {
        let title = project.title.clone();
        row()
            .key("draft-hero-heading")
            .items_center()
            .justify_center()
            .gap(8.0)
            .child(
                text("What should we build in")
                    .font(heading_font)
                    .color(t.text),
            )
            .child(
                text(format!("{title}?"))
                    .key("draft-hero-project")
                    .font(medium_font)
                    .color(t.text)
                    .role("button")
                    .label("Choose a project")
                    .on_press(|s: &mut AppState, _: &mut Tx| {
                        s.projects_menu_anchor = "draft-hero-project";
                        s.projects_menu_open = true;
                    }),
            )
    } else if !s.projects.is_empty() {
        row()
            .key("draft-hero-heading")
            .items_center()
            .justify_center()
            .gap(8.0)
            .child(
                text("Choose a project")
                    .key("draft-hero-project")
                    .font(medium_font)
                    .color(t.text)
                    .role("button")
                    .label("Choose a project")
                    .on_press(|s: &mut AppState, _: &mut Tx| {
                        s.projects_menu_anchor = "draft-hero-project";
                        s.projects_menu_open = true;
                    }),
            )
            .child(text("to start").font(heading_font).color(t.text))
    } else {
        text("Add a project to start")
            .key("draft-hero-heading")
            .font(heading_font)
            .color(t.text)
            .role("button")
            .label("Add a project")
            .on_press(|s: &mut AppState, _: &mut Tx| {
                s.projects_menu_anchor = "draft-hero-project";
                s.projects_menu_open = true;
            })
    };
    hero = hero.child(heading);

    if active.is_some() {
        hero = hero.child(
            text("or start without a project")
                .key("draft-hero-without-project")
                .font(body_font)
                .color(t.text_secondary)
                .role("button")
                .label("Start without a project")
                .on_press(|s: &mut AppState, _: &mut Tx| {
                    select_project_scope(s, "all");
                }),
        );
    }
    hero
}
