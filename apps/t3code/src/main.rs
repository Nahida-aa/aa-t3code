//! aa-t3code —— 直连 t3code server 的 Rune 原生 GUI 客户端。
//!
//! 网络跑在 `t3_client::supervisor` 后台线程，Rune `poll` 只消费 channel 里的
//! [`ClientEvent`] 更新状态与视图，不把网络/状态机写进 view 代码。

#![forbid(unsafe_code)]

use std::sync::mpsc::{Receiver, Sender, channel};

use aa_ui_rune::{icon_button, icons};
use rune::tok::{self, type_};
use rune::{App, AppSpec, Cx, El, Tx, col, row, text};
use t3_client::{
    ClientEvent, Cursor, RpcState, SupervisorConfig, discover_origin, mint_ws_ticket,
    run_supervisor,
};
use t3_contracts::{ShellSnapshot, ShellStreamItem};
use t3_protocol::ws_url;

const WINDOW_W: f32 = 1100.0;
const WINDOW_H: f32 = 720.0;
const POLL_MS: u64 = 100;

struct AppState {
    server_url: String,
    status: String,
    projects: usize,
    threads: Vec<String>,
    selected_thread: Option<String>,
    thread_events: usize,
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
        (Some(ticket), _) => Some(spawn_supervisor(
            ws.clone(),
            http_origin.clone(),
            ticket.clone(),
            String::new(),
        )),
        (None, Some(token)) => match mint_ws_ticket(&http_origin, token) {
            Ok(creds) => Some(spawn_supervisor(
                ws.clone(),
                http_origin.clone(),
                creds.ws_ticket,
                creds.cookie,
            )),
            Err(e) => {
                return AppState {
                    server_url: ws,
                    status: format!("换票失败: {e}"),
                    projects: 0,
                    threads: Vec::new(),
                    selected_thread: None,
                    thread_events: 0,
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
        threads: Vec::new(),
        selected_thread: None,
        thread_events: 0,
        rx,
    }
}

fn spawn_supervisor(
    ws_url: String,
    http_origin: String,
    ws_ticket: String,
    cookie: String,
) -> Receiver<ClientEvent> {
    let (tx, rx): (Sender<ClientEvent>, Receiver<ClientEvent>) = channel();
    let config = SupervisorConfig {
        ws_url,
        http_origin,
        ws_ticket,
        cookie,
        cursor: Cursor::default(),
    };
    std::thread::spawn(move || run_supervisor(config, tx));
    rx
}

fn apply_shell_snapshot(s: &mut AppState, snapshot: ShellSnapshot) {
    s.projects = snapshot.projects.len();
    s.threads = snapshot
        .threads
        .iter()
        .filter_map(|t| t.get("id").and_then(|v| v.as_str()).map(str::to_owned))
        .collect();
    if s.selected_thread.is_none() {
        s.selected_thread = s.threads.first().cloned();
    }
}

fn poll(s: &mut AppState, _dt: f64, tx: &mut Tx) -> bool {
    let mut changed = false;
    let Some(rx) = s.rx.take() else {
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
                apply_shell_snapshot(s, snapshot);
            }
            ClientEvent::Shell(ShellStreamItem::SnapshotRequired) => {
                s.status = "HTTP shell snapshot 回退中…".to_owned();
            }
            ClientEvent::Shell(ShellStreamItem::Cursor { sequence }) => {
                s.status = format!("已同步 · sequence {sequence}");
            }
            ClientEvent::Thread { thread_id, item: _ } => {
                if s.selected_thread.as_deref() == Some(thread_id.as_str()) {
                    s.thread_events += 1;
                }
            }
            ClientEvent::State(RpcState::Failed(msg)) => {
                s.status = format!("连接失败: {msg}");
            }
            ClientEvent::State(RpcState::Connecting) => {
                s.status = "正在连接…".to_owned();
            }
            ClientEvent::SnapshotRequired => {
                s.status = "HTTP shell snapshot 回退中…".to_owned();
            }
            ClientEvent::State(_)
            | ClientEvent::Config(_)
            | ClientEvent::Shell(_)
            | ClientEvent::Raw { .. } => {}
        }
    }
    s.rx = Some(rx);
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
            text(format!("项目 {} · 线程 {}", s.projects, s.threads.len()))
                .font(type_::LABEL)
                .color(t.text_secondary),
        )
        .child(
            text(format!(
                "当前线程: {} · 事件 {}",
                s.selected_thread.as_deref().unwrap_or("—"),
                s.thread_events
            ))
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
