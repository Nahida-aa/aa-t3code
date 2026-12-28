//! t3code 项目图标组件（配色与 monogram 算法在 `t3_shared::project`）。
//!
//! 算法与配色来自 t3code 上游，是项目专属的可复用视觉组件。

use rune::tok::type_;
use rune::{El, row, text};

use crate::theme::{self, color};

pub use t3_shared::project::{PROJECT_ICON_COLORS, project_color_index, project_monogram};

/// t3code `ProjectFavicon` / `ProjectMonogram`：圆角 25%、14% 淡色底 + 等宽双字母。
/// 全应用唯一的项目图标实现：侧边栏 Projects 按钮、Projects 菜单与线程行都走这里。
pub fn project_tile_named(name: &str, size: f32) -> El {
    let idx = project_color_index(name);
    let fg = color(PROJECT_ICON_COLORS[idx]);
    let monogram = project_monogram(name);
    row()
        .size(size, size)
        .radius((size * 0.25).max(2.0))
        .center()
        .fill(fg.alpha(0.14))
        .label(name.to_owned())
        .child(
            text(monogram)
                .font(theme::ui_font(type_::LABEL, false))
                .color(fg),
        )
}
