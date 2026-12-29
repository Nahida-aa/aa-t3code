//! 右面板：固定标题栏、切换按钮与可拖拽宽度。

use crate::theme;
use aa_ui_rune::icons;
use rune::tok::type_;
use rune::{Color, Cursor, Drag, El, Phase, Tx, col, el, row, text};

use crate::app::{AppState, TITLEBAR_H, persist_ui};

use super::{caption_buttons, sidebar_icon_button};

/// 与 `sidebar-toggle` 共用 `sidebar_icon_button`，保证尺寸/配色永不漂移。
pub(crate) fn right_panel_toggle(s: &AppState, theme: &theme::Theme) -> El {
    let glyph = if s.right_panel_open {
        &icons::SIDEBAR_RIGHT_OPEN
    } else {
        &icons::SIDEBAR_RIGHT_CLOSED
    };
    sidebar_icon_button(
        "right-panel-toggle",
        glyph,
        "切换右面板",
        "切换右面板",
        theme.sidebar,
        |s, _| s.right_panel_open = !s.right_panel_open,
    )
}

/// aacode `RightSidebar`：展开后右侧切换按钮与右侧窗口按钮移入面板 header，
/// 标题栏隐藏右侧窗口按钮（`hide_right_controls`）。
pub(crate) fn right_panel(s: &AppState, theme: &theme::Theme) -> El {
    let t = theme.tok();
    let mut header = row()
        .key("right-panel-header")
        .w_full()
        .h(TITLEBAR_H)
        .px(4.0)
        .gap(4.0)
        .items_center()
        .fill(theme.sidebar.bg)
        .window_drag()
        .child(el().grow(1.0))
        .child(right_panel_toggle(s, theme));
    let right_controls = caption_buttons(s, theme, true);
    if !right_controls.is_empty() {
        header = header.children(right_controls).child(el().w(2.0));
    }
    let panel_w = if s.shared_panel_width {
        s.right_panel_width
    } else {
        s.per_thread_panel_widths
            .get(s.selected_thread.as_deref().unwrap_or(""))
            .copied()
            .unwrap_or(s.right_panel_width)
    };
    let st = theme.sidebar;
    row()
        .key("right-panel")
        .h_full()
        .child(
            el().key("right-panel-divider")
                .w(1.0)
                .h_full()
                .fill(st.border),
        )
        .child(
            col()
                .key("right-panel-body")
                .w(panel_w)
                .h_full()
                .fill(st.bg)
                .child(header)
                .child(
                    text("Right panel")
                        .font(theme::ui_font(type_::LABEL, false))
                        .color(t.text_secondary)
                        .pl(12.0)
                        .pt(12.0),
                )
                .child(
                    el().key("right-panel-resize")
                        .pin(Some(0.0), Some(0.0), None, Some(0.0))
                        .w(4.0)
                        .h_full()
                        .fill(Color::TRANSPARENT)
                        .hover(st.border)
                        .cursor(Cursor::ResizeEw)
                        .role("button")
                        .label("拖动调整右面板宽度")
                        .on_drag(move |s: &mut AppState, d: &mut Drag, _: &mut Tx| {
                            let set_w = |s: &mut AppState, w: f32| {
                                let w = w.clamp(180.0, 480.0);
                                if s.shared_panel_width {
                                    s.right_panel_width = w;
                                } else {
                                    s.per_thread_panel_widths
                                        .insert(s.selected_thread.clone().unwrap_or_default(), w);
                                }
                            };
                            match d.phase {
                                Phase::Down => d.data = panel_w,
                                Phase::Move => set_w(s, d.data - d.dx),
                                Phase::Up => {
                                    if d.clicks == 2 {
                                        set_w(s, 240.0);
                                    }
                                    persist_ui(s);
                                }
                            }
                        }),
                ),
        )
}
