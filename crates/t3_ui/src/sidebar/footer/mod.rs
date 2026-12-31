//! 侧边栏底部：设置入口按钮。

use aa_ui_rune::icons;
use rune::{El, Tx, row};

use crate::app::AppState;
use crate::chrome::sidebar_icon_button;
use crate::settings;
use crate::theme;

pub(crate) fn bar(s: &AppState, theme: &theme::Theme) -> El {
    let st = theme.sidebar;
    row()
        .key("sidebar-footer")
        .w_full()
        .px(8.0)
        .pt(4.0)
        .pb(8.0)
        .gap(4.0)
        .items_center()
        .child(sidebar_icon_button(
            "sidebar-settings",
            &icons::SETTINGS,
            "设置",
            "打开设置",
            st,
            &theme.palette,
            |s: &mut AppState, _: &mut Tx| settings::open(s),
        ))
}
