//! 标题栏：真实面包屑、右面板切换与窗口按钮（对齐上游 `ChatHeader` + aacode `TitleBar` 右槽）。

use crate::theme;
use aa_ui_rune::window_buttons;
use rune::tok::TextStyle;
use rune::{Cx, El, row, text};

use crate::app::{AppState, TITLEBAR_H};

use super::SidebarIconButton;
use super::caption_buttons;
use super::project_tile_for;
use super::right_panel::right_panel_toggle;
use super::sidebar_control_width;

/// 上游 `WorkspaceBreadcrumbText` 用 `text-sm font-medium`（14pt / 500）。
fn breadcrumb_font() -> TextStyle {
    theme::ui_font(TextStyle::new(14.0, 500.0), false)
}

/// 上游 `ChatHeader` 的真实面包屑：项目图标 + 项目名 `/` 当前线程标题。
/// 上游没有应用名前缀，也不使用 `projects[0]`：项目段来自当前线程自身的 `projectId`。
fn thread_breadcrumb(s: &AppState, theme: &theme::Theme) -> El {
    let t = theme.tok();
    let font = breadcrumb_font();
    let selected = s
        .selected_thread
        .as_deref()
        .and_then(|id| s.threads.iter().find(|row| row.id == id));
    let thread_title = selected
        .map(|row| row.title.as_str())
        .unwrap_or("New Thread")
        .to_owned();

    let mut crumb = row()
        .key("titlebar-breadcrumb")
        .min_w(0.0)
        .grow(1.0)
        .items_center()
        .gap(12.0);

    if let Some(thread) = selected {
        let project_title = s
            .projects
            .iter()
            .find(|p| p.id == thread.project_id)
            .map(|p| p.title.as_str())
            .filter(|title| !title.is_empty())
            .unwrap_or(thread.project_title.as_str())
            .to_owned();
        if !project_title.is_empty() {
            crumb = crumb
                .child(
                    row()
                        .key("titlebar-breadcrumb-project")
                        .min_w(0.0)
                        .items_center()
                        .gap(6.0)
                        .shrink()
                        .child(project_tile_for(
                            s,
                            &thread.project_id,
                            &project_title,
                            14.0,
                        ))
                        .child(
                            text(project_title)
                                .font(font)
                                .color(t.text_secondary)
                                .truncate()
                                .min_w(0.0),
                        ),
                )
                .child(
                    text("/")
                        .key("titlebar-breadcrumb-separator")
                        .font(font)
                        .color(theme.palette.icon_muted)
                        .shrink(),
                );
        }
    }

    crumb.child(
        text(thread_title)
            .key("titlebar-breadcrumb-current")
            .font(font)
            .color(t.text)
            .truncate()
            .min_w(0.0)
            .grow(1.0),
    )
}

/// 上游 `PanelLayoutControls` 的线程详情切换按钮（`SquareMenuIcon`，16pt）。
/// 复用面板切换按钮的唯一构造器 `sidebar_icon_button`，与 `right-panel-toggle` 同源。
fn thread_details_toggle(s: &AppState, cx: &Cx<AppState>, theme: &theme::Theme) -> El {
    let (viewport_w, viewport_h) = cx.window_size();
    let inline = crate::chat::thread_details::is_inline_mode(s, viewport_w, viewport_h);
    SidebarIconButton {
        key: "titlebar-thread-details-toggle",
        glyph: &aa_ui_rune::icons::SQUARE_MENU,
        label: "切换线程详情",
        help: "Toggle thread details panel",
        size_px: None,
    }
    .build(
        theme.sidebar,
        &theme.palette,
        crate::chat::thread_details::is_open(s, inline),
        move |s, _| {
            crate::chat::thread_details::toggle_open(
                s,
                crate::chat::thread_details::is_inline_mode(s, viewport_w, viewport_h),
            )
        },
    )
}

/// 标题栏：对齐上游 `PanelLayoutControls` 的右槽（线程详情 → 右面板 → 窗口按钮）。
/// 右面板展开时隐藏右槽与右侧窗口按钮（由右面板 header 接管）。
pub(crate) fn titlebar(s: &AppState, cx: &Cx<AppState>, theme: &theme::Theme) -> El {
    let t = theme.tok();
    // 右面板关闭时标题栏右侧为 [线程详情][右面板切换][右侧窗口按钮]；展开时移入右面板 header。
    let mut trailing = Vec::new();
    if !s.right_panel_open {
        trailing.push(thread_details_toggle(s, cx, theme));
        trailing.push(right_panel_toggle(s, theme));
        trailing.extend(caption_buttons(s, theme, true));
    }
    row()
        .key("titlebar")
        .w_full()
        .h(TITLEBAR_H)
        .fill(t.bg)
        .window_drag()
        .items_center()
        .pl(if s.sidebar_open {
            8.0
        } else {
            sidebar_control_width(s) + 8.0
        })
        .pr(if s.right_panel_open {
            4.0
        } else {
            window_buttons::side_width(s.window_control_layout, true) + 4.0
        })
        .gap(6.0)
        .child(thread_breadcrumb(s, theme))
        .children(trailing)
}
