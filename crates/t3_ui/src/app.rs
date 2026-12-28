//! 应用状态与生命周期：`AppState`、连接启动、持久化、shell 投影与 `poll`。
//!
//! 纯状态派生（侧边栏宽度限幅、时间格式、线程过滤、项目图标数据）也集中在这里，
//! 方便单测；渲染与交互在 `crate::sidebar` / `crate::chat` / `crate::settings`，
//! 平台存储由各端 app 实现 [`UiHost`] 注入。

use std::sync::mpsc::Receiver;

use crate::theme;
use aa_ui_rune::window_buttons;
use rune::{Cx, El, TextEdit, Tx, col, el, row};
use t3_client::platform::storage_document::{ConnectionCatalogDocument, StoredTarget};
use t3_client::{
    ClientEvent, Cursor, RpcState, ShellApply, ShellState, SupervisorConfig, SupervisorHandle,
    TimelineState, discover_origin, mint_ws_ticket, spawn_supervisor,
};
use t3_contracts::ShellStreamItem;
use t3_contracts::settings::ClientSettings;
use t3_protocol::ws_url;

use crate::prefs::{self, UiPrefs};
use crate::settings;
use crate::settings::{ConnectLaunch, EnvironmentsView, ServerInfo, SettingsSection};

pub const WINDOW_W: f32 = 1200.0;
pub const WINDOW_H: f32 = 760.0;
/// 对齐 aacode/zed 的 `TITLE_BAR_MIN_HEIGHT`（1.75×16px），比原来 44px 更紧凑。
pub const TITLEBAR_H: f32 = 34.0;

/// 各 Rune GUI 客户端 app 注入的平台存储适配。
///
/// 偏好模型/客户端设置的数据结构由共享层定义，具体文件/浏览器存储由各端薄 app 实现；
/// `t3_ui` 不直接访问桌面路径或文件系统。
pub trait UiHost: 'static {
    fn load_prefs(&self) -> UiPrefs;
    fn save_prefs(&self, prefs: &UiPrefs);
    fn load_catalog(&self) -> ConnectionCatalogDocument;
    fn save_catalog(&self, catalog: &ConnectionCatalogDocument);
    fn load_client_settings(&self) -> ClientSettings;
    fn save_client_settings(&self, settings: &ClientSettings);
}
/// t3code v0.1.18 `threadSidebarWidth.ts`：默认 16rem、最小 13rem、主内容至少 40rem。
pub(crate) const SIDEBAR_DEFAULT_W: f32 = prefs::DEFAULT_SIDEBAR_WIDTH;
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

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ProjectRow {
    pub(crate) id: String,
    pub(crate) title: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ThreadRow {
    pub(crate) id: String,
    pub(crate) project_id: String,
    pub(crate) title: String,
    pub(crate) project_title: String,
    pub(crate) status: String,
    pub(crate) provider: String,
    pub(crate) updated_at: String,
}

pub struct AppState {
    pub(crate) host: Box<dyn UiHost>,
    pub(crate) server_url: String,
    pub(crate) status: String,
    pub(crate) shell: ShellState,
    pub(crate) projects: Vec<ProjectRow>,
    pub(crate) threads: Vec<ThreadRow>,
    pub(crate) selected_thread: Option<String>,
    pub(crate) timeline: TimelineState,
    pub(crate) composer: TextEdit,
    pub(crate) sidebar_search: TextEdit,
    pub(crate) sidebar_open: bool,
    pub(crate) right_panel_open: bool,
    pub(crate) window_control_layout: window_buttons::WindowButtonLayout,
    pub(crate) sidebar_width: f32,
    pub(crate) interface_font_size: u8,
    /// Appearance：Color scheme / Interface / Typography。
    pub(crate) theme_id: theme::ThemeId,
    pub(crate) appearance_mode: theme::AppearanceMode,
    pub(crate) appearance_contrast: u8,
    pub(crate) glass_opacity: u8,
    pub(crate) font_size_prompt: u8,
    pub(crate) font_size_code: u8,
    pub(crate) font_size_terminal: u8,
    pub(crate) font_family_sans: String,
    pub(crate) font_family_prompt: String,
    pub(crate) font_family_code: String,
    pub(crate) font_family_terminal: String,
    pub(crate) font_family_sans_edit: TextEdit,
    pub(crate) font_family_prompt_edit: TextEdit,
    pub(crate) font_family_code_edit: TextEdit,
    pub(crate) font_family_terminal_edit: TextEdit,
    pub(crate) word_wrap: bool,
    pub(crate) separate_fonts: bool,
    pub(crate) shared_panel_width: bool,
    pub(crate) chat_width: String,
    pub(crate) right_panel_width: f32,
    pub(crate) per_thread_panel_widths: std::collections::HashMap<String, f32>,
    pub(crate) usage_limits_show_used: bool,
    pub(crate) language: String,
    pub(crate) timestamp_format: String,
    /// 当前按项目筛选的 project id。
    pub(crate) project_scope: Option<String>,
    /// Projects 按钮的弹出菜单是否打开。
    pub(crate) projects_menu_open: bool,
    pub(crate) settings_open: bool,
    pub(crate) settings_section: SettingsSection,
    pub(crate) settings_search: TextEdit,
    /// t3code `LocalEnvironmentSetting` 的开关状态（`This app` 设置区块）。
    pub(crate) local_environment_enabled: bool,
    /// 本地环境开关的确认弹窗（`Turn off/on local environment?`）。
    pub(crate) local_env_confirm_open: bool,
    pub(crate) server_info: ServerInfo,
    /// t3code `ConnectionCatalogDocument` 与 `ClientSettings` 的本地持久化状态。
    pub(crate) env_catalog: ConnectionCatalogDocument,
    pub(crate) env_client_settings: ClientSettings,
    pub(crate) env_view: EnvironmentsView,
    pub(crate) env_map_query: TextEdit,
    pub(crate) env_map_selected: Option<String>,
    pub(crate) env_map_help_open: bool,
    /// t3code `FleetCanvas` 的缩放倍率，0.5..=2.0，Fit 复位 1.0。
    pub(crate) env_map_zoom: f32,
    pub(crate) env_add_open: bool,
    pub(crate) env_host: TextEdit,
    pub(crate) env_pairing_code: TextEdit,
    pub(crate) env_error: String,
    pub(crate) env_rename_id: Option<String>,
    pub(crate) env_rename: TextEdit,
    pub(crate) env_load_balancing_open: bool,
    pub(crate) env_lb_selects: std::collections::HashMap<String, rune_kit::SelectState>,
    pub(crate) env_pr_routing_open: bool,
    pub(crate) env_routes_open: Option<(String, String)>,
    /// rune-kit `Select` 的打开/高亮状态由组件自身持有。
    pub(crate) language_select: rune_kit::SelectState,
    pub(crate) time_format_select: rune_kit::SelectState,
    pub(crate) launch: Option<ConnectLaunch>,
    pub(crate) rx: Option<Receiver<ClientEvent>>,
    pub(crate) handle: Option<SupervisorHandle>,
}

impl AppState {
    pub(crate) fn theme(&self) -> theme::Theme {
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

pub fn initial(host: Box<dyn UiHost>) -> AppState {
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
    base_state(host, server_url, status, rx, handle, launch)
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
pub(crate) fn connect(s: &mut AppState) {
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

pub(crate) fn restore_device_defaults(s: &mut AppState) {
    let defaults = device_defaults();
    s.sidebar_open = defaults.sidebar_open;
    s.interface_font_size = defaults.interface_font_size;
    s.sidebar_width = clamp_sidebar_width(defaults.sidebar_width, WINDOW_W, s.interface_font_size);
    persist_ui(s);
}

pub(crate) fn nudge_sidebar_width(s: &mut AppState, delta: f32) {
    s.sidebar_width = clamp_sidebar_width(s.sidebar_width + delta, WINDOW_W, s.interface_font_size);
    persist_ui(s);
}

pub(crate) fn set_interface_font_size(s: &mut AppState, size: u8) {
    s.interface_font_size = size.clamp(
        prefs::MIN_INTERFACE_FONT_SIZE,
        prefs::MAX_INTERFACE_FONT_SIZE,
    );
    s.sidebar_width = clamp_sidebar_width(s.sidebar_width, WINDOW_W, s.interface_font_size);
    persist_ui(s);
}

fn base_state(
    host: Box<dyn UiHost>,
    server_url: String,
    status: String,
    rx: Option<Receiver<ClientEvent>>,
    handle: Option<SupervisorHandle>,
    launch: Option<ConnectLaunch>,
) -> AppState {
    let prefs = if rune::is_headless() {
        UiPrefs::default()
    } else {
        host.load_prefs()
    };
    state_from_prefs(prefs, host, server_url, status, rx, handle, launch)
}

/// 用给定 `UiPrefs` 构造 `AppState`；测试用默认 prefs，不触碰本机持久化文件。
fn state_from_prefs(
    prefs: UiPrefs,
    host: Box<dyn UiHost>,
    server_url: String,
    status: String,
    rx: Option<Receiver<ClientEvent>>,
    handle: Option<SupervisorHandle>,
    launch: Option<ConnectLaunch>,
) -> AppState {
    let (settings_open, settings_section, settings_search, server_info) = settings::default_state();
    let env_catalog = if rune::is_headless() {
        ConnectionCatalogDocument::default()
    } else {
        host.load_catalog()
    };
    let env_client_settings = if rune::is_headless() {
        ClientSettings::default()
    } else {
        host.load_client_settings()
    };
    AppState {
        host,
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
        env_catalog,
        env_client_settings,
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
        env_lb_selects: std::collections::HashMap::new(),
        env_pr_routing_open: false,
        env_routes_open: None,
        language_select: rune_kit::SelectState::default(),
        time_format_select: rune_kit::SelectState::default(),
        launch,
        rx,
        handle,
    }
}

/// 把环境目录写到本地配置（headless 验证运行不落盘）。
pub(crate) fn persist_env_catalog(s: &AppState) {
    if !rune::is_headless() {
        s.host.save_catalog(&s.env_catalog);
    }
}

/// 把 client settings 写到本地配置（headless 验证运行不落盘）。
pub(crate) fn persist_client_settings(s: &AppState) {
    if !rune::is_headless() {
        s.host.save_client_settings(&s.env_client_settings);
    }
}

/// 把侧边栏宽度与折叠状态写到本地配置（headless 验证运行不落盘）。
pub(crate) fn persist_ui(s: &AppState) {
    if rune::is_headless() {
        return;
    }
    s.host.save_prefs(&UiPrefs {
        sidebar_open: s.sidebar_open,
        sidebar_width: s.sidebar_width,
        interface_font_size: s.interface_font_size,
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

/// 把 ISO 时间 `"2026-12-27T20:34:11.247Z"` 转成线程行右侧时间；
/// `timestamp_format` 支持 `locale` / `24-hour` / `12-hour`。
fn format_thread_timestamp(iso: &str, timestamp_format: &str) -> String {
    let Some(stamp) = iso.get(5..16) else {
        return String::new();
    };
    let date = &stamp[..5];
    let hour: u32 = stamp[6..8].parse().unwrap_or(0);
    let minute = &stamp[9..11];
    if timestamp_format == "12-hour" {
        let display_hour = match hour % 12 {
            0 => 12,
            h => h,
        };
        let suffix = if hour < 12 { "AM" } else { "PM" };
        format!("{date} {display_hour}:{minute} {suffix}")
    } else {
        format!("{date} {hour:02}:{minute}")
    }
}

fn thread_row(value: &serde_json::Value, shell: &ShellState, timestamp_format: &str) -> ThreadRow {
    let id = json_str(value, "id");
    let title = json_str(value, "title");
    let title = if title.is_empty() { id.clone() } else { title };
    let project_id = json_str(value, "projectId");
    let status = json_str(value, "status");
    let provider = json_str(value, "providerInstanceId");
    // ISO 时间 "2026-12-27T20:34:11.247Z" → "12-27 20:34"（对齐 t3code 行首右侧时间）
    let updated_at = format_thread_timestamp(&json_str(value, "updatedAt"), timestamp_format);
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
pub(crate) fn refresh_shell_rows(s: &mut AppState) {
    s.projects = project_rows(&s.shell);
    s.threads = s
        .shell
        .threads
        .iter()
        .map(|t| thread_row(t, &s.shell, &s.timestamp_format))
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

pub fn poll(s: &mut AppState, _dt: f64, tx: &mut Tx) -> bool {
    let mut changed = false;
    let Some(rx) = s.rx.take() else {
        return false;
    };
    while let Ok(event) = rx.try_recv() {
        changed = true;
        match event {
            ClientEvent::Config(t3_contracts::ConfigStreamEvent::Snapshot { config, .. }) => {
                settings::apply_config(s, &config);
                s.env_catalog.upsert_target(StoredTarget {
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
pub(crate) fn resolve_sidebar_minimum_width(interface_font_size: u8) -> f32 {
    SIDEBAR_MIN_W
        .max(SIDEBAR_MIN_WIDTH_REM * f32::from(interface_font_size))
        .max(SIDEBAR_BRAND_W.ceil())
}

/// t3code `clampThreadSidebarWidth` + `resolveThreadSidebarMaximumWidth`。
pub(crate) fn clamp_sidebar_width(width: f32, viewport_w: f32, interface_font_size: u8) -> f32 {
    let min = resolve_sidebar_minimum_width(interface_font_size);
    let max = (viewport_w - MAIN_CONTENT_MIN_W).max(min);
    width.clamp(min, max)
}

/// 拖过最小宽度的 25% 时折叠侧边栏（t3code `SIDEBAR_COLLAPSE_DRAG_RATIO`）。
pub(crate) fn should_collapse_on_drag(raw_width: f32, interface_font_size: u8) -> bool {
    raw_width
        < resolve_sidebar_minimum_width(interface_font_size) * (1.0 - SIDEBAR_COLLAPSE_DRAG_RATIO)
}

/// 侧边栏线程行的唯一过滤逻辑：项目范围 + 搜索词匹配标题或项目名。
pub(crate) fn thread_visible(s: &AppState, t: &ThreadRow, query: &str) -> bool {
    s.project_scope.as_deref().is_none_or(|p| t.project_id == p)
        && (query.is_empty()
            || t.title.to_lowercase().contains(query)
            || t.project_title.to_lowercase().contains(query))
}

/// 在 Projects 菜单中选中某一项：all 清空筛选，其余设置对应 project id。
pub(crate) fn select_project_scope(s: &mut AppState, id: &str) {
    s.projects_menu_open = false;
    s.project_scope = (id != "all").then(|| id.to_owned());
}

/// New Thread 按钮：清理当前选择并进入新会话草稿（模型选择接入后再派发 thread.create）。
pub(crate) fn start_new_thread(s: &mut AppState) {
    s.selected_thread = None;
    s.timeline.clear();
    s.composer.text.clear();
    s.composer.set_caret(0);
    s.status = "新会话草稿（等待模型选择）".to_owned();
}

/// 根视图：装配侧边栏、主区域（标题栏 + 会话）、右面板与模态层。
///
/// 只读 `AppState`；状态修改全部通过交互回调完成。
pub fn view(s: &AppState, cx: &mut Cx<AppState>) -> El {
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
    crate::sidebar::projects_menu::projects_menu(s, &mut layer);
    if s.settings_open {
        settings::build_dialog(s, &mut layer);
    }
    row()
        .key("root")
        .w_full()
        .h_full()
        .fill(t.bg)
        .child(if s.sidebar_open {
            crate::sidebar::sidebar(s, cx, &t)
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
                .child(crate::chrome::titlebar::titlebar(s, cx, &t))
                .child(crate::chat::chat_view(s, &t)),
        )
        .child(if s.right_panel_open {
            crate::chrome::right_panel::right_panel(s, &t)
        } else {
            el()
        })
        .children(layer)
}

/// 演示/快照场景：预置两个环境，用于展示多环境下的 Load balancing。
fn scene_two_environments(s: &mut AppState) {
    s.env_view = EnvironmentsView::List;
    s.env_catalog.upsert_target(StoredTarget {
        environment_id: "env-local".into(),
        label: "dev".into(),
        http_base_url: "http://127.0.0.1:13773".into(),
    });
    s.env_catalog.upsert_target(StoredTarget {
        environment_id: "env-remote".into(),
        label: "staging".into(),
        http_base_url: "https://staging.example".into(),
    });
    s.env_catalog.set_pinned("env-local", true);
}

pub type UiScene = (&'static str, fn(&mut AppState));
pub const SCENES: &[UiScene] = &[("two-environments", scene_two_environments)];

static CLOSED_LOAD_BALANCING_SELECT: rune_kit::SelectState = rune_kit::SelectState::new();

impl crate::settings::LoadBalancingHost for AppState {
    fn load_balancing_select_state(&self, environment_id: &str) -> &rune_kit::SelectState {
        self.env_lb_selects
            .get(environment_id)
            .unwrap_or(&CLOSED_LOAD_BALANCING_SELECT)
    }

    fn load_balancing_select_state_mut(
        &mut self,
        environment_id: &str,
    ) -> &mut rune_kit::SelectState {
        self.env_lb_selects
            .entry(environment_id.to_owned())
            .or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use t3_contracts::ShellSnapshot;

    struct TestHost;

    impl UiHost for TestHost {
        fn load_prefs(&self) -> UiPrefs {
            UiPrefs::default()
        }
        fn save_prefs(&self, _: &UiPrefs) {}
        fn load_catalog(&self) -> ConnectionCatalogDocument {
            ConnectionCatalogDocument::default()
        }
        fn save_catalog(&self, _: &ConnectionCatalogDocument) {}
        fn load_client_settings(&self) -> ClientSettings {
            ClientSettings::default()
        }
        fn save_client_settings(&self, _: &ClientSettings) {}
    }

    fn empty_state() -> AppState {
        let mut s = state_from_prefs(
            UiPrefs::default(),
            Box::new(TestHost),
            String::new(),
            String::new(),
            None,
            None,
            None,
        );
        s.window_control_layout = window_buttons::WindowButtonLayout::linux_default();
        s.env_catalog = ConnectionCatalogDocument::default();
        s.env_client_settings = ClientSettings::default();
        s
    }

    fn apply_snapshot(s: &mut AppState, snapshot: ShellSnapshot) -> ShellApply {
        apply_shell_item(s, &ShellStreamItem::Snapshot { snapshot })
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
        apply_snapshot(&mut s, test_snapshot());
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
            apply_snapshot(&mut s, ShellSnapshot::default()),
            ShellApply::Unchanged
        );
        assert_eq!(s.projects.len(), 1);
        assert_eq!(s.threads.len(), 2);
        assert_eq!(s.selected_thread.as_deref(), Some("t1"));
    }

    #[test]
    fn shell_delta_updates_rows_and_falls_back_when_selected_thread_is_removed() {
        let mut s = empty_state();
        apply_snapshot(&mut s, test_snapshot());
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
        // 拖拽时按实际视口宽度限幅，而不是固定用 WINDOW_W。
        assert_eq!(clamp_sidebar_width(900.0, 1000.0, font), 360.0);
        // t3code SIDEBAR_COLLAPSE_DRAG_RATIO = 0.75 → 原始宽度 < min * 0.25 时折叠。
        assert!(should_collapse_on_drag(50.0, font));
        assert!(!should_collapse_on_drag(52.0, font));
    }

    #[test]
    fn thread_timestamp_follows_display_preference() {
        let iso = "2026-12-27T20:34:11.247Z";
        assert_eq!(format_thread_timestamp(iso, "locale"), "12-27 20:34");
        assert_eq!(format_thread_timestamp(iso, "24-hour"), "12-27 20:34");
        assert_eq!(format_thread_timestamp(iso, "12-hour"), "12-27 8:34 PM");
        assert_eq!(
            format_thread_timestamp("2026-12-27T00:05:00.000Z", "12-hour"),
            "12-27 12:05 AM"
        );
        assert_eq!(format_thread_timestamp("bad", "locale"), "");
    }

    #[test]
    fn sidebar_thread_filter_combines_project_scope_and_query() {
        let mut s = empty_state();
        let row = ThreadRow {
            id: "t1".into(),
            project_id: "p1".into(),
            title: "Fix Login".into(),
            project_title: "t3code".into(),
            status: "ready".into(),
            provider: String::new(),
            updated_at: String::new(),
        };
        assert!(thread_visible(&s, &row, ""));
        assert!(thread_visible(&s, &row, "login"));
        assert!(thread_visible(&s, &row, "t3code"));
        assert!(!thread_visible(&s, &row, "settings"));
        s.project_scope = Some("p2".into());
        assert!(!thread_visible(&s, &row, ""));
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
}
