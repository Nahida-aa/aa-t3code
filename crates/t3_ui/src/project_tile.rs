//! t3code 项目图标（`projectIconColors.ts` / `ProjectFavicon` / `ProjectMonogram`）。
//!
//! 算法与配色来自 t3code 上游，是项目专属的可复用视觉组件。

use rune::tok::type_;
use rune::{El, row, text};

use crate::theme::{self, color};

/// t3code `projectIconColors.ts`：深色模式下 18 个 monogram 前景色。
pub const PROJECT_ICON_COLORS: &[&str] = &[
    "#9ca3af", // gray-400
    "#f87171", // red-400
    "#fb923c", // orange-400
    "#fbbf24", // amber-400
    "#facc15", // yellow-400
    "#a3e635", // lime-400
    "#4ade80", // green-400
    "#34d399", // emerald-400
    "#2dd4bf", // teal-400
    "#22d3ee", // cyan-400
    "#38bdf8", // sky-400
    "#60a5fa", // blue-400
    "#818cf8", // indigo-400
    "#a78bfa", // violet-400
    "#c084fc", // purple-400
    "#e879f9", // fuchsia-400
    "#f472b6", // pink-400
    "#fb7185", // rose-400
];

/// t3code `projectMonogram` 的拉丁字母近似：取首词首字母 + 末词首字母，单字则重复。
pub fn project_monogram(name: &str) -> String {
    let words: Vec<&str> = name
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect();
    let first = words.first().copied().unwrap_or("P");
    let second = words.last().copied().unwrap_or(first);
    let upper = |s: &str| {
        s.chars()
            .next()
            .map(|c| c.to_uppercase().to_string())
            .unwrap_or_default()
    };
    if words.len() <= 1 {
        format!(
            "{}{}",
            upper(first),
            first.chars().nth(1).unwrap_or('P').to_ascii_uppercase()
        )
    } else {
        format!("{}{}", upper(first), upper(second))
    }
}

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

pub fn project_color_index(name: &str) -> usize {
    let seed = name.to_lowercase();
    let mut index = 0usize;
    for glyph in seed.chars() {
        index = index.wrapping_mul(31).wrapping_add(glyph as usize) % PROJECT_ICON_COLORS.len();
    }
    index
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn monogram_and_color_index_are_deterministic() {
        assert_eq!(project_monogram("my project"), "MP");
        assert_eq!(project_monogram("t3code"), "T3");
        assert_eq!(
            project_color_index("my project"),
            project_color_index("MY PROJECT")
        );
        assert!(project_color_index("my project") < PROJECT_ICON_COLORS.len());
        assert_eq!(PROJECT_ICON_COLORS.len(), 18);
    }
}
