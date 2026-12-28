//! aa-t3code 桌面端薄入口：声明平台存储模块，组装 Rune `AppSpec` 并注入平台宿主。
//!
//! 共享状态、视图与交互在 `t3_ui::app` / `sidebar` / `chat` / `settings`；本 crate 只保留
//! 桌面平台适配（状态路径、原子文件读写、`UiHost` 实现）与进程入口。

#![forbid(unsafe_code)]

mod environments;
mod host;
mod prefs;
mod state_files;
mod state_paths;

use rune::{App, AppSpec, Titlebar};
use t3_ui::app;

fn main() {
    let mut spec = AppSpec::without_init("aa-t3code", (app::WINDOW_W, app::WINDOW_H), app::view);
    spec.poll = Some(app::poll);
    spec.scenes = app::SCENES;
    App::new(spec)
        .init(move || app::initial(Box::new(host::DesktopHost)))
        .titlebar(
            Titlebar::new(app::TITLEBAR_H)
                .controls(false)
                .own_frame(true),
        )
        .run();
}
