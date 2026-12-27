//! aa-t3code —— 直连 t3code server 的 Rune 原生 GUI 客户端。
//!
//! 网络跑在后台线程，Rune `poll` 只消费 channel 里的 [`ClientEvent`] 更新状态与视图。

#![forbid(unsafe_code)]

use std::sync::mpsc::{Receiver, Sender, channel};

use aa_ui_rune::{icon_button, icons};
use rune::tok::{self, type_};
use rune::{App, AppSpec, Cx, El, Tx, col, row, text};
use t3_client::{ClientEvent, Connection, discover_origin, mint_ws_ticket};
use t3_contracts::ShellStreamItem;
use t3_protocol::ws_url;

const WINDOW_W: f32 = 1100.0;
const WINDOW_H: f32 = 720.0;
const POLL_MS: u64 = 100;

struct AppState {
    server_url: String,
    status: String,
    projects: usize,
    threads: usize,
    rx: Option<Receiver<ClientEvent>>,
}

fn arg_value<'a>(args: &'a [String], name: &str) -> Option<&'a str> {
    args.iter()
        .find(|a| a.starts_with(name))
        .and_then(|a| a.strip_prefix(name))
}

fn initial() -> AppState {
    let args = rune::extra_args();
    let http_origin = arg_value(&args, "--server=")
        .map(str::to_owned)
        .or_else(|| discover_origin().ok())
        .unwrap_or_else(|| "http://127.0.0.1:3773".to_owned());
    let token = arg_value(&args, "--token=").map(str::to_owned);
    let ticket = arg_value(&args, "--ws-ticket=").map(str::to_owned);

    let ws = ws_url(&http_origin, false, 1);
    let rx = match (&ticket, &token) {
        (Some(ticket), _) => Some(spawn_connection(ws.clone(), ticket.clone())),
        (None, Some(token)) => match mint_ws_ticket(&http_origin, token) {
            Ok(ticket) => Some(spawn_connection(ws.clone(), ticket)),
            Err(e) => {
                return AppState {
                    server_url: ws,
                    status: format!("换票失败: {e}"),
                    projects: 0,
                    threads: 0,
                    rx: None,
                };
            }
        },
        (None, None) => None,
    };

    let status = if rx.is_some() {
        "已发起连接，等待 snapshot…".to_owned()
    } else {
        format!("未提供凭据 · {ws}（用 --token=<credential> 或 --ws-ticket=<ticket>）")
    };
    AppState {
        server_url: ws,
        status,
        projects: 0,
        threads: 0,
        rx,
    }
}

fn spawn_connection(ws_url: String, ticket: String) -> Receiver<ClientEvent> {
    let (tx, rx): (Sender<ClientEvent>, Receiver<ClientEvent>) = channel();
    std::thread::spawn(move || {
        let url = format!("{ws_url}&wsTicket={ticket}");
        let mut conn = match Connection::connect(&url) {
            Ok(c) => c,
            Err(e) => {
                let _ = tx.send(ClientEvent::State(t3_client::RpcState::Failed(
                    e.to_string(),
                )));
                return;
            }
        };
        if let Err(e) = conn.start_subscriptions() {
            let _ = tx.send(ClientEvent::State(t3_client::RpcState::Failed(
                e.to_string(),
            )));
            return;
        }
        loop {
            match conn.next_event() {
                Ok(Some(event)) => {
                    let stop = matches!(event, ClientEvent::State(t3_client::RpcState::Failed(_)));
                    if tx.send(event).is_err() || stop {
                        break;
                    }
                }
                Ok(None) => break,
                Err(e) => {
                    let _ = tx.send(ClientEvent::State(t3_client::RpcState::Failed(
                        e.to_string(),
                    )));
                    break;
                }
            }
        }
    });
    rx
}

fn poll(s: &mut AppState, _dt: f64, tx: &mut Tx) -> bool {
    let mut changed = false;
    let Some(rx) = s.rx.as_ref() else {
        return false;
    };
    while let Ok(event) = rx.try_recv() {
        changed = true;
        match event {
            ClientEvent::Config(t3_contracts::ConfigStreamEvent::Snapshot { config, .. }) => {
                s.status = format!(
                    "已连接 · {} · server {}",
                    config.environment.label, config.environment.server_version
                );
            }
            ClientEvent::Shell(ShellStreamItem::Snapshot { snapshot }) => {
                s.projects = snapshot.projects.len();
                s.threads = snapshot.threads.len();
            }
            ClientEvent::Shell(ShellStreamItem::SnapshotRequired) => {
                s.status = "需要 HTTP shell snapshot 回退".to_owned();
            }
            ClientEvent::State(t3_client::RpcState::Failed(msg)) => {
                s.status = format!("连接失败: {msg}");
            }
            ClientEvent::State(_)
            | ClientEvent::Config(_)
            | ClientEvent::Shell(_)
            | ClientEvent::Raw { .. } => {}
        }
    }
    if s.rx.is_some() {
        tx.wake_after(std::time::Duration::from_millis(POLL_MS));
    }
    changed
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
                    s.rx.is_none(),
                    |_: &mut AppState, _: &mut Tx| {},
                    &t,
                )),
        )
        .child(text(&s.status).font(type_::LABEL).color(t.text_secondary))
        .child(
            text(format!("项目 {} · 线程 {}", s.projects, s.threads))
                .font(type_::LABEL)
                .color(t.text_secondary),
        )
        .child(
            text(&s.server_url)
                .font(type_::LABEL)
                .color(t.text_secondary),
        )
}

fn main() {
    let spec = AppSpec {
        poll: Some(poll),
        ..AppSpec::new("aa-t3code", (WINDOW_W, WINDOW_H), initial, view)
    };
    App::new(spec).run();
}
