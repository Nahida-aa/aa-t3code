//! aa-t3code —— 直连 t3code server 的 Rune 原生 GUI 客户端。
//!
//! 第一版只搭起窗口骨架与共享组件接线，协议订阅与视图在后续迭代接入。

#![forbid(unsafe_code)]

use aa_ui_rune::{icon_button, icons};
use rune::tok::{self, type_};
use rune::{App, AppSpec, Cx, El, col, row, text};
use t3_protocol::ws_url;

struct AppState {
    server_url: String,
    status: String,
}

const WINDOW_W: f32 = 1100.0;
const WINDOW_H: f32 = 720.0;

fn initial() -> AppState {
    let args = rune::extra_args();
    let server_url = args
        .iter()
        .find(|a| a.starts_with("--server="))
        .and_then(|a| a.strip_prefix("--server="))
        .unwrap_or("http://127.0.0.1:9090")
        .to_owned();
    AppState {
        status: format!("未连接 · {}", ws_url(&server_url, false, 1)),
        server_url,
    }
}

fn view(s: &AppState, _: &mut Cx<AppState>) -> El {
    let t = tok::theme(true);
    col()
        .w_full()
        .h_full()
        .fill(t.bg)
        .px(16.0)
        .py(12.0)
        .gap(10.0)
        .child(
            row()
                .w_full()
                .gap(8.0)
                .items_center()
                .child(text("aa-t3code").font(type_::TITLE).color(t.text))
                .child(icon_button(
                    "connect",
                    &icons::PLAY,
                    "连接",
                    "连接 t3code server",
                    true,
                    |_: &mut AppState, _: &mut rune::Tx| {},
                    &t,
                )),
        )
        .child(text(&s.status).font(type_::LABEL).color(t.text_secondary))
        .child(
            text(&s.server_url)
                .font(type_::LABEL)
                .color(t.text_secondary),
        )
}

fn main() {
    let spec = AppSpec::new("aa-t3code", (WINDOW_W, WINDOW_H), initial, view);
    App::new(spec).run();
}
