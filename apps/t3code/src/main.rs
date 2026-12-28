//! aa-t3code —— 直连 t3code server 的 Rune 原生 GUI 客户端。
//!
//! 网络跑在 `t3_client::supervisor` 后台线程，Rune `poll` 只消费 channel 里的
//! [`ClientEvent`] 更新状态与视图，不把网络/状态机写进 view 代码。
//!
//! 视图与状态按功能拆到 `icons.rs`、`settings.rs`、`prefs.rs`、`theme.rs`。

#![forbid(unsafe_code)]

mod environments;
mod icons;
mod prefs;
mod settings;
mod theme;
mod window_buttons;

use std::sync::mpsc::Receiver;

use rune::tok::{self, type_};
use rune::{
    Align, App, AppSpec, Color, Cx, Drag, El, Phase, Side, TextEdit, TextStyle, Titlebar, Tx, col,
    el, icon, oklch, row, text, text_input,
};
use rune_kit::{Kit, Markdown, PopupItem, PopupList};
use t3_client::{
    ClientEvent, Cursor, RpcState, ShellApply, ShellState, SupervisorConfig, SupervisorHandle,
    TimelineState, discover_origin, mint_ws_ticket, spawn_supervisor,
};
use t3_contracts::{ShellSnapshot, ShellStreamItem};
use t3_protocol::ws_url;

use crate::settings::{ConnectLaunch, EnvironmentsView, ServerInfo, SettingsSection};

const WINDOW_W: f32 = 1200.0;
const WINDOW_H: f32 = 760.0;
/// 对齐 aacode/zed 的 `TITLE_BAR_MIN_HEIGHT`（1.75×16px），比原来 44px 更紧凑。
const TITLEBAR_H: f32 = 34.0;
/// t3code v0.1.18 `threadSidebarWidth.ts`：默认 16rem、最小 13rem、主内容至少 40rem。
const SIDEBAR_DEFAULT_W: f32 = prefs::DEFAULT_SIDEBAR_WIDTH;
const SIDEBAR_MIN_WIDTH_REM: f32 = 13.0;
const SIDEBAR_MIN_W: f32 = SIDEBAR_MIN_WIDTH_REM * 16.0;
const MAIN_CONTENT_MIN_W: f32 = 40.0 * 16.0;
/// `SidebarBrandWidthProbe` 实测的品牌区宽度（`index.css` + `SidebarChrome.tsx`）：
/// `workspace-titlebar-content-left`(50) + T3Wordmark(≈17) + gap(4) + "Code"(≈32)
/// + Electron 双按钮占位(2×28) + 探针 pr-3(12) ≈ 171pt。
const SIDEBAR_BRAND_W: f32 = 171.0;
/// t3code `SIDEBAR_COLLAPSE_DRAG_RATIO` = 0.75：拖到低于最小宽度的 25% 时折叠。
const SIDEBAR_COLLAPSE_DRAG_RATIO: f32 = 0.75;
const POLL_MS: u64 = 100;

fn text_edit_from(text: &str) -> TextEdit {
    let mut e = TextEdit::default();
    e.insert(text);
    e
}

fn color(hex_value: &str) -> Color {
    rune::hex(hex_value).expect("hard-coded hex color")
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct ProjectRow {
    id: String,
    title: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct ThreadRow {
    id: String,
    project_id: String,
    title: String,
    project_title: String,
    status: String,
    provider: String,
    updated_at: String,
}

struct AppState {
    server_url: String,
    status: String,
    shell: ShellState,
    projects: Vec<ProjectRow>,
    threads: Vec<ThreadRow>,
    selected_thread: Option<String>,
    timeline: TimelineState,
    composer: TextEdit,
    sidebar_search: TextEdit,
    sidebar_open: bool,
    right_panel_open: bool,
    window_control_layout: window_buttons::WindowButtonLayout,
    sidebar_width: f32,
    interface_font_size: u8,
    /// Appearance：Color scheme / Interface / Typography。
    theme_id: theme::ThemeId,
    appearance_mode: theme::AppearanceMode,
    appearance_contrast: u8,
    glass_opacity: u8,
    font_size_prompt: u8,
    font_size_code: u8,
    font_size_terminal: u8,
    font_family_sans: String,
    font_family_prompt: String,
    font_family_code: String,
    font_family_terminal: String,
    font_family_sans_edit: TextEdit,
    font_family_prompt_edit: TextEdit,
    font_family_code_edit: TextEdit,
    font_family_terminal_edit: TextEdit,
    word_wrap: bool,
    separate_fonts: bool,
    shared_panel_width: bool,
    chat_width: String,
    right_panel_width: f32,
    per_thread_panel_widths: std::collections::HashMap<String, f32>,
    usage_limits_show_used: bool,
    language: String,
    timestamp_format: String,
    /// 当前按项目筛选的 project id。
    project_scope: Option<String>,
    /// Projects 按钮的弹出菜单是否打开。
    projects_menu_open: bool,
    settings_open: bool,
    settings_section: SettingsSection,
    settings_search: TextEdit,
    /// t3code `LocalEnvironmentSetting` 的开关状态（`This app` 设置区块）。
    local_environment_enabled: bool,
    /// 本地环境开关的确认弹窗（`Turn off/on local environment?`）。
    local_env_confirm_open: bool,
    server_info: ServerInfo,
    /// t3code `ConnectionCatalogDocument` 与 `ClientSettings` 的本地持久化状态。
    env_catalog: environments::ConnectionCatalogDocument,
    env_client_settings: environments::ClientSettings,
    env_view: EnvironmentsView,
    env_map_query: TextEdit,
    env_map_selected: Option<String>,
    env_map_help_open: bool,
    /// t3code `FleetCanvas` 的缩放倍率，0.5..=2.0，Fit 复位 1.0。
    env_map_zoom: f32,
    env_add_open: bool,
    env_host: TextEdit,
    env_pairing_code: TextEdit,
    env_error: String,
    env_rename_id: Option<String>,
    env_rename: TextEdit,
    env_load_balancing_open: bool,
    env_pr_routing_open: bool,
    env_routes_open: Option<(String, String)>,
    display_select_open: Option<&'static str>,
    launch: Option<ConnectLaunch>,
    rx: Option<Receiver<ClientEvent>>,
    handle: Option<SupervisorHandle>,
}

impl AppState {
    fn theme(&self) -> theme::Theme {
        theme::Theme::from_prefs(
            self.theme_id,
            self.appearance_mode,
            self.appearance_contrast,
        )
    }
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
    let launch = if let Some(ticket) = ticket {
        Some(ConnectLaunch::Ticket {
            http_origin: http_origin.clone(),
            ticket,
        })
    } else {
        token.map(|token| ConnectLaunch::Token {
            http_origin: http_origin.clone(),
            token,
        })
    };

    let mut server_url = ws;
    let (status, rx, handle) = match launch.as_ref().map(spawn_from_launch) {
        Some(Ok((actual_ws, rx, handle))) => {
            server_url = actual_ws;
            (
                "已发起连接，等待 snapshot…".to_owned(),
                Some(rx),
                Some(handle),
            )
        }
        Some(Err(message)) => (message, None, None),
        None => (
            format!("未提供凭据 · {server_url}（用 --token=<credential> 或 --ws-ticket=<ticket>）"),
            None,
            None,
        ),
    };
    base_state(server_url, status, rx, handle, launch)
}

/// 启动成功时返回实际使用的 `ws_url` 与后台通道；供首次启动和设置页 Connect 重试复用。
fn spawn_from_launch(
    launch: &ConnectLaunch,
) -> Result<(String, Receiver<ClientEvent>, SupervisorHandle), String> {
    let (http_origin, ws) = match launch {
        ConnectLaunch::Ticket { http_origin, .. } | ConnectLaunch::Token { http_origin, .. } => {
            (http_origin.clone(), ws_url(http_origin, false, 1))
        }
    };
    match launch {
        ConnectLaunch::Ticket { ticket, .. } => {
            let (rx, handle) =
                start_supervisor(ws.clone(), http_origin, ticket.clone(), String::new());
            Ok((ws, rx, handle))
        }
        ConnectLaunch::Token { token, .. } => {
            let creds =
                mint_ws_ticket(&http_origin, token).map_err(|e| format!("换票失败: {e}"))?;
            let (rx, handle) =
                start_supervisor(ws.clone(), http_origin, creds.ws_ticket, creds.cookie);
            Ok((ws, rx, handle))
        }
    }
}

/// 设置页 Environments 的 Connect 按钮：仅在当前没有活动连接时重新发起。
fn connect(s: &mut AppState) {
    if s.rx.is_some() {
        return;
    }
    let Some(launch) = s.launch.clone() else {
        s.status = format!(
            "未提供凭据 · {}（用 --token=<credential> 或 --ws-ticket=<ticket>）",
            s.server_url
        );
        return;
    };
    match spawn_from_launch(&launch) {
        Ok((ws, rx, handle)) => {
            s.server_url = ws;
            s.rx = Some(rx);
            s.handle = Some(handle);
            s.status = "已发起连接，等待 snapshot…".to_owned();
        }
        Err(message) => {
            s.status = message;
        }
    }
}

fn device_defaults() -> prefs::UiPrefs {
    prefs::UiPrefs::default()
}

fn restore_device_defaults(s: &mut AppState) {
    let defaults = device_defaults();
    s.sidebar_open = defaults.sidebar_open;
    s.interface_font_size = defaults.interface_font_size;
    s.sidebar_width = clamp_sidebar_width(defaults.sidebar_width, WINDOW_W, s.interface_font_size);
    persist_ui(s);
}

fn nudge_sidebar_width(s: &mut AppState, delta: f32) {
    s.sidebar_width = clamp_sidebar_width(s.sidebar_width + delta, WINDOW_W, s.interface_font_size);
    persist_ui(s);
}

fn set_interface_font_size(s: &mut AppState, size: u8) {
    s.interface_font_size = size.clamp(
        prefs::MIN_INTERFACE_FONT_SIZE,
        prefs::MAX_INTERFACE_FONT_SIZE,
    );
    s.sidebar_width = clamp_sidebar_width(s.sidebar_width, WINDOW_W, s.interface_font_size);
    persist_ui(s);
}

fn base_state(
    server_url: String,
    status: String,
    rx: Option<Receiver<ClientEvent>>,
    handle: Option<SupervisorHandle>,
    launch: Option<ConnectLaunch>,
) -> AppState {
    let prefs = if rune::is_headless() {
        prefs::UiPrefs::default()
    } else {
        prefs::load()
    };
    let (settings_open, settings_section, settings_search, server_info) = settings::default_state();
    AppState {
        server_url,
        status,
        shell: ShellState::new(),
        projects: Vec::new(),
        threads: Vec::new(),
        selected_thread: None,
        timeline: TimelineState::new(),
        composer: TextEdit::default(),
        sidebar_search: TextEdit::default(),
        sidebar_open: prefs.sidebar_open,
        right_panel_open: false,
        window_control_layout: window_buttons::WindowButtonLayout::read_from_system(),
        sidebar_width: clamp_sidebar_width(
            prefs.sidebar_width,
            WINDOW_W,
            prefs.interface_font_size,
        ),
        interface_font_size: prefs.interface_font_size,
        theme_id: theme::ThemeId::from_pref(&prefs.theme_id),
        appearance_mode: theme::AppearanceMode::from_pref(&prefs.appearance_mode),
        appearance_contrast: prefs.appearance_contrast,
        glass_opacity: prefs.glass_opacity,
        font_size_prompt: prefs.font_size_prompt,
        font_size_code: prefs.font_size_code,
        font_size_terminal: prefs.font_size_terminal,
        font_family_sans: prefs.font_family_sans.clone(),
        font_family_prompt: prefs.font_family_prompt.clone(),
        font_family_code: prefs.font_family_code.clone(),
        font_family_terminal: prefs.font_family_terminal.clone(),
        font_family_sans_edit: text_edit_from(&prefs.font_family_sans),
        font_family_prompt_edit: text_edit_from(&prefs.font_family_prompt),
        font_family_code_edit: text_edit_from(&prefs.font_family_code),
        font_family_terminal_edit: text_edit_from(&prefs.font_family_terminal),
        word_wrap: prefs.word_wrap,
        separate_fonts: prefs.separate_fonts,
        shared_panel_width: prefs.shared_panel_width,
        chat_width: prefs.chat_width.clone(),
        right_panel_width: prefs.right_panel_width,
        per_thread_panel_widths: std::collections::HashMap::new(),
        usage_limits_show_used: prefs.usage_limits_show_used,
        language: prefs.language.clone(),
        timestamp_format: prefs.timestamp_format.clone(),
        project_scope: None,
        projects_menu_open: false,
        settings_open,
        settings_section,
        settings_search,
        local_environment_enabled: prefs.local_environment_enabled,
        local_env_confirm_open: false,
        server_info,
        env_catalog: if rune::is_headless() {
            environments::ConnectionCatalogDocument::default()
        } else {
            environments::load_catalog()
        },
        env_client_settings: if rune::is_headless() {
            environments::ClientSettings::default()
        } else {
            environments::load_client_settings()
        },
        env_view: EnvironmentsView::from_pref(&prefs.environments_view),
        env_map_query: TextEdit::default(),
        env_map_selected: None,
        env_map_help_open: false,
        env_map_zoom: 1.0,
        env_add_open: false,
        env_host: TextEdit::default(),
        env_pairing_code: TextEdit::default(),
        env_error: String::new(),
        env_rename_id: None,
        env_rename: TextEdit::default(),
        env_load_balancing_open: false,
        env_pr_routing_open: false,
        env_routes_open: None,
        display_select_open: None,
        launch,
        rx,
        handle,
    }
}

/// 把环境目录写到本地配置（headless 验证运行不落盘）。
fn persist_env_catalog(s: &AppState) {
    if !rune::is_headless() {
        environments::save_catalog(&s.env_catalog);
    }
}

/// 把 client settings 写到本地配置（headless 验证运行不落盘）。
fn persist_client_settings(s: &AppState) {
    if !rune::is_headless() {
        environments::save_client_settings(&s.env_client_settings);
    }
}

/// 把侧边栏宽度与折叠状态写到本地配置（headless 验证运行不落盘）。
fn persist_ui(s: &AppState) {
    if rune::is_headless() {
        return;
    }
    prefs::save(&prefs::UiPrefs {
        sidebar_open: s.sidebar_open,
        sidebar_width: s.sidebar_width,
        interface_font_size: s.interface_font_size,
        font_size_interface: s.interface_font_size,
        environments_view: s.env_view.as_pref().to_owned(),
        local_environment_enabled: s.local_environment_enabled,
        theme_id: s.theme_id.as_pref().to_owned(),
        appearance_mode: s.appearance_mode.as_pref().to_owned(),
        appearance_contrast: s.appearance_contrast,
        glass_opacity: s.glass_opacity,
        font_size_prompt: s.font_size_prompt,
        font_size_code: s.font_size_code,
        font_size_terminal: s.font_size_terminal,
        font_family_sans: s.font_family_sans.clone(),
        font_family_prompt: s.font_family_prompt.clone(),
        font_family_code: s.font_family_code.clone(),
        font_family_terminal: s.font_family_terminal.clone(),
        word_wrap: s.word_wrap,
        separate_fonts: s.separate_fonts,
        shared_panel_width: s.shared_panel_width,
        chat_width: s.chat_width.clone(),
        right_panel_width: s.right_panel_width,
        usage_limits_show_used: s.usage_limits_show_used,
        language: s.language.clone(),
        timestamp_format: s.timestamp_format.clone(),
    });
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

fn project_rows(shell: &ShellState) -> Vec<ProjectRow> {
    shell
        .projects
        .iter()
        .filter_map(|p| {
            let id = json_str(p, "id");
            if id.is_empty() {
                return None;
            }
            let title = json_str(p, "title");
            Some(ProjectRow {
                title: if title.is_empty() { id.clone() } else { title },
                id,
            })
        })
        .collect()
}

fn thread_row(value: &serde_json::Value, shell: &ShellState) -> ThreadRow {
    let id = json_str(value, "id");
    let title = json_str(value, "title");
    let title = if title.is_empty() { id.clone() } else { title };
    let project_id = json_str(value, "projectId");
    let status = json_str(value, "status");
    let provider = json_str(value, "providerInstanceId");
    // ISO 时间 "2026-12-27T20:34:11.247Z" → "12-27 20:34"（对齐 t3code 行首右侧时间）
    let updated_at = json_str(value, "updatedAt")
        .get(5..16)
        .map(|s| s.replace('T', " "))
        .unwrap_or_default();
    ThreadRow {
        project_title: shell.project_title(&project_id).unwrap_or("").to_owned(),
        id,
        project_id,
        title,
        status,
        provider,
        updated_at,
    }
}

/// 从领域状态 `ShellState` 派生视图行，并在选中线程/项目被删除时回退。
fn refresh_shell_rows(s: &mut AppState) {
    s.projects = project_rows(&s.shell);
    s.threads = s
        .shell
        .threads
        .iter()
        .map(|t| thread_row(t, &s.shell))
        .collect();
    if let Some(scope) = s.project_scope.clone()
        && !s.projects.iter().any(|p| p.id == scope)
    {
        s.project_scope = None;
    }
    let selected_exists = s
        .selected_thread
        .as_deref()
        .is_some_and(|id| s.threads.iter().any(|t| t.id == id));
    if !selected_exists {
        let next = s.threads.first().map(|t| t.id.clone());
        s.selected_thread = next.clone();
        s.timeline.clear();
        if let Some(handle) = &s.handle {
            handle.select_thread(next);
        }
    }
}

fn apply_shell_item(s: &mut AppState, item: &ShellStreamItem) -> ShellApply {
    // `MissingThread`：线程被 shell 省略（旧 settled/subagent）时找不到 patch 目标，
    // 忽略该行并等待后续快照补齐，不影响已渲染列表。
    let outcome = s.shell.apply_item(item);
    if outcome == ShellApply::Applied {
        refresh_shell_rows(s);
    }
    outcome
}

#[cfg_attr(not(test), allow(dead_code))]
fn apply_shell_snapshot(s: &mut AppState, snapshot: ShellSnapshot) -> ShellApply {
    apply_shell_item(s, &ShellStreamItem::Snapshot { snapshot })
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
                settings::apply_config(s, &config);
                s.env_catalog.upsert_target(environments::StoredTarget {
                    environment_id: config.environment.environment_id.clone(),
                    label: config.environment.label.clone(),
                    http_base_url: s.server_url.clone(),
                });
                if s.env_catalog.targets.len() == 1 {
                    s.env_catalog
                        .set_pinned(&config.environment.environment_id, true);
                }
                persist_env_catalog(s);
                s.status = format!(
                    "已连接 · {} · server {}",
                    config.environment.label, config.environment.server_version
                );
            }
            ClientEvent::Shell(item) => {
                let outcome = apply_shell_item(s, &item);
                match item {
                    ShellStreamItem::Snapshot { .. } => {}
                    ShellStreamItem::Cursor { sequence } => {
                        s.status = format!("已同步 · sequence {sequence}");
                    }
                    ShellStreamItem::SnapshotRequired => {
                        s.status = "HTTP shell snapshot 回退中…".to_owned();
                    }
                    delta
                        if outcome == ShellApply::Applied && delta.cursor_sequence().is_some() =>
                    {
                        s.status = format!(
                            "侧边栏已更新 · seq {}",
                            delta.cursor_sequence().unwrap_or_default()
                        );
                    }
                    _ => {}
                }
            }
            ClientEvent::SnapshotRequired => {
                s.status = "HTTP shell snapshot 回退中…".to_owned();
            }
            ClientEvent::Thread { thread_id, item } => {
                if s.selected_thread.as_deref() == Some(thread_id.as_str()) {
                    s.timeline.apply_stream_item(&item);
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

/// t3code v0.1.18 `resolveThreadSidebarMinimumWidth`：
/// `max(13rem, 13 * fontSizeInterface, ceil(brandWidth))`。
fn resolve_sidebar_minimum_width(interface_font_size: u8) -> f32 {
    SIDEBAR_MIN_W
        .max(SIDEBAR_MIN_WIDTH_REM * f32::from(interface_font_size))
        .max(SIDEBAR_BRAND_W.ceil())
}

/// t3code `clampThreadSidebarWidth` + `resolveThreadSidebarMaximumWidth`。
fn clamp_sidebar_width(width: f32, viewport_w: f32, interface_font_size: u8) -> f32 {
    let min = resolve_sidebar_minimum_width(interface_font_size);
    let max = (viewport_w - MAIN_CONTENT_MIN_W).max(min);
    width.clamp(min, max)
}

/// 拖过最小宽度的 25% 时折叠侧边栏（t3code `SIDEBAR_COLLAPSE_DRAG_RATIO`）。
fn should_collapse_on_drag(raw_width: f32, interface_font_size: u8) -> bool {
    raw_width
        < resolve_sidebar_minimum_width(interface_font_size) * (1.0 - SIDEBAR_COLLAPSE_DRAG_RATIO)
}

/// 侧边栏底部的图标按钮（与 t3code SidebarUtilityItem 同构）。
fn sidebar_icon_button(
    key: &'static str,
    glyph: &'static rune::Icon,
    label: &'static str,
    help: &'static str,
    st: theme::SidebarStyle,
    handler: impl Fn(&mut AppState, &mut Tx) + 'static,
) -> El {
    el().key(key)
        .role("button")
        .label(label)
        .help(help)
        .size(28.0, 28.0)
        .center()
        .radius(6.0)
        .hover(st.hover)
        .press(st.active)
        .on_press(move |s: &mut AppState, tx: &mut Tx| handler(s, tx))
        .child(icon(glyph, 16.0).color(st.muted))
}

/// 窗口按钮统一入口：sidebar header、titlebar、右面板 header 共用同一套配色与布局。
fn caption_buttons(s: &AppState, t: &tok::Theme, side: bool) -> Vec<El> {
    let st = s.theme().sidebar;
    window_buttons::caption_buttons(
        s.window_control_layout,
        side,
        t.text_secondary,
        st.hover,
        st.active,
    )
}

/// t3code `projectIconColors.ts`：深色模式下 18 个 monogram 前景色。
const PROJECT_ICON_COLORS: &[&str] = &[
    "#9ca3af", // gray-400
    "#f87171", // red-400
    "#fb923c", // orange-400
    "#fbbf24", // amber-400
    "#facc15", // yellow-400
    "#a3e635", // lime-400
    "#4ade80", // green-400
    "#34d399", // emerald-400
    "#2dd4bf", // teal-400
    "#22d3ee", // cyan-400
    "#38bdf8", // sky-400
    "#60a5fa", // blue-400
    "#818cf8", // indigo-400
    "#a78bfa", // violet-400
    "#c084fc", // purple-400
    "#e879f9", // fuchsia-400
    "#f472b6", // pink-400
    "#fb7185", // rose-400
];

/// t3code `projectMonogram` 的拉丁字母近似：取首词首字母 + 末词首字母，单字则重复。
fn project_monogram(name: &str) -> String {
    let words: Vec<&str> = name
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect();
    let first = words.first().copied().unwrap_or("P");
    let second = words.last().copied().unwrap_or(first);
    let upper = |s: &str| {
        s.chars()
            .next()
            .map(|c| c.to_uppercase().to_string())
            .unwrap_or_default()
    };
    if words.len() <= 1 {
        format!(
            "{}{}",
            upper(first),
            first.chars().nth(1).unwrap_or('P').to_ascii_uppercase()
        )
    } else {
        format!("{}{}", upper(first), upper(second))
    }
}

/// t3code `ProjectFavicon` / `ProjectMonogram`：圆角 25%、14% 淡色底 + 等宽双字母。
/// 全应用唯一的项目图标实现：侧边栏 Projects 按钮、Projects 菜单与线程行都走这里。
fn project_tile_named(name: &str, size: f32) -> El {
    let idx = project_color_index(name);
    let fg = color(PROJECT_ICON_COLORS[idx]);
    let monogram = project_monogram(name);
    row()
        .size(size, size)
        .radius((size * 0.25).max(2.0))
        .center()
        .fill(fg.alpha(0.14))
        .label(name.to_owned())
        .child(
            text(monogram)
                .font(crate::theme::ui_font(type_::LABEL, false))
                .color(fg),
        )
}

/// 按项目 id 查项目行，取不到时用线程携带的项目名兜底，保证图标与项目列表一致。
fn project_tile_for(s: &AppState, project_id: &str, fallback_name: &str, size: f32) -> El {
    let name = s
        .projects
        .iter()
        .find(|p| p.id == project_id)
        .map(|p| p.title.as_str())
        .unwrap_or(fallback_name);
    project_tile_named(name, size)
}

fn project_tile(project: &ProjectRow, size: f32) -> El {
    project_tile_named(&project.title, size)
}

fn project_color_index(name: &str) -> usize {
    let seed = name.to_lowercase();
    let mut index = 0usize;
    for glyph in seed.chars() {
        index = index.wrapping_mul(31).wrapping_add(glyph as usize) % PROJECT_ICON_COLORS.len();
    }
    index
}

/// 在 Projects 菜单中选中某一项：all 清空筛选，其余设置对应 project id。
fn select_project_scope(s: &mut AppState, id: &str) {
    s.projects_menu_open = false;
    s.project_scope = (id != "all").then(|| id.to_owned());
}

/// New Thread 按钮：清理当前选择并进入新会话草稿（模型选择接入后再派发 thread.create）。
fn start_new_thread(s: &mut AppState) {
    s.selected_thread = None;
    s.timeline.clear();
    s.composer.text.clear();
    s.composer.set_caret(0);
    s.status = "新会话草稿（等待模型选择）".to_owned();
}

/// 侧边栏顶部搜索 + Projects 范围按钮 + New Thread 按钮
/// （对齐 t3code `SidebarThreadHeader` / `SidebarProjectScopeMenu`）。
fn sidebar_search_row(s: &AppState, st: theme::SidebarStyle) -> El {
    let query = s.sidebar_search.text.to_lowercase();
    let mut search = row()
        .key("sidebar-search")
        .grow(1.0)
        .h(32.0)
        .min_w(0.0)
        .px(8.0)
        .gap(6.0)
        .radius(6.0)
        .items_center()
        .fill(Color::TRANSPARENT)
        .hover(st.hover)
        .child(icon(&crate::icons::SEARCH, 16.0).color(st.muted))
        .child(
            text_input(&s.sidebar_search, TextStyle::new(13.0, 400.0))
                .key("sidebar-search-input")
                .single_line()
                .grow(1.0)
                .min_w(0.0)
                .color(st.fg)
                .placeholder("Search", st.muted)
                .label("Search threads")
                .on_edit(|s: &mut AppState| &mut s.sidebar_search),
        );
    if !query.is_empty() {
        search = search.child(
            row()
                .key("sidebar-search-clear")
                .w(20.0)
                .h(20.0)
                .radius(4.0)
                .center()
                .hover(st.hover)
                .role("button")
                .label("清除搜索")
                .on_press(|s: &mut AppState, _: &mut Tx| {
                    s.sidebar_search.text.clear();
                    s.sidebar_search.set_caret(0);
                })
                .child(icon(&crate::icons::X, 12.0).color(st.muted)),
        );
    }

    let scoped: Vec<&ProjectRow> = match s.project_scope.as_deref() {
        Some(id) => s.projects.iter().filter(|p| p.id == id).collect(),
        None => Vec::new(),
    };
    let mut projects_btn = row()
        .key("sidebar-projects")
        .size(28.0, 28.0)
        .radius(6.0)
        .center()
        .hover(st.hover)
        .press(st.active)
        .role("button")
        .label("Projects")
        .help("Projects")
        .on_press(|s: &mut AppState, _: &mut Tx| {
            s.projects_menu_open = !s.projects_menu_open;
        });
    if scoped.len() > 1 {
        // t3code：多选项目时最多展示两个重叠的项目图标（`-ml-1 rounded-[25%] ring-sidebar`）。
        projects_btn = projects_btn
            .child(project_tile(scoped[0], 16.0))
            .child(project_tile(scoped[1], 16.0));
    } else if let Some(project) = scoped.first() {
        projects_btn = projects_btn.child(project_tile(project, 16.0));
    } else {
        projects_btn = projects_btn.child(icon(&crate::icons::LIST_FILTER, 16.0).color(st.muted));
    }
    if !scoped.is_empty() {
        // t3code：筛选生效时右上角显示告警圆点。
        projects_btn = projects_btn.child(
            el().key("sidebar-projects-dot")
                .pin(Some(20.0), Some(3.0), None, None)
                .size(6.0, 6.0)
                .radius(3.0)
                .fill(oklch(0.75, 0.14, 75.0)),
        );
    }

    let new_thread_btn = row()
        .key("sidebar-new-thread")
        .size(28.0, 28.0)
        .radius(6.0)
        .center()
        .hover(st.hover)
        .press(st.active)
        .role("button")
        .label("New Thread")
        .help("新建会话")
        .on_press(|s: &mut AppState, _: &mut Tx| start_new_thread(s))
        .child(icon(&crate::icons::SQUARE_PEN, 16.0).color(st.muted));

    row()
        .key("sidebar-search-row")
        .w_full()
        .h(32.0)
        .px(8.0)
        .gap(4.0)
        .items_center()
        .child(search)
        .child(projects_btn)
        .child(new_thread_btn)
}

/// 左侧栏：对齐 t3code 桌面侧边栏——
/// 纯黑背景、独立于主画布的 1px 全高分割线、固定顶部 chrome 与底部 footer，
/// 仅项目/线程列表滚动；右缘 rail 可拖拽宽度（双击复位、拖过阈值折叠）。
fn sidebar(s: &AppState, cx: &mut Cx<AppState>, t: &tok::Theme) -> El {
    let width = clamp_sidebar_width(s.sidebar_width, cx.window_size().0, s.interface_font_size);
    let st = s.theme().sidebar;
    let panel_w = (width - 1.0).max(0.0);
    let mut panel = col()
        .key("sidebar")
        .w(panel_w)
        .h_full()
        .fill(st.bg)
        .gap(0.0);

    let mut header = row()
        .key("sidebar-topbar")
        .w_full()
        .h(TITLEBAR_H)
        .pl(8.0)
        .pr(8.0)
        .gap(6.0)
        .items_center()
        .fill(st.bg)
        .window_drag();
    // 左侧窗口按钮按系统布局插入（aacode 由 sidebar_header 画该侧按钮）。
    let left_controls = caption_buttons(s, t, false);
    if !left_controls.is_empty() {
        header = header.children(left_controls).child(el().w(2.0));
    }
    header = header
        .child(sidebar_icon_button(
            "sidebar-toggle",
            &icons::SIDEBAR_LEFT_OPEN,
            "折叠侧边栏",
            "折叠侧边栏",
            st,
            |s, _| {
                s.sidebar_open = false;
                persist_ui(s);
            },
        ))
        .child(el().grow(1.0));
    panel = panel.child(header).child(sidebar_search_row(s, st));

    let query = s.sidebar_search.text.to_lowercase();
    let mut body = col().w_full().grow(1.0).min_h(0.0).px(8.0).py(6.0).gap(4.0);
    let visible_count = s
        .threads
        .iter()
        .filter(|t| {
            s.project_scope.as_deref().is_none_or(|p| t.project_id == p)
                && (query.is_empty()
                    || t.title.to_lowercase().contains(&query)
                    || t.project_title.to_lowercase().contains(&query))
        })
        .count();
    if visible_count == 0 {
        body = body.child(
            text("还没有线程")
                .font(crate::theme::ui_font(type_::BODY, false))
                .color(st.muted),
        );
    }
    for row_data in s.threads.iter().filter(|t| {
        s.project_scope.as_deref().is_none_or(|p| t.project_id == p)
            && (query.is_empty()
                || t.title.to_lowercase().contains(&query)
                || t.project_title.to_lowercase().contains(&query))
    }) {
        let selected = s.selected_thread.as_deref() == Some(row_data.id.as_str());
        let id = row_data.id.clone();
        // t3code 默认三行布局（threadRowLayout.ts:79）：
        // top = 项目图标 + 项目名 + 时间；middle = 标题；bottom = 状态 + provider。
        let status_color = match row_data.status.as_str() {
            "failed" | "error" => oklch(0.65, 0.19, 25.0),
            "running" | "active" => oklch(0.74, 0.16, 145.0),
            _ => st.muted,
        };
        body = body.child(
            col()
                .key(format!("thread-{}", row_data.id))
                .w_full()
                .px(8.0)
                .py(6.0)
                .gap(2.0)
                .radius(5.0)
                .fill(if selected {
                    st.selected
                } else {
                    Color::TRANSPARENT
                })
                .hover(st.hover)
                .press(st.active)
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
                        .child(project_tile_for(
                            s,
                            &row_data.project_id,
                            &row_data.project_title,
                            16.0,
                        ))
                        .child(
                            text(row_data.project_title.clone())
                                .font(crate::theme::ui_font(type_::LABEL, false))
                                .color(st.muted),
                        )
                        .child(el().grow(1.0))
                        .child(
                            text(row_data.updated_at.clone())
                                .font(crate::theme::ui_font(type_::LABEL, false))
                                .color(st.muted),
                        ),
                )
                .child(
                    text(row_data.title.clone())
                        .font(crate::theme::ui_font(type_::BODY, false))
                        .color(st.fg),
                )
                .child(
                    row()
                        .w_full()
                        .gap(6.0)
                        .items_center()
                        .child(
                            text(row_data.status.clone())
                                .font(crate::theme::ui_font(type_::LABEL, false))
                                .color(status_color),
                        )
                        .child(
                            text(row_data.provider.clone())
                                .font(crate::theme::ui_font(type_::LABEL, false))
                                .color(st.muted),
                        ),
                ),
        );
    }
    panel = panel.child(body.scroll(rune::ScrollSpec {
        stick_bottom: false,
    }));

    let footer = row()
        .key("sidebar-footer")
        .w_full()
        .px(8.0)
        .pt(4.0)
        .pb(8.0)
        .gap(4.0)
        .items_center()
        .fill(st.bg)
        .child(sidebar_icon_button(
            "sidebar-settings",
            &crate::icons::SETTINGS,
            "设置",
            "打开设置",
            st,
            |s: &mut AppState, _: &mut Tx| settings::open(s),
        ));
    panel = panel.child(footer);

    // 1px 分隔线属于布局；4px 拖拽 rail 绝对定位压在分隔线上（默认透明，悬停高亮）。
    let divider = el().key("sidebar-divider").w(1.0).h_full().fill(st.border);
    let handle = el()
        .key("sidebar-resize")
        .pin(Some(width - 4.0), Some(0.0), None, Some(0.0))
        .w(4.0)
        .fill(Color::TRANSPARENT)
        .hover(st.border)
        .role("button")
        .label("拖动调整侧边栏宽度")
        .on_drag(|s: &mut AppState, d: &mut Drag, _: &mut Tx| {
            let viewport_w = WINDOW_W;
            match d.phase {
                Phase::Down => d.data = s.sidebar_width,
                Phase::Move => {
                    // 渲染宽度限幅；原始宽度保存在 d.data + d.dx，供拖过阈值折叠判断。
                    s.sidebar_width =
                        clamp_sidebar_width(d.data + d.dx, viewport_w, s.interface_font_size);
                }
                Phase::Up => {
                    // 双击复位宽度（aacode SidebarResetWidth）；拖动过 4pt 不会计为双击。
                    if d.clicks == 2 {
                        s.sidebar_width = SIDEBAR_DEFAULT_W;
                    } else if should_collapse_on_drag(d.data + d.dx, s.interface_font_size) {
                        s.sidebar_open = false;
                    }
                    persist_ui(s);
                }
            }
        });
    row()
        .w(width)
        .h_full()
        .gap(0.0)
        .child(panel)
        .child(divider)
        .child(handle)
}

fn timeline(s: &AppState, t: &tok::Theme) -> El {
    let mut col_el = col()
        .key("timeline")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .px(4.0)
        .py(4.0)
        .gap(10.0);
    if s.timeline.items.is_empty() {
        return col_el.child(
            text("选择一个线程，时间线将在 subscribeThread 快照到达后显示")
                .font(crate::theme::ui_font(type_::BODY, false))
                .color(t.text_secondary),
        );
    }
    let kit = Kit::neutral(true);
    for (idx, item) in s.timeline.items.iter().enumerate() {
        let label = item.item.label().to_owned();
        let md = item.item.markdown();
        let mut card = col()
            .key(format!("turn-item-{idx}"))
            .w_full()
            .px(12.0)
            .py(8.0)
            .fill(t.card)
            .gap(4.0)
            .child(
                text(label)
                    .font(crate::theme::ui_font(type_::LABEL, false))
                    .color(t.indicator),
            );
        card = if md.trim().is_empty() {
            card.child(
                text("—")
                    .font(crate::theme::ui_font(type_::BODY, false))
                    .color(t.text_secondary),
            )
        } else {
            card.child(Markdown::new(md).selectable(true).build(&kit))
        };
        col_el = col_el.child(card);
    }
    col_el.scroll(rune::ScrollSpec {
        stick_bottom: false,
    })
}

fn session_view(s: &AppState, t: &tok::Theme) -> El {
    col()
        .key("session-view")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .px(12.0)
        .py(10.0)
        .gap(10.0)
        .child({
            let mut stats = text(format!(
                "项目 {} · 线程 {} · 时间线 {} 项",
                s.projects.len(),
                s.threads.len(),
                s.timeline.items.len()
            ))
            .font(crate::theme::ui_font(type_::LABEL, false))
            .color(t.text_secondary);
            // proof 脚本等待 shell 快照真正到达：WS 握手偶发慢时静态 UI 已可见，
            // 只有拿到线程列表才挂上该 key，避免脚本在空快照上继续点击。
            if !s.threads.is_empty() {
                stats = stats.key("shell-ready");
            }
            stats
        })
        .child(
            col()
                .key("chat-width")
                .max_w(match s.chat_width.as_str() {
                    "wide" => 1024.0,
                    "full" => f32::MAX,
                    _ => 768.0,
                })
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .center()
                .child(
                    row()
                        .key("content")
                        .w_full()
                        .grow(1.0)
                        .min_h(0.0)
                        .gap(10.0)
                        .child(timeline(s, t)),
                )
                .child(composer(s, t)),
        )
}

/// t3code `SidebarProjectScopeMenu`：锚定在 Projects 按钮下方的弹出菜单。
/// `baseKeys` 顺序为 Add project、All projects、各项目（含 monogram 与选中标记）。
fn projects_menu(s: &AppState, layer: &mut Vec<El>) {
    if !s.projects_menu_open {
        return;
    }
    let check = icon(&crate::icons::CHECK, 12.0).color(Color::WHITE);
    let mut items = vec![
        PopupItem::new("add-project", "Add project")
            .label_with(text("Add project").key("projects-menu-item-add"))
            .leading(icon(&crate::icons::FOLDER_PLUS, 16.0).color(Color::WHITE)),
        PopupItem::new("all", "All projects")
            .selected(s.project_scope.is_none())
            .label_with(text("All projects").key("projects-menu-item-all"))
            .leading(
                row()
                    .size(16.0, 16.0)
                    .center()
                    .child(icon(&crate::icons::FOLDER, 16.0).color(Color::WHITE))
                    .child(
                        el().key("projects-menu-all-check")
                            .pin(Some(11.0), Some(11.0), None, None)
                            .size(8.0, 8.0)
                            .radius(4.0)
                            .fill(if s.project_scope.is_none() {
                                s.theme().palette.action
                            } else {
                                Color::TRANSPARENT
                            }),
                    ),
            ),
    ];
    for (idx, project) in s.projects.iter().enumerate() {
        let selected = s.project_scope.as_deref() == Some(project.id.as_str());
        items.push(
            PopupItem::new(project.id.clone(), project.title.clone())
                .selected(selected)
                .label_with(
                    text(project.title.clone())
                        .key(format!("projects-menu-project-{idx}"))
                        .selectable(true),
                )
                .leading(project_tile(project, 16.0))
                .trailing(if selected { check.clone() } else { el() }),
        );
    }
    PopupList::<AppState>::new("projects-menu", "sidebar-projects")
        .anchored("sidebar-projects", Side::Bottom, Align::Start, 4.0)
        .width(260.0)
        .max_height(320.0)
        .open(true)
        .label("Projects")
        .items(items)
        .on_choose(|s: &mut AppState, id: &str, _: &mut Tx| {
            if id != "add-project" {
                select_project_scope(s, id);
            } else {
                s.projects_menu_open = false;
            }
        })
        .on_close(|s: &mut AppState| s.projects_menu_open = false)
        .build(&Kit::neutral(true), layer);
}

fn view(s: &AppState, cx: &mut Cx<AppState>) -> El {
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
    projects_menu(s, &mut layer);
    if s.settings_open {
        settings::build_dialog(s, &mut layer);
    }
    row()
        .key("root")
        .w_full()
        .h_full()
        .fill(t.bg)
        .child(if s.sidebar_open {
            sidebar(s, cx, &t)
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
                .child(titlebar(s, cx, &t))
                .child(session_view(s, &t)),
        )
        .child(if s.right_panel_open {
            right_panel(s, &t)
        } else {
            el()
        })
        .children(layer)
}

/// 与 `sidebar-toggle` 共用 `sidebar_icon_button`，保证尺寸/配色永不漂移。
fn right_panel_toggle(s: &AppState, _t: &tok::Theme) -> El {
    let glyph = if s.right_panel_open {
        &icons::SIDEBAR_RIGHT_OPEN
    } else {
        &icons::SIDEBAR_RIGHT_CLOSED
    };
    sidebar_icon_button(
        "right-panel-toggle",
        glyph,
        "切换右面板",
        "切换右面板",
        s.theme().sidebar,
        |s, _| s.right_panel_open = !s.right_panel_open,
    )
}

/// aacode `RightSidebar`：展开后右侧切换按钮与右侧窗口按钮移入面板 header，
/// 标题栏隐藏右侧窗口按钮（`hide_right_controls`）。
fn right_panel(s: &AppState, t: &tok::Theme) -> El {
    let mut header = row()
        .key("right-panel-header")
        .w_full()
        .h(TITLEBAR_H)
        .px(4.0)
        .gap(4.0)
        .items_center()
        .fill(s.theme().sidebar.bg)
        .window_drag()
        .child(el().grow(1.0))
        .child(right_panel_toggle(s, t));
    let right_controls = caption_buttons(s, t, true);
    if !right_controls.is_empty() {
        header = header.children(right_controls).child(el().w(2.0));
    }
    let panel_w = if s.shared_panel_width {
        s.right_panel_width
    } else {
        s.per_thread_panel_widths
            .get(s.selected_thread.as_deref().unwrap_or(""))
            .copied()
            .unwrap_or(s.right_panel_width)
    };
    let st = s.theme().sidebar;
    row()
        .key("right-panel")
        .h_full()
        .child(
            el().key("right-panel-divider")
                .w(1.0)
                .h_full()
                .fill(st.border),
        )
        .child(
            col()
                .key("right-panel-body")
                .w(panel_w)
                .h_full()
                .fill(st.bg)
                .child(header)
                .child(
                    text("Right panel")
                        .font(crate::theme::ui_font(type_::LABEL, false))
                        .color(t.text_secondary)
                        .pl(12.0)
                        .pt(12.0),
                )
                .child(
                    el().key("right-panel-resize")
                        .pin(Some(0.0), Some(0.0), None, Some(0.0))
                        .w(4.0)
                        .h_full()
                        .fill(Color::TRANSPARENT)
                        .hover(st.border)
                        .role("button")
                        .label("拖动调整右面板宽度")
                        .on_drag(move |s: &mut AppState, d: &mut Drag, _: &mut Tx| {
                            let set_w = |s: &mut AppState, w: f32| {
                                let w = w.clamp(180.0, 480.0);
                                if s.shared_panel_width {
                                    s.right_panel_width = w;
                                } else {
                                    s.per_thread_panel_widths
                                        .insert(s.selected_thread.clone().unwrap_or_default(), w);
                                }
                            };
                            match d.phase {
                                Phase::Down => d.data = panel_w,
                                Phase::Move => set_w(s, d.data - d.dx),
                                Phase::Up => {
                                    if d.clicks == 2 {
                                        set_w(s, 240.0);
                                    }
                                    persist_ui(s);
                                }
                            }
                        }),
                ),
        )
}

/// 标题栏：参考 aacode `TitleBar` 的右槽（状态文字 → 右面板切换 → 右侧窗口按钮）。
/// 右面板展开时隐藏右槽与右侧窗口按钮（由右面板 header 接管）。
fn titlebar(s: &AppState, _cx: &Cx<AppState>, t: &tok::Theme) -> El {
    let thread_title = s
        .selected_thread
        .as_deref()
        .and_then(|id| s.threads.iter().find(|row| row.id == id))
        .map(|row| row.title.as_str())
        .unwrap_or("New Thread")
        .to_owned();
    let st = s.theme().sidebar;
    // aacode：右面板关闭时标题栏右侧为 [右面板切换][右侧窗口按钮]；展开时移入右面板 header。
    let mut trailing = Vec::new();
    if !s.right_panel_open {
        trailing.push(right_panel_toggle(s, t));
        trailing.extend(caption_buttons(s, t, true));
    }
    let bar = row()
        .key("titlebar")
        .w_full()
        .h(TITLEBAR_H)
        .fill(t.bg)
        .window_drag()
        .items_center()
        .pl(8.0)
        .pr(if s.right_panel_open {
            4.0
        } else {
            window_buttons::side_width(s.window_control_layout, true) + 4.0
        })
        .gap(6.0);
    let mut bar = bar;
    if !s.sidebar_open {
        // 侧边栏折叠时 sidebar-topbar 不挂载，左侧窗口按钮由 titlebar 接管。
        let left_controls = caption_buttons(s, t, false);
        if !left_controls.is_empty() {
            bar = bar.children(left_controls).child(el().w(4.0));
        }
        bar = bar.child(sidebar_icon_button(
            "sidebar-expand",
            &icons::SIDEBAR_LEFT_CLOSED,
            "展开侧边栏",
            "展开侧边栏",
            st,
            |s, _| {
                s.sidebar_open = true;
                persist_ui(s);
            },
        ));
    }
    bar = bar.child(
        text("aa-t3code")
            .font(crate::theme::ui_font(type_::LABEL, false))
            .color(t.text_secondary),
    );
    if s.settings_open {
        return bar
            .child(
                text("/")
                    .font(crate::theme::ui_font(type_::LABEL, false))
                    .color(t.text_secondary.alpha(0.6)),
            )
            .child(
                text("Settings")
                    .font(crate::theme::ui_font(type_::LABEL, false))
                    .color(t.text),
            )
            .child(el().grow(1.0))
            .children(trailing.clone());
    }
    if !s.projects.is_empty() {
        bar = bar
            .child(
                text("/")
                    .font(crate::theme::ui_font(type_::LABEL, false))
                    .color(t.text_secondary.alpha(0.6)),
            )
            .child(
                text(s.projects[0].title.clone())
                    .font(crate::theme::ui_font(type_::LABEL, false))
                    .color(t.text_secondary),
            );
    }
    bar = bar
        .child(
            text("/")
                .font(crate::theme::ui_font(type_::LABEL, false))
                .color(t.text_secondary.alpha(0.6)),
        )
        .child(
            text(thread_title)
                .font(crate::theme::ui_font(type_::LABEL, false))
                .color(t.text),
        )
        .child(el().grow(1.0))
        .children(trailing);
    bar
}

fn composer(s: &AppState, t: &tok::Theme) -> El {
    let input = text_input(
        &s.composer,
        TextStyle::new(s.font_size_prompt as f32, 400.0),
    )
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
        .child(
            text("Send")
                .font(crate::theme::ui_font(type_::LABEL, false))
                .color(t.bg),
        );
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
        .titlebar(Titlebar::new(TITLEBAR_H).controls(false).own_frame(true))
        .run();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn empty_state() -> AppState {
        AppState {
            projects_menu_open: false,
            server_url: String::new(),
            status: String::new(),
            shell: ShellState::new(),
            projects: Vec::new(),
            threads: Vec::new(),
            selected_thread: None,
            timeline: TimelineState::new(),
            composer: TextEdit::default(),
            sidebar_search: TextEdit::default(),
            sidebar_open: true,
            right_panel_open: false,
            window_control_layout: window_buttons::WindowButtonLayout::linux_default(),
            sidebar_width: SIDEBAR_DEFAULT_W,
            interface_font_size: prefs::DEFAULT_INTERFACE_FONT_SIZE,
            theme_id: theme::ThemeId::T3Code,
            appearance_mode: theme::AppearanceMode::Dark,
            appearance_contrast: theme::DEFAULT_APPEARANCE_CONTRAST,
            glass_opacity: theme::DEFAULT_GLASS_OPACITY,
            font_size_prompt: 14,
            font_size_code: 13,
            font_size_terminal: 12,
            font_family_sans: String::new(),
            font_family_prompt: String::new(),
            font_family_code: String::new(),
            font_family_terminal: String::new(),
            font_family_sans_edit: TextEdit::default(),
            font_family_prompt_edit: TextEdit::default(),
            font_family_code_edit: TextEdit::default(),
            font_family_terminal_edit: TextEdit::default(),
            word_wrap: true,
            separate_fonts: false,
            shared_panel_width: false,
            chat_width: "comfortable".to_owned(),
            right_panel_width: 240.0,
            per_thread_panel_widths: std::collections::HashMap::new(),
            usage_limits_show_used: false,
            language: "system".to_owned(),
            timestamp_format: "locale".to_owned(),
            project_scope: None,
            settings_open: false,
            settings_section: SettingsSection::General,
            settings_search: TextEdit::default(),
            local_environment_enabled: true,
            local_env_confirm_open: false,
            server_info: ServerInfo::default(),
            env_catalog: environments::ConnectionCatalogDocument::default(),
            env_client_settings: environments::ClientSettings::default(),
            env_view: EnvironmentsView::default(),
            env_map_query: TextEdit::default(),
            env_map_selected: None,
            env_map_help_open: false,
            env_map_zoom: 1.0,
            env_add_open: false,
            env_host: TextEdit::default(),
            env_pairing_code: TextEdit::default(),
            env_error: String::new(),
            env_rename_id: None,
            env_rename: TextEdit::default(),
            env_load_balancing_open: false,
            env_pr_routing_open: false,
            env_routes_open: None,
            display_select_open: None,
            launch: None,
            rx: None,
            handle: None,
        }
    }

    fn test_snapshot() -> ShellSnapshot {
        ShellSnapshot {
            event_log_id: Some("log-1".into()),
            snapshot_sequence: 5,
            projects: vec![serde_json::json!({ "id": "p1", "title": "t3code" })],
            threads: vec![
                serde_json::json!({ "id": "t1", "projectId": "p1", "title": "New thread", "status": "ready" }),
                serde_json::json!({ "id": "t2", "projectId": "p1", "title": "Second", "status": "running" }),
            ],
            archived_threads: Vec::new(),
        }
    }

    #[test]
    fn transient_empty_snapshot_does_not_wipe_visible_rows() {
        let mut s = empty_state();
        apply_shell_snapshot(&mut s, test_snapshot());
        assert_eq!(
            s.projects,
            [ProjectRow {
                id: "p1".into(),
                title: "t3code".into()
            }]
        );
        assert_eq!(s.threads.len(), 2);
        assert_eq!(s.threads[0].project_title, "t3code");
        assert_eq!(s.selected_thread.as_deref(), Some("t1"));

        // HTTP 回退偶尔返回 eventLogId=None 的中间态空快照，不应清空已渲染列表。
        assert_eq!(
            apply_shell_snapshot(&mut s, ShellSnapshot::default()),
            ShellApply::Unchanged
        );
        assert_eq!(s.projects.len(), 1);
        assert_eq!(s.threads.len(), 2);
        assert_eq!(s.selected_thread.as_deref(), Some("t1"));
    }

    #[test]
    fn shell_delta_updates_rows_and_falls_back_when_selected_thread_is_removed() {
        let mut s = empty_state();
        apply_shell_snapshot(&mut s, test_snapshot());
        s.project_scope = Some("p1".into());

        // 线程 patch：只改标题与状态，保留 projectId。
        apply_shell_item(
            &mut s,
            &ShellStreamItem::ThreadPatched {
                sequence: 6,
                location: "active".into(),
                thread_id: "t1".into(),
                patch: serde_json::json!({ "title": "Renamed", "status": "failed" }),
            },
        );
        assert_eq!(s.threads[0].title, "Renamed");
        assert_eq!(s.threads[0].status, "failed");
        assert_eq!(s.threads[0].project_title, "t3code");

        // 选中的线程被删除：时间线清空，回退到剩余的第一条。
        s.selected_thread = Some("t1".into());
        apply_shell_item(
            &mut s,
            &ShellStreamItem::ThreadRemoved {
                sequence: 7,
                location: "active".into(),
                thread_id: "t1".into(),
                deleted: Some(true),
            },
        );
        assert_eq!(s.threads.len(), 1);
        assert_eq!(s.selected_thread.as_deref(), Some("t2"));

        // 项目改名同步到线程行标题；项目删除后筛选失效清理。
        apply_shell_item(
            &mut s,
            &ShellStreamItem::ProjectUpdated {
                sequence: 8,
                project: serde_json::json!({ "id": "p1", "title": "Renamed Project" }),
            },
        );
        assert_eq!(s.projects[0].title, "Renamed Project");
        assert_eq!(s.threads[0].project_title, "Renamed Project");
        apply_shell_item(
            &mut s,
            &ShellStreamItem::ProjectRemoved {
                sequence: 9,
                project_id: "p1".into(),
            },
        );
        assert!(s.projects.is_empty());
        assert_eq!(s.project_scope, None);
        // 项目被删但线程行还在，project_title 变空。
        assert_eq!(s.threads[0].project_title, "");
    }

    #[test]
    fn sidebar_width_respects_t3code_bounds() {
        let font = prefs::DEFAULT_INTERFACE_FONT_SIZE;
        assert_eq!(resolve_sidebar_minimum_width(font), 208.0);
        // 13 * fontSizeInterface 主导（16→208，20→260）；对齐 t3code 的字体缩放规则。
        assert_eq!(resolve_sidebar_minimum_width(20), 260.0);
        assert_eq!(clamp_sidebar_width(100.0, WINDOW_W, font), SIDEBAR_MIN_W);
        assert_eq!(clamp_sidebar_width(100.0, WINDOW_W, 20), 260.0);
        assert_eq!(clamp_sidebar_width(320.0, WINDOW_W, font), 320.0);
        // 1200 - 640 = 560 是最大宽度，保证主内容区至少 40rem。
        assert_eq!(clamp_sidebar_width(900.0, WINDOW_W, font), 560.0);
        // t3code SIDEBAR_COLLAPSE_DRAG_RATIO = 0.75 → 原始宽度 < min * 0.25 时折叠。
        assert!(should_collapse_on_drag(50.0, font));
        assert!(!should_collapse_on_drag(52.0, font));
    }

    #[test]
    fn settings_open_and_close_resets_search() {
        let mut s = empty_state();
        settings::open(&mut s);
        assert!(s.settings_open);
        assert_eq!(s.settings_section, SettingsSection::General);
        s.settings_section = SettingsSection::About;
        s.settings_search.text = "theme".into();
        settings::close(&mut s);
        assert!(!s.settings_open);
        assert!(s.settings_search.text.is_empty());
        settings::open(&mut s);
        assert_eq!(s.settings_section, SettingsSection::General);
    }

    #[test]
    fn project_tile_is_shared_across_sidebar_and_thread_rows() {
        // 侧边栏 Projects 按钮、Projects 菜单和线程行都调用 project_tile_named，
        // 不再有单独的占位符字形。
        let src = include_str!("main.rs");
        assert!(src.matches("project_tile_named(").count() >= 3);
        assert!(!src.contains("text(\"◆\")"));
        assert_eq!(project_monogram("my project"), "MP");
        assert_eq!(
            project_color_index("my project"),
            project_color_index("my project")
        );
    }
}
