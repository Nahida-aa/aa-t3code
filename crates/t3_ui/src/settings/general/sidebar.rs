//! Settings → General → Sidebar：宽度与折叠状态（上游无独立宽度/布局设置行）。

use rune::El;

use crate::app::AppState;
use crate::settings::{SettingsSection, setting_row};
use crate::theme::Palette;

pub(crate) fn section(s: &AppState, p: Palette) -> El {
    SettingsSection::new("general-section", "Sidebar")
        .rows(vec![
            setting_row(
                "Sidebar width",
                "拖动侧边栏右缘调整；双击右缘复位默认宽度。",
                &format!("{:.0} pt", s.sidebar_width),
                p,
            ),
            setting_row(
                "Sidebar visibility",
                "侧边栏折叠状态会保存在本机。",
                if s.sidebar_open { "展开" } else { "折叠" },
                p,
            ),
        ])
        .build(&crate::theme::kit(&p))
}
