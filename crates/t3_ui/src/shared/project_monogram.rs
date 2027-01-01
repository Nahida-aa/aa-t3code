//! t3code 项目图标/字母徽标组件（配色与 monogram 算法在 `t3_shared::project`）。
//!
//! 对齐上游 `ProjectMonogram.tsx`（圆角 25%、14% 淡色底 + 等宽双字母 8.25pt / 700）与
//! `ProjectFavicon` 的 16pt 容器；算法与配色来自 t3code 上游，是全应用唯一的项目图标实现，
//! 侧边栏 Projects 按钮、Projects 菜单、设置页与线程行都走这里。

use rune::{El, TextStyle, row, text};

use crate::theme::color;

pub use t3_shared::project::{PROJECT_ICON_COLORS, project_color_index, project_monogram};

pub fn project_tile_named(name: &str, size: f32) -> El {
    project_tile_named_dimmed(name, size, false)
}

/// `dimmed` 对齐上游 `DIMMED_PROJECT_ICON_CLASS_NAME`（`SidebarThreadRow.tsx:266`）：
/// 非 active 行项目图标 `opacity-40`，hover / focus-within 恢复；Rune 无 grayscale，
/// 由调用方在 hover 时重新构造为 `dimmed = false`。
pub fn project_tile_named_dimmed(name: &str, size: f32, dimmed: bool) -> El {
    let idx = project_color_index(name);
    let fg = color(PROJECT_ICON_COLORS[idx]);
    let monogram = project_monogram(name);
    // 上游 `ProjectMonogram.tsx:33-43`：viewBox 16×16、fontSize 8.25、fontWeight 700、font-mono。
    // 直接指定 `Family::Mono`（上游硬编码 font-mono，不随用户的代码字体偏好变化）。
    let font = TextStyle::new(8.25 * size / 16.0, 700.0).family(rune::tok::Family::Mono);
    let tile = row()
        .size(size, size)
        .radius((size * 0.25).max(2.0))
        .center()
        .fill(fg.alpha(0.14))
        .label(name.to_owned())
        .child(text(monogram).font(font).color(fg));
    if dimmed { tile.opacity(0.4) } else { tile }
}
