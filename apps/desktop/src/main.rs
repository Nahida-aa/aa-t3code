//! aa-t3code 桌面端薄入口：声明平台存储模块，组装 Rune `AppSpec` 并注入平台宿主。
//!
//! 共享状态、视图与交互在 `t3_ui::app` / `sidebar` / `chat` / `settings`；本 crate 只保留
//! 桌面平台适配（`app/state_paths` 状态路径、`DesktopHost` 文件读写实现）与进程入口。

// 桌面端通过 libsecret FFI 访问 OS keyring（对齐 Electron safeStorage 的 Linux 后端）。
#![allow(unsafe_code)]

mod app;
mod encrypted_catalog;
mod environments;
mod host;
mod prefs;

use rune::{App, AppSpec, ColorScheme, Titlebar};
use t3_ui::app as ui_app;

fn main() {
    let mut spec = AppSpec::without_init(
        "aa-t3code",
        (ui_app::WINDOW_W, ui_app::WINDOW_H),
        ui_app::view,
    );
    spec.poll = Some(ui_app::poll);
    spec.scenes = ui_app::SCENES;
    let color_scheme = if rune::is_headless() {
        ColorScheme::System
    } else {
        use t3_ui::theme::{AppearanceMode, color_scheme};
        color_scheme(AppearanceMode::from_pref(&prefs::load().appearance_mode))
    };
    let app = App::new(spec)
        .init(move || ui_app::initial(Box::new(host::DesktopHost)))
        .titlebar(
            Titlebar::new(ui_app::TITLEBAR_H)
                .controls(false)
                .own_frame(true),
        )
        .color_scheme(color_scheme);
    #[cfg(target_os = "macos")]
    let app = app.font_smoothing(if prefs::load().font_smoothing {
        rune::FontSmoothing::On
    } else {
        rune::FontSmoothing::Off
    });
    app.run();
}
