//! Settings → General → Sidebar：宽度、布局快捷按钮与折叠状态。

use rune::{El, Tx, row};

use crate::app::{AppState, restore_device_defaults};
use crate::settings::{SettingsSection, action_button, setting_row, settings_row};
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
            settings_row(
                "settings-sidebar-actions",
                "Sidebar layout",
                "快速调整或恢复本机默认布局。",
                None,
                Some(
                    row()
                        .gap(8.0)
                        .child(action_button(
                            "settings-sidebar-narrow",
                            "− 16pt",
                            p,
                            |s: &mut AppState, _: &mut Tx| {
                                crate::app::nudge_sidebar_width(s, -16.0);
                            },
                        ))
                        .child(action_button(
                            "settings-sidebar-wide",
                            "+ 16pt",
                            p,
                            |s: &mut AppState, _: &mut Tx| {
                                crate::app::nudge_sidebar_width(s, 16.0);
                            },
                        ))
                        .child(action_button(
                            "settings-reset-defaults",
                            "恢复设备默认",
                            p,
                            |s: &mut AppState, _: &mut Tx| restore_device_defaults(s),
                        )),
                ),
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
