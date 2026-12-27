//! aa-t3code —— 直连 t3code server 的 Rune 原生 GUI 客户端。
//!
//! 网络跑在 `t3_client::supervisor` 后台线程，Rune `poll` 只消费 channel 里的
//! [`ClientEvent`] 更新状态与视图，不把网络/状态机写进 view 代码。

#![forbid(unsafe_code)]

use std::sync::mpsc::Receiver;

use aa_ui_rune::{icon_button, icons};
use rune::tok::{self, type_};
use rune::{
    App, AppSpec, Color, Cx, Drag, El, Phase, TextEdit, TextStyle, Titlebar, Tx, col, el, oklch,
    row, text, text_input,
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
/// 对齐 aacode/zed 的 `TITLE_BAR_MIN_HEIGHT`（1.75×16px），比原来 44px 更紧凑。
const TITLEBAR_H: f32 = 34.0;
/// t3code `threadSidebarWidth.ts`：默认 16rem、最小 13rem、主内容至少 40rem。
const SIDEBAR_DEFAULT_W: f32 = 256.0;
const SIDEBAR_MIN_W: f32 = 208.0;
const MAIN_CONTENT_MIN_W: f32 = 640.0;
const POLL_MS: u64 = 100;

struct ThreadRow {
    id: String,
    title: String,
    project_title: String,
    status: String,
    provider: String,
    updated_at: String,
}

struct AppState {
    server_url: String,
    status: String,
    projects: Vec<String>,
    threads: Vec<ThreadRow>,
    selected_thread: Option<String>,
    timeline: Vec<ProjectedTurnItem>,
    composer: TextEdit,
    sidebar_open: bool,
    sidebar_width: f32,
    project_scope: Option<String>,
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
                    sidebar_open: true,
                    sidebar_width: SIDEBAR_DEFAULT_W,
                    project_scope: None,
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
        sidebar_open: true,
        sidebar_width: SIDEBAR_DEFAULT_W,
        project_scope: None,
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

fn json_str(value: &serde_json::Value, key: &str) -> String {
    value
        .get(key)
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_owned()
}

fn thread_row(
    value: &serde_json::Value,
    project_titles: &std::collections::HashMap<String, String>,
) -> ThreadRow {
    let id = json_str(value, "id");
    let title = json_str(value, "title");
    let title = if title.is_empty() { id.clone() } else { title };
    let status = json_str(value, "status");
    let provider = json_str(value, "providerInstanceId");
    // ISO 时间 "2026-12-27T20:34:11.247Z" → "12-27 20:34"（对齐 t3code 行首右侧时间）
    let updated_at = json_str(value, "updatedAt")
        .get(5..16)
        .map(|s| s.replace('T', " "))
        .unwrap_or_default();
    ThreadRow {
        project_title: project_titles
            .get(&json_str(value, "projectId"))
            .cloned()
            .unwrap_or_default(),
        id,
        title,
        status,
        provider,
        updated_at,
    }
}

fn apply_shell_snapshot(s: &mut AppState, snapshot: ShellSnapshot) {
    if let Some(projects) = non_empty_projects(&snapshot) {
        s.projects = projects;
    }
    if !snapshot.threads.is_empty() {
        // server 偶尔推送 eventLogId=None、threads=[] 的中间态快照；
        // 不让它清掉已经渲染的线程列表，避免选中订阅与 UI 失步。
        let project_titles: std::collections::HashMap<String, String> = snapshot
            .projects
            .iter()
            .filter_map(|p| {
                let id = json_str(p, "id");
                let title = json_str(p, "title");
                (!id.is_empty() && !title.is_empty()).then_some((id, title))
            })
            .collect();
        s.threads = snapshot
            .threads
            .iter()
            .map(|t| thread_row(t, &project_titles))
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

/// t3code `threadSidebarWidth.ts` 的宽度约束：最小 13rem，主内容至少 40rem。
fn clamp_sidebar_width(width: f32, viewport_w: f32) -> f32 {
    let max = (viewport_w - MAIN_CONTENT_MIN_W).max(SIDEBAR_MIN_W);
    width.clamp(SIDEBAR_MIN_W, max)
}

/// 左侧栏：参考 t3code `Sidebar` 与 aacode `sidebar.rs` 的结构——
/// 固定 header（折叠按钮 + 标题 + 项目数），下面是项目与线程列表（仅列表滚动），
/// 右缘有可拖拽宽度手柄（双击复位）。
fn sidebar(s: &AppState, cx: &mut Cx<AppState>, t: &tok::Theme) -> El {
    let width = clamp_sidebar_width(s.sidebar_width, cx.window_size().0);
    let mut col_el = col().w(width - 4.0).h_full().fill(t.bg).gap(4.0);
    col_el = col_el.child(
        row()
            .key("sidebar-toggle")
            .w_full()
            .h(28.0)
            .px(10.0)
            .gap(6.0)
            .items_center()
            .fill(t.card)
            .hover(t.hover)
            .role("button")
            .label("折叠侧边栏")
            .on_press(|s: &mut AppState, _: &mut Tx| s.sidebar_open = false)
            .child(text("☰").font(type_::LABEL).color(t.text_secondary))
            .child(text("Threads").font(type_::TITLE).color(t.text))
            .child(el().grow(1.0))
            .child(
                text(format!("{}", s.threads.len()))
                    .font(type_::LABEL)
                    .color(t.text_secondary),
            ),
    );
    let mut body = col().w_full().grow(1.0).px(8.0).py(6.0).gap(4.0);
    if !s.projects.is_empty() {
        body = body.child(
            text("PROJECTS")
                .font(type_::LABEL)
                .color(t.text_secondary.alpha(0.7)),
        );
        for (idx, project) in s.projects.iter().enumerate() {
            let scoped = s.project_scope.as_deref() == Some(project.as_str());
            let value = project.clone();
            body = body.child(
                row()
                    .key(format!("project-{idx}"))
                    .w_full()
                    .px(8.0)
                    .py(4.0)
                    .gap(6.0)
                    .radius(5.0)
                    .fill(if scoped { t.hover } else { t.card })
                    .hover(t.hover)
                    .on_press(move |s: &mut AppState, _: &mut Tx| {
                        s.project_scope = if s.project_scope.as_deref() == Some(value.as_str()) {
                            None
                        } else {
                            Some(value.clone())
                        };
                    })
                    .items_center()
                    .child(text("◆").font(type_::LABEL).color(t.indicator))
                    .child(text(project.clone()).font(type_::BODY).color(t.text)),
            );
        }
        if let Some(scope) = &s.project_scope {
            body = body.child(
                row()
                    .key("clear-scope")
                    .w_full()
                    .px(8.0)
                    .py(2.0)
                    .hover(t.hover)
                    .on_press(|s: &mut AppState, _: &mut Tx| s.project_scope = None)
                    .child(
                        text(format!("筛选: {scope} ×"))
                            .font(type_::LABEL)
                            .color(t.indicator),
                    ),
            );
        }
        body = body.child(text("").font(type_::LABEL).color(t.text_secondary));
    }
    body = body.child(
        text("THREADS")
            .font(type_::LABEL)
            .color(t.text_secondary.alpha(0.7)),
    );
    if s.threads.is_empty() {
        body = body.child(text("还没有线程").font(type_::BODY).color(t.text_secondary));
    }
    for row_data in s.threads.iter().filter(|t| {
        s.project_scope
            .as_deref()
            .is_none_or(|p| t.project_title == p)
    }) {
        let selected = s.selected_thread.as_deref() == Some(row_data.id.as_str());
        let id = row_data.id.clone();
        // t3code 默认三行布局（threadRowLayout.ts:79）：
        // top = 项目图标 + 项目名 + 时间；middle = 标题；bottom = 状态 + provider。
        let status_color = match row_data.status.as_str() {
            "failed" | "error" => oklch(0.65, 0.19, 25.0),
            "running" | "active" => oklch(0.74, 0.16, 145.0),
            _ => t.text_secondary,
        };
        body = body.child(
            col()
                .key(format!("thread-{}", row_data.id))
                .w_full()
                .px(8.0)
                .py(6.0)
                .gap(2.0)
                .radius(5.0)
                .fill(if selected { t.hover } else { t.card })
                .hover(t.hover)
                .on_press(move |s: &mut AppState, _: &mut Tx| {
                    s.selected_thread = Some(id.clone());
                    s.timeline.clear();
                    if let Some(handle) = &s.handle {
                        handle.select_thread(Some(id.clone()));
                    }
                })
                .child(
                    row()
                        .w_full()
                        .gap(4.0)
                        .items_center()
                        .child(text("◆").font(type_::LABEL).color(t.indicator))
                        .child(
                            text(row_data.project_title.clone())
                                .font(type_::LABEL)
                                .color(t.text_secondary),
                        )
                        .child(el().grow(1.0))
                        .child(
                            text(row_data.updated_at.clone())
                                .font(type_::LABEL)
                                .color(t.text_secondary),
                        ),
                )
                .child(text(row_data.title.clone()).font(type_::BODY).color(t.text))
                .child(
                    row()
                        .w_full()
                        .gap(6.0)
                        .items_center()
                        .child(
                            text(row_data.status.clone())
                                .font(type_::LABEL)
                                .color(status_color),
                        )
                        .child(
                            text(row_data.provider.clone())
                                .font(type_::LABEL)
                                .color(t.text_secondary),
                        ),
                ),
        );
    }
    col_el = col_el.child(body.scroll(rune::ScrollSpec {
        stick_bottom: false,
    }));
    let handle = el()
        .key("sidebar-resize")
        .w(4.0)
        .h_full()
        .fill(t.bg)
        .hover(t.hover)
        .role("button")
        .label("拖动调整侧边栏宽度")
        .on_drag(|s: &mut AppState, d: &mut Drag, _: &mut Tx| {
            let viewport_w = WINDOW_W;
            match d.phase {
                Phase::Down => d.data = s.sidebar_width,
                Phase::Move => {
                    s.sidebar_width = clamp_sidebar_width(d.data + d.dx, viewport_w);
                }
                Phase::Up => {
                    // 双击复位宽度（aacode SidebarResetWidth）；拖动过 4pt 不会计为双击。
                    if d.clicks == 2 {
                        s.sidebar_width = SIDEBAR_DEFAULT_W;
                    }
                }
            }
        });
    row().w(width).h_full().gap(0.0).child(col_el).child(handle)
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
                        .child(if s.sidebar_open {
                            sidebar(s, cx, &t)
                        } else {
                            el()
                        })
                        .child(timeline(s, &t).grow(1.0)),
                )
                .child(composer(s, &t)),
        )
}

/// 标题栏：参考 aacode 的 `TitleBar`（Catppuccin crust 底色、项目 / 线程标题、状态右侧）。
///
/// 窗口三按钮不在这里自绘：Rune 的 `own_frame(true)` 按桌面 `button-layout`
/// （GNOME gsettings / KWin kwinrc / XDG portal）决定按钮在左、右还是分列，
/// 与 aacode `WindowButtonLayout` 一致。用 `cx.chrome_insets()` 让内容避开它们。
fn titlebar(s: &AppState, cx: &Cx<AppState>, t: &tok::Theme) -> El {
    let insets = cx.chrome_insets();
    let connected = s.rx.is_some();
    let thread_title = s
        .selected_thread
        .as_deref()
        .and_then(|id| s.threads.iter().find(|row| row.id == id))
        .map(|row| row.title.as_str())
        .unwrap_or("New Thread")
        .to_owned();
    let bar = row()
        .key("titlebar")
        .w_full()
        .h(TITLEBAR_H)
        .fill(if cx.system_dark() {
            // aacode: title_bar_background = crust #181926
            oklch(0.175, 0.012, 265.0)
        } else {
            oklch(0.94, 0.008, 265.0)
        })
        .window_drag()
        .items_center()
        .pl(insets.leading + 12.0)
        .pr(insets.trailing + 12.0)
        .gap(6.0);
    let mut bar = bar;
    if !s.sidebar_open {
        bar = bar.child(
            row()
                .key("sidebar-expand")
                .w(24.0)
                .h(24.0)
                .radius(5.0)
                .center()
                .hover(t.hover)
                .role("button")
                .label("展开侧边栏")
                .on_press(|s: &mut AppState, _: &mut Tx| s.sidebar_open = true)
                .child(text("☰").font(type_::LABEL).color(t.text)),
        );
    }
    bar = bar.child(text("aa-t3code").font(type_::LABEL).color(t.text_secondary));
    if !s.projects.is_empty() {
        bar = bar
            .child(
                text("/")
                    .font(type_::LABEL)
                    .color(t.text_secondary.alpha(0.6)),
            )
            .child(
                text(s.projects[0].clone())
                    .font(type_::LABEL)
                    .color(t.text_secondary),
            );
    }
    bar = bar
        .child(
            text("/")
                .font(type_::LABEL)
                .color(t.text_secondary.alpha(0.6)),
        )
        .child(text(thread_title).font(type_::LABEL).color(t.text))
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
        );
    bar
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

#[cfg(test)]
mod tests {
    use super::*;

    fn empty_state() -> AppState {
        AppState {
            server_url: String::new(),
            status: String::new(),
            projects: Vec::new(),
            threads: Vec::new(),
            selected_thread: None,
            timeline: Vec::new(),
            composer: TextEdit::default(),
            sidebar_open: true,
            sidebar_width: SIDEBAR_DEFAULT_W,
            project_scope: None,
            rx: None,
            handle: None,
        }
    }

    #[test]
    fn transient_empty_snapshot_does_not_wipe_visible_rows() {
        let mut s = empty_state();
        apply_shell_snapshot(
            &mut s,
            ShellSnapshot {
                event_log_id: Some("log-1".into()),
                projects: vec![serde_json::json!({ "title": "t3code" })],
                threads: vec![serde_json::json!({ "id": "t1", "title": "New thread" })],
                archived_threads: Vec::new(),
            },
        );
        assert_eq!(s.projects, ["t3code"]);
        assert_eq!(s.threads.len(), 1);
        assert_eq!(s.selected_thread.as_deref(), Some("t1"));

        // HTTP 回退偶尔返回 eventLogId=None 的中间态空快照，不应清空已渲染列表。
        apply_shell_snapshot(&mut s, ShellSnapshot::default());
        assert_eq!(s.projects, ["t3code"]);
        assert_eq!(s.threads.len(), 1);
        assert_eq!(s.selected_thread.as_deref(), Some("t1"));
    }

    #[test]
    fn sidebar_width_respects_t3code_bounds() {
        assert_eq!(clamp_sidebar_width(100.0, WINDOW_W), SIDEBAR_MIN_W);
        assert_eq!(clamp_sidebar_width(320.0, WINDOW_W), 320.0);
        // 1200 - 640 = 560 是最大宽度，保证主内容区至少 40rem。
        assert_eq!(clamp_sidebar_width(900.0, WINDOW_W), 560.0);
    }
}
