//! 左侧栏：t3code 桌面侧边栏的容器组装与右缘拖拽宽度。
//!
//! - [`header`]：顶栏拖拽区、搜索/Projects/New Thread、项目范围 chip 与 Projects 菜单；
//! - [`content`]：筛选后的线程列表与货架；
//! - [`footer`]：设置入口。
//!
//! 侧边栏上方标题栏（`titlebar`）与左上角窗口控制 overlay（`sidebar-control`）
//! 位于 [`crate::chrome`]，不属于侧边栏子树。

pub(crate) mod content;
pub(crate) mod footer;
pub(crate) mod header;

use rune::{Cx, Drag, El, Phase, Tx, col, el, row};
use t3_shared::sidebar_width::{
    DEFAULT_SIDEBAR_WIDTH as SIDEBAR_DEFAULT_W, clamp_sidebar_width, should_collapse_on_drag,
};

use crate::app::{AppState, persist_ui};
use crate::theme;

/// 左侧栏：对齐 t3code 桌面侧边栏——
/// 独立背景（`theme.sidebar.bg`）与 1px 全高分割线、固定顶部 chrome 与底部 footer，
/// 仅项目/线程列表滚动；右缘 rail 可拖拽宽度（双击复位、拖过阈值折叠）。
pub(crate) fn sidebar(s: &AppState, cx: &mut Cx<AppState>, theme: &theme::Theme) -> El {
    let viewport_w = cx.window_size().0;
    let width = clamp_sidebar_width(s.sidebar_width, viewport_w, s.interface_font_size);
    let st = theme.sidebar;
    let panel_w = (width - 1.0).max(0.0);
    // 对齐 t3code `body` + `bg-sidebar surface-grain`：底色之上叠两层上游
    // feTurbulence 256px 平铺噪点（仅侧边栏可见；主画布的 grain 被不透明子层覆盖）。
    let grain = crate::surface_grain::pixels();
    let tile = [crate::surface_grain::TILE, crate::surface_grain::TILE];
    let mut panel = col()
        .key("sidebar")
        .w(panel_w)
        .h_full()
        .fill(st.bg)
        .gap(0.0);
    for layer in 0..crate::surface_grain::LAYERS {
        panel = panel.child(
            el().key(format!("sidebar-surface-grain-{layer}"))
                .absolute(0.0, 0.0)
                .w_full()
                .h_full()
                .pixels_tile(&grain, tile),
        );
    }

    // 顶栏保留拖拽区域；左侧窗口按钮与 SidebarTrigger 由 root 顶层
    // `sidebar-control` overlay 固定绘制（对齐上游 `data-sidebar-control`），
    // 不在侧边栏折叠/展开时卸载重建。
    panel = panel
        .child(header::topbar())
        .child(header::search_row(s, st));

    let query = s.sidebar_search.text.to_lowercase();
    let visible_count = s
        .threads
        .iter()
        .filter(|t| crate::app::thread_visible(s, t, &query))
        .count();
    if let Some(chip) = header::project_scope_chip(
        s,
        st,
        &theme.palette,
        theme.appearance == theme::Appearance::Dark,
        visible_count,
        (panel_w - 16.0).max(0.0),
    ) {
        panel = panel.child(chip);
    }

    panel = panel
        .child(content::body(s, theme))
        .child(footer::bar(s, theme));

    // 1px 分割线属于侧边栏布局；拖拽 rail 是根视图 overlay（以分割线中心对齐，见 `resize_handle`）。
    let divider = el().key("sidebar-divider").w(1.0).h_full().fill(st.border);
    row().w(width).h_full().gap(0.0).child(panel).child(divider)
}

/// 侧边栏右缘拖拽 rail：以 1px 分割线中心（`width - 0.5`）对齐，叠在根视图最上层。
pub(crate) fn resize_handle(s: &AppState, viewport_w: f32, theme: &theme::Theme) -> El {
    let width = clamp_sidebar_width(s.sidebar_width, viewport_w, s.interface_font_size);
    super::chrome::panel_resize::vertical_resize_handle(
        "sidebar-resize",
        "拖动调整侧边栏宽度",
        width - 0.5,
        theme.sidebar.border,
        move |s: &mut AppState, d: &mut Drag, _: &mut Tx| match d.phase {
            Phase::Down => d.data = s.sidebar_width,
            Phase::Move => {
                // 渲染宽度限幅；原始宽度保存在 d.data + d.dx，供拖过阈值折叠判断。
                s.sidebar_width =
                    clamp_sidebar_width(d.data + d.dx, viewport_w, s.interface_font_size);
            }
            Phase::Up => {
                // 双击复位宽度（aacode SidebarResetWidth）；拖动过 4pt 不会计为双击。
                if d.clicks == 2 {
                    s.sidebar_width = SIDEBAR_DEFAULT_W;
                } else if should_collapse_on_drag(d.data + d.dx, s.interface_font_size) {
                    s.sidebar_open = false;
                }
                persist_ui(s);
            }
        },
    )
}
