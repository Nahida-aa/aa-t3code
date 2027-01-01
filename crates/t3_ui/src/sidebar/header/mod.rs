//! 侧边栏头部：顶栏拖拽区、搜索/Projects/New Thread 一行、项目范围 chip 与 Projects 菜单。
//!
//! 对齐 t3code `Sidebar.tsx` 顶部区域；窗口左侧按钮与 SidebarTrigger 由
//! `crate::chrome::sidebar_control_overlay` 固定绘制在窗口 root 顶层，不在此处。

pub(crate) mod projects_menu;

use aa_ui_rune::icons;
use rune::tok::type_;
use rune::{Color, El, TextStyle, Tx, el, icon, oklch, row, text, text_input};

use crate::app::{AppState, ProjectRow, TITLEBAR_H, start_new_thread};
use crate::chrome::project_tile;
use crate::theme;

/// 顶栏拖拽区域（高 `TITLEBAR_H`）；左侧窗口按钮由 root 顶层 `sidebar-control` overlay 绘制。
pub(crate) fn topbar() -> El {
    row()
        .key("sidebar-topbar")
        .w_full()
        .h(TITLEBAR_H)
        .window_drag()
}

/// t3code `Sidebar.tsx` 项目范围 chip：位于搜索行下方，点击清除项目筛选。
pub(crate) fn project_scope_chip(
    s: &AppState,
    st: theme::SidebarStyle,
    palette: &theme::Palette,
    dark: bool,
    visible_count: usize,
    max_w: f32,
) -> Option<El> {
    let scope = s.project_scope.as_deref()?;
    let project = s.projects.iter().find(|p| p.id == scope)?;
    if visible_count == 0 {
        return None;
    }
    let fill = if dark {
        palette.input.alpha(0.32)
    } else {
        palette.surface_overlay
    };
    let hover = if dark {
        palette.input.alpha(0.64)
    } else {
        palette.accent.alpha(0.5)
    };
    let icon_color = palette.muted;
    // 上游 `Sidebar.tsx:3937-3962`：Button `variant="outline" size="xs"`（h-7 / radius 6 / px 2）。
    let chip = row()
        .key("sidebar-project-scope-chip")
        .h(28.0)
        .max_w(max_w)
        .px(8.0)
        .gap(6.0)
        .radius(6.0)
        .items_center()
        .border(1.0, palette.input)
        .fill(fill)
        .hover(hover)
        .press(st.active)
        .role("button")
        .label("Show all projects")
        .help("Show all projects")
        .on_press(|s: &mut AppState, _: &mut Tx| {
            crate::app::select_project_scope(s, "all");
        })
        .child(icon(&icons::LIST_FILTER, 16.0).color(icon_color))
        .child(
            text(project.title.clone())
                .key("sidebar-project-scope-name")
                .font(theme::ui_font(type_::LABEL, false))
                .color(palette.fg)
                .truncate()
                .shrink()
                .min_w(0.0),
        )
        .child(icon(&icons::X, 16.0).color(icon_color));
    Some(
        row()
            .key("sidebar-project-scope-row")
            .w_full()
            .px(8.0)
            .pt(4.0)
            .child(chip),
    )
}

pub(crate) fn search_row(s: &AppState, st: theme::SidebarStyle) -> El {
    let query = s.sidebar_search.text.to_lowercase();
    // 上游 `SidebarThreadHeader.tsx:67-68`：h-8 px-2 gap-2 rounded-md text-sm font-medium；
    // 搜索图标用 `--sidebar-icon-color`（muted 与 sidebar 底色 85:15 混色）。
    let icon_color = st.muted.mix(st.bg, 0.15);
    let mut search = row()
        .key("sidebar-search")
        .grow(1.0)
        .h(32.0)
        .min_w(0.0)
        .px(8.0)
        .gap(8.0)
        .radius(6.0)
        .items_center()
        .fill(Color::TRANSPARENT)
        .hover(st.hover)
        .child(icon(&icons::SEARCH, 16.0).color(icon_color))
        .child(
            text_input(&s.sidebar_search, TextStyle::new(14.0, 500.0))
                .key("sidebar-search-input")
                .single_line()
                .grow(1.0)
                .min_w(0.0)
                .color(st.fg)
                .placeholder("Search", st.muted)
                .label("Search threads")
                .on_edit(|s: &mut AppState| &mut s.sidebar_search),
        );
    if !query.is_empty() {
        search = search.child(
            row()
                .key("sidebar-search-clear")
                .w(20.0)
                .h(20.0)
                .radius(4.0)
                .center()
                .hover(st.hover)
                .role("button")
                .label("清除搜索")
                .on_press(|s: &mut AppState, _: &mut Tx| {
                    s.sidebar_search.text.clear();
                    s.sidebar_search.set_caret(0);
                })
                .child(icon(&icons::X, 12.0).color(st.muted)),
        );
    }

    let scoped: Vec<&ProjectRow> = match s.project_scope.as_deref() {
        Some(id) => s.projects.iter().filter(|p| p.id == id).collect(),
        None => Vec::new(),
    };
    let mut projects_btn = row()
        .key("sidebar-projects")
        .size(28.0, 28.0)
        .radius(6.0)
        .center()
        .hover(st.hover)
        .press(st.active)
        .role("button")
        .label("Projects")
        .help("Projects")
        .on_press(|s: &mut AppState, _: &mut Tx| {
            s.projects_menu_anchor = "sidebar-projects";
            s.projects_menu_open = !s.projects_menu_open;
        });
    if scoped.len() > 1 {
        // 上游 `SidebarProjectScopeMenu.tsx:284-300`：最多两个 `size-3.5` 图标，
        // 第二个 `-ml-1 rounded-[25%] bg-sidebar ring-2 ring-sidebar`（总宽 14 + 10 = 24pt）。
        projects_btn = projects_btn.child(
            row()
                .size(24.0, 16.0)
                .child(project_tile(scoped[0], 14.0).pin(Some(0.0), Some(0.0), None, None))
                .child(project_tile(scoped[1], 14.0).border(2.0, st.bg).pin(
                    Some(10.0),
                    Some(0.0),
                    None,
                    None,
                )),
        );
    } else if let Some(project) = scoped.first() {
        projects_btn = projects_btn.child(project_tile(project, 16.0));
    } else {
        projects_btn = projects_btn.child(icon(&icons::LIST_FILTER, 16.0).color(icon_color));
    }
    if !scoped.is_empty() {
        // 上游 `SidebarProjectScopeMenu.tsx:315-320`：top-1 right-1 size-1.5 + ring-2 ring-sidebar。
        projects_btn = projects_btn.child(
            el().key("sidebar-projects-dot")
                .pin(Some(16.0), Some(2.0), None, None)
                .size(10.0, 10.0)
                .radius(5.0)
                .border(2.0, st.bg)
                .fill(oklch(0.75, 0.14, 75.0)),
        );
    }

    let new_thread_btn = row()
        .key("sidebar-new-thread")
        .size(28.0, 28.0)
        .radius(6.0)
        .center()
        .hover(st.hover)
        .press(st.active)
        .role("button")
        .label("New Thread")
        .help("新建会话")
        .on_press(|s: &mut AppState, _: &mut Tx| start_new_thread(s))
        .child(icon(&icons::SQUARE_PEN_1, 16.0).color(icon_color));

    let mut header = row()
        .key("sidebar-search-row")
        .w_full()
        .h(32.0)
        .px(8.0)
        .gap(4.0)
        .items_center()
        .child(search);
    // 上游 `SidebarThreadHeader.tsx:96`：`{hasProjects ? projectScope : null}`。
    if !s.projects.is_empty() {
        header = header.child(projects_btn);
    }
    header.child(new_thread_btn)
}
