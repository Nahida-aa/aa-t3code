//! aa-t3code —— 直连 t3code server 的 Rune 原生 GUI 客户端。
//!
//! 网络跑在 `t3_client::supervisor` 后台线程，Rune `poll` 只消费 channel 里的
//! [`t3_client::ClientEvent`] 更新状态与视图，不把网络/状态机写进 view 代码。
//!
//! 入口保持极薄：`app.rs` 负责状态/生命周期/根视图派生，各功能模块（`sidebar.rs`、
//! `session.rs`、`settings.rs` 等）平铺在 `src/` 下，与 opencode/aacode desktop 的布局一致。
//! 跨项目 UI 原语在 `aa_ui_rune`，t3code 专属复用组件（主题/Settings 原语/项目图标）在 `t3_ui`。

#![forbid(unsafe_code)]

mod app;
mod chrome;
mod composer;
mod environments;
mod prefs;
mod projects_menu;
mod right_panel;
mod session;
mod settings;
mod sidebar;
mod titlebar;

use rune::{App, AppSpec, Titlebar};

fn main() {
    let spec = AppSpec {
        poll: Some(app::poll),
        ..AppSpec::new(
            "aa-t3code",
            (app::WINDOW_W, app::WINDOW_H),
            app::initial,
            app::view,
        )
    };
    App::new(spec)
        .titlebar(
            Titlebar::new(app::TITLEBAR_H)
                .controls(false)
                .own_frame(true),
        )
        .run();
}
