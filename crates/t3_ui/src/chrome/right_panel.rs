//! 右面板：固定标题栏、切换按钮与可拖拽宽度。

use crate::theme;
use aa_ui_rune::icons;
use rune::tok::type_;
use rune::{Drag, El, Phase, Tx, col, el, row, text};

use crate::app::{AppState, TITLEBAR_H, persist_ui};

use super::caption_buttons;

/// 与 `sidebar-toggle` 共用 `sidebar_icon_button`，保证尺寸/配色永不漂移。
pub(crate) fn right_panel_toggle(s: &AppState, theme: &theme::Theme) -> El {
    let glyph = if s.right_panel_open {
        &icons::THREADS_SIDEBAR_RIGHT_OPEN
    } else {
        &icons::THREADS_SIDEBAR_RIGHT_CLOSED
    };
    super::SidebarIconButton {
        key: "right-panel-toggle",
        glyph,
        label: "切换右面板",
        help: "切换右面板",
        size_px: None,
    }
    .build(theme.sidebar, &theme.palette, false, |s, _| {
        s.right_panel_open = !s.right_panel_open;
    })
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
    let panel_w = panel_width(s);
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
                ),
        )
}

pub(crate) fn panel_width(s: &AppState) -> f32 {
    if s.shared_panel_width {
        s.right_panel_width
    } else {
        s.per_thread_panel_widths
            .get(s.selected_thread.as_deref().unwrap_or(""))
            .copied()
            .unwrap_or(s.right_panel_width)
    }
}

/// 右面板左缘拖拽 rail：以 1px 分割线中心（`viewport_w - panel_w - 0.5`）对齐，叠在根视图最上层。
pub(crate) fn resize_handle(s: &AppState, viewport_w: f32, theme: &theme::Theme) -> El {
    let center_x = viewport_w - panel_width(s) - 0.5;
    super::panel_resize::vertical_resize_handle(
        "right-panel-resize",
        "拖动调整右面板宽度",
        center_x,
        theme.sidebar.border,
        |s: &mut AppState, d: &mut Drag, _: &mut Tx| {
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
                Phase::Down => d.data = panel_width(s),
                Phase::Move => set_w(s, d.data - d.dx),
                Phase::Up => {
                    if d.clicks == 2 {
                        set_w(s, 240.0);
                    }
                    persist_ui(s);
                }
            }
        },
    )
}
