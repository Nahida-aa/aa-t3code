//! 侧边栏底部：设置入口按钮。

use aa_ui_rune::icons;
use rune::{El, Tx, row};

use crate::app::AppState;
use crate::settings;
use crate::theme;

pub(crate) fn bar(theme: &theme::Theme) -> El {
    let st = theme.sidebar;
    row()
        .key("sidebar-footer")
        .w_full()
        .px(8.0)
        .pt(4.0)
        .pb(8.0)
        .gap(4.0)
        .items_center()
        .child(
            crate::chrome::SidebarIconButton {
                key: "sidebar-settings",
                glyph: &icons::SETTINGS,
                label: "设置",
                help: "打开设置",
                size_px: None,
            }
            // 上游 `SidebarMenuButton size="icon"` 为 32pt（ui/sidebar.tsx:932）。
            .size(32.0)
            .build(st, &theme.palette, false, |s: &mut AppState, _: &mut Tx| {
                settings::open(s);
            }),
        )
}
