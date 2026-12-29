//! 面板分割线拖拽 rail：命中区与悬停高亮都以 1px 分割线为中心。

use crate::app::AppState;
use rune::{Color, Cursor, Drag, El, Tx, el};

/// 命中区宽度：奇数，使中心落在 1px 分割线的半像素中心上。
pub(crate) const RESIZE_HIT_W: f32 = 15.0;
/// 悬停高亮条宽度：3px（分割线左右各 1px），与分割线共用同一中心。
pub(crate) const RESIZE_BAR_W: f32 = 3.0;

/// 以 `divider_center_x`（1px 分割线的几何中心）为中心的全高拖拽 rail。
///
/// rail 本身透明且不改变布局；内部 3px bar 通过 `hover_group` 在悬停时着色，
/// 保证高亮条中心与分割线中心严格重合。调用方需把 rail 叠在面板之后（如根视图 overlay），
/// 以免跨出面板的部分被主区域覆盖。
pub(crate) fn vertical_resize_handle(
    key: &'static str,
    label: &'static str,
    divider_center_x: f32,
    border: Color,
    on_drag: impl Fn(&mut AppState, &mut Drag, &mut Tx) + 'static,
) -> El {
    let hit_left = divider_center_x - RESIZE_HIT_W / 2.0;
    let bar_left = (RESIZE_HIT_W - RESIZE_BAR_W) / 2.0;
    el().key(key)
        .pin(Some(hit_left), Some(0.0), None, Some(0.0))
        .w(RESIZE_HIT_W)
        .h_full()
        .fill(Color::TRANSPARENT)
        .hover_group()
        .cursor(Cursor::ResizeEw)
        .role("button")
        .label(label)
        .on_drag(on_drag)
        .child(
            el().key(format!("{key}-bar"))
                .pin(Some(bar_left), Some(0.0), None, Some(0.0))
                .w(RESIZE_BAR_W)
                .h_full()
                .fill(Color::TRANSPARENT)
                .group_fill(border),
        )
}
