//! 标题栏：面包屑、右面板切换与窗口按钮（对齐 aacode `TitleBar` 右槽）。

use crate::theme;
use aa_ui_rune::{icons, window_buttons};
use rune::tok::type_;
use rune::{Cx, El, el, row, text};

use crate::app::{AppState, TITLEBAR_H, persist_ui};

use super::right_panel::right_panel_toggle;
use super::{caption_buttons, sidebar_icon_button};

/// 标题栏：参考 aacode `TitleBar` 的右槽（状态文字 → 右面板切换 → 右侧窗口按钮）。
/// 右面板展开时隐藏右槽与右侧窗口按钮（由右面板 header 接管）。
pub(crate) fn titlebar(s: &AppState, _cx: &Cx<AppState>, theme: &theme::Theme) -> El {
    let t = theme.tok();
    let thread_title = s
        .selected_thread
        .as_deref()
        .and_then(|id| s.threads.iter().find(|row| row.id == id))
        .map(|row| row.title.as_str())
        .unwrap_or("New Thread")
        .to_owned();
    let st = theme.sidebar;
    // aacode：右面板关闭时标题栏右侧为 [右面板切换][右侧窗口按钮]；展开时移入右面板 header。
    let mut trailing = Vec::new();
    if !s.right_panel_open {
        trailing.push(right_panel_toggle(s, theme));
        trailing.extend(caption_buttons(s, theme, true));
    }
    let bar = row()
        .key("titlebar")
        .w_full()
        .h(TITLEBAR_H)
        .fill(t.bg)
        .window_drag()
        .items_center()
        .pl(8.0)
        .pr(if s.right_panel_open {
            4.0
        } else {
            window_buttons::side_width(s.window_control_layout, true) + 4.0
        })
        .gap(6.0);
    let mut bar = bar;
    if !s.sidebar_open {
        // 侧边栏折叠时 sidebar-topbar 不挂载，左侧窗口按钮由 titlebar 接管。
        let left_controls = caption_buttons(s, theme, false);
        if !left_controls.is_empty() {
            bar = bar.children(left_controls).child(el().w(4.0));
        }
        bar = bar.child(sidebar_icon_button(
            "sidebar-expand",
            &icons::THREADS_SIDEBAR_LEFT_CLOSED,
            "展开侧边栏",
            "展开侧边栏",
            st,
            &theme.palette,
            |s, _| {
                s.sidebar_open = true;
                persist_ui(s);
            },
        ));
    }
    bar = bar.child(
        text("aa-t3code")
            .font(theme::ui_font(type_::LABEL, false))
            .color(t.text_secondary),
    );
    if s.settings_open {
        return bar
            .child(
                text("/")
                    .font(theme::ui_font(type_::LABEL, false))
                    .color(t.text_secondary.alpha(0.6)),
            )
            .child(
                text("Settings")
                    .font(theme::ui_font(type_::LABEL, false))
                    .color(t.text),
            )
            .child(el().grow(1.0))
            .children(trailing.clone());
    }
    if !s.projects.is_empty() {
        bar = bar
            .child(
                text("/")
                    .font(theme::ui_font(type_::LABEL, false))
                    .color(t.text_secondary.alpha(0.6)),
            )
            .child(
                text(s.projects[0].title.clone())
                    .font(theme::ui_font(type_::LABEL, false))
                    .color(t.text_secondary),
            );
    }
    bar = bar
        .child(
            text("/")
                .font(theme::ui_font(type_::LABEL, false))
                .color(t.text_secondary.alpha(0.6)),
        )
        .child(
            text(thread_title)
                .font(theme::ui_font(type_::LABEL, false))
                .color(t.text),
        )
        .child(el().grow(1.0))
        .children(trailing);
    bar
}
