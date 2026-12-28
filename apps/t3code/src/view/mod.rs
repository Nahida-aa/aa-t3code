//! 根视图与子视图装配。
//!
//! `view` 只读 `AppState` 并返回 `El`；状态修改全部通过交互回调完成。

mod chrome;
mod composer;
mod projects_menu;
mod right_panel;
mod session;
mod sidebar;
mod titlebar;

use rune::{Cx, El, col, el, row};
use t3_ui::theme;

use crate::app::{AppState, TITLEBAR_H};
use crate::settings;

pub(crate) fn view(s: &AppState, cx: &mut Cx<AppState>) -> El {
    theme::set_active_fonts(
        &s.font_family_sans,
        &s.font_family_prompt,
        &s.font_family_code,
        &s.font_family_terminal,
        s.separate_fonts,
    );
    let theme = s.theme();
    let t = theme.tok();
    cx.titlebar_height(TITLEBAR_H);

    // 全高侧边栏（纯黑）+ 右侧主区域（#0a0a0a）：两者背景不同，中间 1px 分割线全高。
    // 设置以模态对话框叠在会话之上（t3code AppRouteModal），会话内容仍在背景中。
    let mut layer = Vec::new();
    projects_menu::projects_menu(s, &mut layer);
    if s.settings_open {
        settings::build_dialog(s, &mut layer);
    }
    row()
        .key("root")
        .w_full()
        .h_full()
        .fill(t.bg)
        .child(if s.sidebar_open {
            sidebar::sidebar(s, cx, &t)
        } else {
            el()
        })
        .child(
            col()
                .key("main")
                .h_full()
                .grow(1.0)
                .min_w(0.0)
                .fill(t.bg)
                .child(titlebar::titlebar(s, cx, &t))
                .child(session::session_view(s, &t)),
        )
        .child(if s.right_panel_open {
            right_panel::right_panel(s, &t)
        } else {
            el()
        })
        .children(layer)
}
