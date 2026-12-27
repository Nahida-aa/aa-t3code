//! aa-t3code —— 直连 t3code server 的 Rune 原生 GUI 客户端。
//!
//! 网络跑在 `t3_client::supervisor` 后台线程，Rune `poll` 只消费 channel 里的
//! [`ClientEvent`] 更新状态与视图，不把网络/状态机写进 view 代码。

#![forbid(unsafe_code)]

use std::sync::mpsc::Receiver;

use aa_ui_rune::{icon_button, icons};
use rune::tok::{self, type_};
use rune::{
    App, AppSpec, Color, Cx, El, TextEdit, TextStyle, Titlebar, Tx, col, el, oklch, row, text,
    text_input,
};
use rune_kit::{Kit, Markdown};
use t3_client::{
    ClientEvent, Cursor, RpcState, SupervisorConfig, SupervisorHandle, discover_origin,
    mint_ws_ticket, spawn_supervisor,
};
use t3_contracts::{ProjectedTurnItem, ShellSnapshot, ShellStreamItem, ThreadStreamItem};
use t3_protocol::ws_url;

const WINDOW_W: f32 = 1200.0;
const WINDOW_H: f32 = 760.0;
const TITLEBAR_H: f32 = 44.0;
const POLL_MS: u64 = 100;

struct ThreadRow {
    id: String,
    title: String,
}

struct AppState {
    server_url: String,
    status: String,
    projects: Vec<String>,
    threads: Vec<ThreadRow>,
    selected_thread: Option<String>,
    timeline: Vec<ProjectedTurnItem>,
    composer: TextEdit,
    rx: Option<Receiver<ClientEvent>>,
    handle: Option<SupervisorHandle>,
}

fn arg_value<'a>(args: &'a [String], name: &str) -> Option<&'a str> {
    args.iter()
        .find(|a| a.starts_with(name))
        .and_then(|a| a.strip_prefix(name))
}

fn initial() -> AppState {
    let args = rune::extra_args();
    let http_origin = arg_value(args, "--server=")
        .map(str::to_owned)
        .or_else(|| discover_origin().ok())
        .unwrap_or_else(|| "http://127.0.0.1:13773".to_owned());
    let token = arg_value(args, "--token=").map(str::to_owned);
    let ticket = arg_value(args, "--ws-ticket=").map(str::to_owned);

    let ws = ws_url(&http_origin, false, 1);
    let started = match (&ticket, &token) {
        (Some(ticket), _) => Some(start_supervisor(
            ws.clone(),
            http_origin.clone(),
            ticket.clone(),
            String::new(),
        )),
        (None, Some(token)) => match mint_ws_ticket(&http_origin, token) {
            Ok(creds) => Some(start_supervisor(
                ws.clone(),
                http_origin.clone(),
                creds.ws_ticket,
                creds.cookie,
            )),
            Err(e) => {
                return AppState {
                    server_url: ws,
                    status: format!("换票失败: {e}"),
                    projects: Vec::new(),
                    threads: Vec::new(),
                    selected_thread: None,
                    timeline: Vec::new(),
                    composer: TextEdit::default(),
                    rx: None,
                    handle: None,
                };
            }
        },
        (None, None) => None,
    };
    let (rx, handle) = match started {
        Some((rx, handle)) => (Some(rx), Some(handle)),
        None => (None, None),
    };

    let status = if rx.is_some() {
        "已发起连接，等待 snapshot…".to_owned()
    } else {
        format!("未提供凭据 · {ws}（用 --token=<credential> 或 --ws-ticket=<ticket>）")
    };
    AppState {
        server_url: ws,
        status,
        projects: Vec::new(),
        threads: Vec::new(),
        selected_thread: None,
        timeline: Vec::new(),
        composer: TextEdit::default(),
        rx,
        handle,
    }
}

fn start_supervisor(
    ws_url: String,
    http_origin: String,
    ws_ticket: String,
    cookie: String,
) -> (Receiver<ClientEvent>, SupervisorHandle) {
    let config = SupervisorConfig {
        ws_url,
        http_origin,
        ws_ticket,
        cookie,
        cursor: Cursor::default(),
    };
    spawn_supervisor(config)
}

fn thread_title(value: &serde_json::Value) -> (String, String) {
    let id = value
        .get("id")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_owned();
    let title = value
        .get("title")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .unwrap_or(&id)
        .to_owned();
    (id, title)
}

fn apply_shell_snapshot(s: &mut AppState, snapshot: ShellSnapshot) {
    if let Some(projects) = non_empty_projects(&snapshot) {
        s.projects = projects;
    }
    if !snapshot.threads.is_empty() {
        // server 偶尔推送 eventLogId=None、threads=[] 的中间态快照；
        // 不让它清掉已经渲染的线程列表，避免选中订阅与 UI 失步。
        s.threads = snapshot
            .threads
            .iter()
            .map(|t| {
                let (id, title) = thread_title(t);
                ThreadRow { id, title }
            })
            .collect();
    }
    if s.selected_thread.is_none() {
        s.selected_thread = s.threads.first().map(|t| t.id.clone());
        if let (Some(handle), Some(id)) = (&s.handle, &s.selected_thread) {
            handle.select_thread(Some(id.clone()));
        }
    }
}

fn non_empty_projects(snapshot: &ShellSnapshot) -> Option<Vec<String>> {
    let projects: Vec<String> = snapshot
        .projects
        .iter()
        .filter_map(|p| p.get("title").and_then(|v| v.as_str()).map(str::to_owned))
        .collect();
    (!projects.is_empty()).then_some(projects)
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
            ClientEvent::Shell(ShellStreamItem::SnapshotRequired)
            | ClientEvent::SnapshotRequired => {
                s.status = "HTTP shell snapshot 回退中…".to_owned();
            }
            ClientEvent::Shell(ShellStreamItem::Cursor { sequence }) => {
                s.status = format!("已同步 · sequence {sequence}");
            }
            ClientEvent::Thread {
                thread_id,
                item: ThreadStreamItem::Snapshot { projection, .. },
            } => {
                if s.selected_thread.as_deref() == Some(thread_id.as_str()) {
                    s.timeline = projection.visible_turn_items;
                }
            }
            ClientEvent::Thread {
                thread_id,
                item: ThreadStreamItem::TextDelta { item_id, delta, .. },
            } => {
                if s.selected_thread.as_deref() == Some(thread_id.as_str())
                    && let (Some(id), Some(delta)) = (item_id, delta)
                    && let Some(entry) = s.timeline.iter_mut().find(|e| e.source_item_id == id)
                {
                    match &mut entry.item {
                        t3_contracts::TurnItem::UserMessage { text }
                        | t3_contracts::TurnItem::AssistantMessage { text, .. }
                        | t3_contracts::TurnItem::Reasoning { text, .. } => {
                            text.push_str(&delta);
                        }
                        _ => {}
                    }
                }
            }
            ClientEvent::CommandResult { result, .. } => {
                s.status = match result {
                    Ok(value) => format!(
                        "命令已接受 · seq {}",
                        value.get("sequence").and_then(|v| v.as_u64()).unwrap_or(0)
                    ),
                    Err(msg) => format!("命令失败: {msg}"),
                };
                changed = true;
            }
            ClientEvent::State(RpcState::Failed(msg)) => {
                s.status = format!("连接失败: {msg}");
            }
            ClientEvent::State(RpcState::Connecting) => {
                s.status = "正在连接…".to_owned();
            }
            ClientEvent::State(_)
            | ClientEvent::Config(_)
            | ClientEvent::Shell(_)
            | ClientEvent::Thread { .. }
            | ClientEvent::Cancelled { .. }
            | ClientEvent::Raw { .. } => {}
        }
    }
    s.rx = Some(rx);
    if s.rx.is_some() {
        tx.wake_after(std::time::Duration::from_millis(POLL_MS));
    }
    changed
}

fn thread_list(s: &AppState, t: &tok::Theme) -> El {
    let mut col_el = col()
        .w(240.0)
        .h_full()
        .fill(t.bg)
        .px(10.0)
        .py(10.0)
        .gap(4.0)
        .child(text("Threads").font(type_::TITLE).color(t.text));
    for row_data in &s.threads {
        let selected = s.selected_thread.as_deref() == Some(row_data.id.as_str());
        let id = row_data.id.clone();
        let label = if selected {
            format!("▸ {}", row_data.title)
        } else {
            format!("  {}", row_data.title)
        };
        col_el = col_el.child(
            row()
                .w_full()
                .px(8.0)
                .py(6.0)
                .fill(if selected { t.hover } else { t.card })
                .on_press(move |s: &mut AppState, _: &mut Tx| {
                    s.selected_thread = Some(id.clone());
                    s.timeline.clear();
                    if let Some(handle) = &s.handle {
                        handle.select_thread(Some(id.clone()));
                    }
                })
                .child(text(label).font(type_::BODY).color(t.text)),
        );
    }
    col_el.scroll(rune::ScrollSpec {
        stick_bottom: false,
    })
}

fn timeline(s: &AppState, t: &tok::Theme) -> El {
    let mut col_el = col().w_full().h_full().px(20.0).py(14.0).gap(10.0);
    if s.timeline.is_empty() {
        return col_el.child(
            text("选择一个线程，时间线将在 subscribeThread 快照到达后显示")
                .font(type_::BODY)
                .color(t.text_secondary),
        );
    }
    let kit = Kit::neutral(true);
    for (idx, item) in s.timeline.iter().enumerate() {
        let label = item.item.label().to_owned();
        let md = item.item.markdown();
        let mut card = col()
            .key(format!("turn-item-{idx}"))
            .w_full()
            .px(12.0)
            .py(8.0)
            .fill(t.card)
            .gap(4.0)
            .child(text(label).font(type_::LABEL).color(t.indicator));
        card = if md.trim().is_empty() {
            card.child(text("—").font(type_::BODY).color(t.text_secondary))
        } else {
            card.child(Markdown::new(md).build(&kit))
        };
        col_el = col_el.child(card);
    }
    col_el.scroll(rune::ScrollSpec {
        stick_bottom: false,
    })
}

fn view(s: &AppState, cx: &mut Cx<AppState>) -> El {
    let t = tok::theme(true);
    cx.titlebar_height(TITLEBAR_H);
    cx.caption_color(if cx.system_dark() {
        Color::WHITE
    } else {
        Color::BLACK
    });

    col()
        .w_full()
        .h_full()
        .fill(t.bg)
        .child(titlebar(s, cx, &t))
        .child(
            col()
                .w_full()
                .grow(1.0)
                .px(12.0)
                .py(10.0)
                .gap(10.0)
                .child(
                    row()
                        .w_full()
                        .gap(8.0)
                        .items_center()
                        .child(icon_button(
                            "connect",
                            &icons::PLAY,
                            "连接",
                            "连接 t3code server",
                            s.rx.is_none(),
                            |_: &mut AppState, _: &mut Tx| {},
                            &t,
                        ))
                        .child(text(&s.status).font(type_::LABEL).color(t.text_secondary))
                        .child(
                            text(&s.server_url)
                                .font(type_::LABEL)
                                .color(t.text_secondary),
                        ),
                )
                .child(
                    text(format!(
                        "项目 {} · 线程 {} · 时间线 {} 项",
                        s.projects.len(),
                        s.threads.len(),
                        s.timeline.len()
                    ))
                    .font(type_::LABEL)
                    .color(t.text_secondary),
                )
                .child(
                    row()
                        .w_full()
                        .grow(1.0)
                        .gap(10.0)
                        .child(thread_list(s, &t))
                        .child(timeline(s, &t).grow(1.0)),
                )
                .child(composer(s, &t)),
        )
}

fn titlebar(s: &AppState, cx: &Cx<AppState>, t: &tok::Theme) -> El {
    let insets = cx.chrome_insets();
    let full = cx.is_full_screen();
    let maximized = cx.is_maximized();
    let button = |key: &'static str, label: &'static str, on_press: fn(&mut AppState, &mut Tx)| {
        row()
            .key(key)
            .w(34.0)
            .h(28.0)
            .radius(6.0)
            .center()
            .fill(t.hover.alpha(0.45))
            .hover(t.hover)
            .press(t.press)
            .role("button")
            .label(label)
            .on_press(on_press)
            .child(text(label).font(type_::LABEL).color(t.text))
    };
    let connected = s.rx.is_some();
    row()
        .key("titlebar")
        .w_full()
        .h(TITLEBAR_H)
        .fill(t.card)
        .window_drag()
        .items_center()
        .pl(insets.leading + 12.0)
        .pr(insets.trailing + 12.0)
        .gap(8.0)
        .child(text("aa-t3code").font(type_::TITLE).color(t.text))
        .child(el().grow(1.0))
        .child(
            text(if connected {
                "● 已连接"
            } else {
                "○ 未连接"
            })
            .font(type_::LABEL)
            .color(if connected {
                oklch(0.74, 0.16, 145.0)
            } else {
                t.text_secondary
            }),
        )
        .child(button(
            "minimize",
            "—",
            |_: &mut AppState, tx: &mut Tx| tx.minimize(),
        ))
        .child(button(
            "maximize",
            if maximized { "❐" } else { "□" },
            |_: &mut AppState, tx: &mut Tx| tx.toggle_maximized(),
        ))
        .child(button(
            "fullscreen",
            if full { "⤡" } else { "⛶" },
            |_: &mut AppState, tx: &mut Tx| tx.toggle_full_screen(),
        ))
}

fn composer(s: &AppState, t: &tok::Theme) -> El {
    let input = text_input(&s.composer, TextStyle::new(14.0, 400.0))
        .key("composer")
        .single_line()
        .grow(1.0)
        .padding(8.0)
        .radius(6.0)
        .fill(t.card)
        .color(t.text)
        .placeholder("输入消息并发送…", t.text_secondary)
        .label("Message")
        .on_edit(|s: &mut AppState| &mut s.composer);
    let send = row()
        .key("send")
        .px(14.0)
        .py(8.0)
        .radius(6.0)
        .fill(t.indicator)
        .role("button")
        .label("Send")
        .on_press(|s: &mut AppState, _: &mut Tx| {
            let text = s.composer.text.trim().to_owned();
            let (Some(handle), Some(thread_id)) = (&s.handle, s.selected_thread.clone()) else {
                return;
            };
            if text.is_empty() {
                return;
            }
            s.composer.text.clear();
            s.composer.set_caret(0);
            let command_id = t3_client::commands::new_command_id();
            let message_id = t3_client::commands::new_command_id();
            handle.dispatch_command(t3_client::commands::send_user_message(
                &command_id,
                &thread_id,
                &message_id,
                &text,
            ));
            s.status = format!("已发送命令 {command_id}");
        })
        .child(text("Send").font(type_::LABEL).color(t.bg));
    row()
        .w_full()
        .gap(8.0)
        .items_center()
        .child(input)
        .child(send)
}

fn main() {
    let spec = AppSpec {
        poll: Some(poll),
        ..AppSpec::new("aa-t3code", (WINDOW_W, WINDOW_H), initial, view)
    };
    App::new(spec)
        .titlebar(Titlebar::new(TITLEBAR_H).own_frame(true))
        .run();
}
