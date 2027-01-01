//! 应用状态与生命周期：`AppState`、连接启动、持久化、shell 投影与 `poll`。
//!
//! 纯状态派生（侧边栏宽度限幅、时间格式、线程过滤、项目图标数据）也集中在这里，
//! 方便单测；渲染与交互在 `crate::sidebar` / `crate::chat` / `crate::settings`，
//! 平台存储由各端 app 实现 [`UiHost`] 注入。

use std::sync::Arc;
use std::sync::mpsc::Receiver;
use std::time::Duration;

use crate::theme;
use aa_font_enum::FontCatalog;
use aa_ui_rune::window_buttons;
use rune::{Cx, El, TextEdit, Tx, col, el, row};
use t3_client::connection::catalog::{
    ConnectionCredential, ConnectionProfile, ConnectionRegistration,
};
use t3_client::connection::environment_pool::{
    DialableEnvironment, EnvironmentPoolEvent, EnvironmentPoolHandle, dialable_environment,
    spawn_pool,
};
use t3_client::connection::model::{ConnectionTarget, SupervisorConnectionState};
use t3_client::platform::storage_document::ConnectionCatalogDocument;
use t3_client::{
    ClientEvent, Cursor, RpcState, ShellApply, ShellState, SupervisorConfig, SupervisorHandle,
    TimelineState, discover_origin, mint_ws_ticket, spawn_supervisor,
};
use t3_contracts::settings::ClientSettings;
use t3_contracts::{ProjectedTurnItem, ServerConfig, ShellStreamItem, TurnItem};
use t3_protocol::ws_url;

use crate::chat::composer::voice::{VoiceState, drain_voice_results, request_status};
use crate::chat::timeline_minimap::MinimapState;
use crate::prefs::{self, UiPrefs};
use crate::settings;
use crate::settings::appearance::font_picker::{FontDraft, font_wake_key};
use crate::settings::{ConnectLaunch, EnvironmentsView, ServerInfo, SettingsNavSection};
use t3_shared::sidebar_width::clamp_sidebar_width;
use t3_shared::thread_status::{
    ThreadListStatus, ThreadStatusBadge, format_working_duration_label,
};
use t3_shared::timestamp::{format_compact_relative_time, parse_iso_ms};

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
    /// 上游 `resolveThreadListRowStatus` 派生的行状态。
    pub(crate) status: ThreadListStatus,
    /// 上游行右侧状态徽标（图标 + 标签 + 语义色）；为 `None` 时右侧显示活动时间。
    pub(crate) badge: Option<ThreadStatusBadge>,
    /// `WorkingDuration` 缓存标签，由 `poll` 每秒/分钟边界刷新。
    pub(crate) duration_label: Option<String>,
    /// 上游 `resolveThreadActivityTimestamp`，用于相对时间与定时刷新。
    pub(crate) activity_at: Option<String>,
    /// 上游 `formatCompactRelativeTime` 的行右侧标签（`now` / `33m` / `3h` / `2d`）。
    pub(crate) updated_at: String,
    /// 上游 `ThreadListSection`（决定归属哪个货架标题）。
    pub(crate) section: t3_shared::thread_status::SidebarSection,
    pub(crate) is_unread: bool,
    pub(crate) is_woke: bool,
}

pub struct AppState {
    pub(crate) host: Box<dyn UiHost>,
    pub(crate) server_url: String,
    /// 上游 `httpBaseUrl`：供语音 `/api/voice/*` 等 HTTP 端点复用。
    pub(crate) http_origin: String,
    /// 启动凭据（dev token / bootstrap credential），供已认证的 HTTP 端点使用。
    pub(crate) credential: String,
    pub(crate) status: String,
    pub(crate) shell: ShellState,
    pub(crate) projects: Vec<ProjectRow>,
    pub(crate) threads: Vec<ThreadRow>,
    pub(crate) selected_thread: Option<String>,
    /// 当前线程是否仍在同步（对齐上游 `EnvironmentThreadStatus::synchronizing`）。
    pub(crate) thread_sync_synchronizing: bool,
    /// 当前线程最近一次同步错误（对齐上游 `ThreadSyncError`）。
    pub(crate) thread_sync_error: bool,
    /// 有界快照之外更早历史的游标；`Some` 时在时间线顶部展示「加载更早消息」。
    pub(crate) history_cursor: Option<String>,
    pub(crate) timeline: TimelineState,
    /// 时间线 minimap 当前高亮的轮次（稳定行 key；缺省为最后一轮）。
    pub(crate) timeline_minimap_active: Option<String>,
    /// 时间线 minimap 交互状态（悬停、可见轮次、滚动位置）。
    pub(crate) minimap: MinimapState,
    /// 上游 `TimelineFollow`：是否仍跟随底部，用户主动向上滚动时释放。
    pub(crate) timeline_follow: t3_shared::timeline::TimelineFollow,
    /// 按 threadKey 记忆的滚动位置（切线程前保存、切回后恢复）。
    pub(crate) remembered_timeline_positions:
        std::collections::HashMap<String, t3_shared::timeline::RememberedTimelinePosition>,
    /// 展开的工作项折叠组（`work-toggle:{entry_id}`）。
    pub(crate) expanded_work_groups: std::collections::HashSet<String>,
    /// 最近点击复制的助手消息行 key 与过期时间（显示短暂的 Copied 反馈）。
    pub(crate) copied_message: Option<String>,
    pub(crate) copied_until_ms: i64,
    pub(crate) composer: TextEdit,
    /// Composer 模型选择器弹层是否展开（对齐上游 `ComposerModelPicker`）。
    pub(crate) composer_model_picker_open: bool,
    /// 乐观显示的已选 `(instanceId, model)`，等待 server config 快照同步后由配置接管。
    pub(crate) composer_model_override: Option<(String, String)>,
    /// 模型选择器左栏选中的 provider（`None` 表示跟随当前模型所属 provider）。
    pub(crate) composer_model_picker_instance: Option<String>,
    pub(crate) composer_model_search: TextEdit,
    pub(crate) composer_model_favorites: std::collections::BTreeSet<(String, String)>,
    pub(crate) composer_model_hover_row: Option<usize>,
    /// 当前模型在第三栏选择的 option descriptors 值（随 `textGenerationModelSelection.options` 上传）。
    pub(crate) composer_model_options: Vec<t3_contracts::model::ProviderOptionSelection>,
    /// Composer 语音输入状态机（`ComposerSpeechButton` / `/api/voice/transcribe`）。
    pub(crate) voice: VoiceState,
    /// Settings → Voice 的转写偏好（随每次 `/api/voice/transcribe` 上传）。
    pub(crate) voice_prefs: t3_shared::prefs::VoicePrefs,
    pub(crate) sidebar_search: TextEdit,
    /// 当前悬停的侧边栏线程行（Rune 无 CSS `group-hover`，用于行内图标与标题恢复）。
    pub(crate) sidebar_hovered_thread: Option<String>,
    pub(crate) sidebar_open: bool,
    /// 已展开的侧边栏货架（默认只有 Working；Snoozed / Settled 对齐上游默认折叠）。
    pub(crate) expanded_shelves: Vec<t3_shared::thread_status::SidebarSection>,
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
    /// Typography 字体族草稿与防抖提交状态（上游 `FontFamilySettingsRow`）。
    pub(crate) font_drafts: [FontDraft; 5],
    /// 已安装字体目录：首次进入设置页时在 `poll` 中惰性扫描一次。
    pub(crate) font_catalog: Option<Arc<FontCatalog>>,
    /// 各字体槽位的 Combobox 态（枚举成功时展示 `FontFamilyPicker`）。
    pub(crate) font_picker_states: [rune_kit::ComboboxState; 5],
    /// 选中非等宽字体时的错误提示（上游 `FontFamilyPicker` 的 stackedThreadToast）。
    pub(crate) typography_font_error: Option<String>,
    pub(crate) word_wrap: bool,
    pub(crate) separate_fonts: bool,
    /// `fontSmoothing`：macOS 灰度字体平滑开关，默认 true（上游 `FontSmoothingRow`）。
    pub(crate) font_smoothing: bool,
    /// 最近一次应用到 Rune `Tx` 的字体平滑值，避免每轮 poll 重复触发字形重栅格化。
    pub(crate) applied_font_smoothing: Option<bool>,
    /// Settings → Appearance → Typography 的 Advanced 折叠态（上游 `t3code:typography-advanced`）。
    pub(crate) typography_advanced_open: bool,
    pub(crate) typography_advanced_hover: bool,
    pub(crate) shared_panel_width: bool,
    pub(crate) chat_width: String,
    pub(crate) right_panel_width: f32,
    pub(crate) per_thread_panel_widths: std::collections::HashMap<String, f32>,
    pub(crate) usage_limits_show_used: bool,
    pub(crate) language: String,
    pub(crate) timestamp_format: String,
    /// 当前按项目筛选的 project id。
    pub(crate) project_scope: Option<String>,
    /// Projects 弹出菜单是否打开。
    pub(crate) projects_menu_open: bool,
    /// Projects 弹出菜单的锚点 key（侧边栏 Projects 按钮或空会话 hero 的项目选择器）。
    pub(crate) projects_menu_anchor: &'static str,
    /// 线程详情面板的显示项与顺序（对齐上游 `threadDetailsItems` / `threadDetailsOrder`）。
    pub(crate) thread_details_prefs: t3_shared::thread_details::ThreadDetailsPrefs,
    /// Settings → Chat 的客户端设置（对齐上游 `ClientSettingsSchema` 的 Chat 字段）。
    pub(crate) chat_prefs: t3_shared::prefs::ChatSettingsPrefs,
    /// 「Choose what to show」子菜单是否打开（对齐上游 `ThreadDetailsItemsMenuItems`）。
    pub(crate) thread_details_items_open: bool,
    /// Settings → Appearance → Interface 的 `Thread details` 显示项菜单是否打开。
    pub(crate) settings_thread_details_menu_open: bool,
    pub(crate) settings_open: bool,
    pub(crate) settings_section: SettingsNavSection,
    pub(crate) settings_search: TextEdit,
    /// t3code `LocalEnvironmentSetting` 的开关状态（`This app` 设置区块）。
    pub(crate) local_environment_enabled: bool,
    /// 本地环境开关的确认弹窗（`Turn off/on local environment?`）。
    pub(crate) local_env_confirm_open: bool,
    pub(crate) server_info: ServerInfo,
    pub(crate) provider_snapshot: t3_contracts::provider::ProviderSnapshot,
    pub(crate) server_settings: t3_contracts::server_settings::ServerSettingsSnapshot,
    pub(crate) selected_provider_instance: Option<String>,
    pub(crate) providers_refreshing: bool,
    pub(crate) provider_display_name: TextEdit,
    pub(crate) provider_display_name_for: Option<String>,
    pub(crate) provider_accent_picker_open: bool,
    pub(crate) provider_model_filter: TextEdit,
    pub(crate) provider_model_add_open: bool,
    pub(crate) provider_model_add_slug: TextEdit,
    pub(crate) provider_model_add_error: String,
    pub(crate) provider_add_open: bool,
    pub(crate) provider_add_driver: String,
    pub(crate) provider_add_name: TextEdit,
    pub(crate) provider_add_id: TextEdit,
    pub(crate) provider_add_color: Option<String>,
    pub(crate) provider_add_color_open: bool,
    pub(crate) provider_add_error: String,
    pub(crate) provider_auth_states:
        std::collections::HashMap<String, t3_contracts::provider_setup::ProviderAuthState>,
    pub(crate) provider_auth_subscribed: Option<String>,
    pub(crate) provider_env_rows: Vec<crate::settings::EnvironmentDraftRow>,
    pub(crate) provider_env_for: Option<String>,
    pub(crate) provider_env_dirty: bool,
    pub(crate) provider_env_error: String,
    /// t3code `ConnectionCatalogDocument` 与 `ClientSettings` 的本地持久化状态。
    pub(crate) env_catalog: ConnectionCatalogDocument,
    /// 当前连接环境的显示名（上游 `environmentLabelById`），用于线程行第三行。
    pub(crate) environment_label: Option<String>,
    pub(crate) env_client_settings: ClientSettings,
    pub(crate) env_view: EnvironmentsView,
    pub(crate) env_map_query: TextEdit,
    pub(crate) env_map_selected: Option<String>,
    pub(crate) env_map_help_open: bool,
    /// t3code `FleetCanvas` 的缩放倍率（0.5..=2.0）；`None` 表示自动 fit（对应上游 held === null）。
    pub(crate) env_map_zoom: Option<f32>,
    pub(crate) env_add_open: bool,
    /// `AddEnvironmentDialog` 以 `Add route` 模式打开时对应的目标环境 id。
    pub(crate) env_add_route_for: Option<String>,
    /// Sharing & access 单环境区块的 `More actions for this machine` 菜单锚点。
    pub(crate) env_host: TextEdit,
    pub(crate) env_pairing_code: TextEdit,
    pub(crate) env_error: String,
    pub(crate) env_rename_id: Option<String>,
    pub(crate) env_rename: TextEdit,
    pub(crate) env_load_balancing_open: bool,
    pub(crate) env_lb_selects: std::collections::HashMap<String, rune_kit::SelectState>,
    pub(crate) env_pr_routing_open: bool,
    pub(crate) env_pr_selects: std::collections::HashMap<String, rune_kit::SelectState>,
    /// `SavedBackendListRow` 中展开 `EnvironmentRoutesList` / `SessionPermissions` 的环境 id。
    pub(crate) env_routes_open_for: Option<String>,
    pub(crate) env_permissions_open_for: Option<String>,
    pub(crate) settings_menu: Option<crate::settings::SettingsMenu>,
    /// rune-kit `Select` 的打开/高亮状态由组件自身持有。
    pub(crate) language_select: rune_kit::SelectState,
    pub(crate) time_format_select: rune_kit::SelectState,
    pub(crate) maintenance_background_profile_select: rune_kit::SelectState,
    pub(crate) background_activity_policy_select: rune_kit::SelectState,
    pub(crate) chat_send_shortcut_select: rune_kit::SelectState,
    pub(crate) chat_follow_up_behavior_select: rune_kit::SelectState,
    pub(crate) chat_side_thread_open_target_select: rune_kit::SelectState,
    pub(crate) chat_file_link_open_target_select: rune_kit::SelectState,
    pub(crate) chat_tool_call_visibility_select: rune_kit::SelectState,
    pub(crate) chat_screen_reader_announcements_select: rune_kit::SelectState,
    pub(crate) voice_language_select: rune_kit::SelectState,
    pub(crate) typography_interface_size_select: rune_kit::SelectState,
    pub(crate) typography_prompt_size_select: rune_kit::SelectState,
    pub(crate) typography_code_size_select: rune_kit::SelectState,
    pub(crate) typography_terminal_size_select: rune_kit::SelectState,
    /// Settings → Chat 的 Advanced 折叠区是否展开（`Show skills in slash menu`）。
    pub(crate) chat_advanced_open: bool,
    /// Advanced 折叠触发器的 hover 态（对齐上游 `hover:text-foreground`）。
    pub(crate) chat_advanced_hover: bool,
    pub(crate) background_activity_dialog_open: bool,
    pub(crate) launch: Option<ConnectLaunch>,
    pub(crate) rx: Option<Receiver<ClientEvent>>,
    pub(crate) handle: Option<SupervisorHandle>,
    /// 主连接 `serverConfig.availableEditors`（上游 `OpenInPicker` 的可用编辑器来源）。
    pub(crate) available_editors: Vec<String>,
    /// 上游 `useEnvironments()` 的 per-environment 状态与 serverConfig 投影。
    pub(crate) env_connection_states: std::collections::HashMap<String, SupervisorConnectionState>,
    pub(crate) env_server_configs: std::collections::HashMap<String, ServerConfig>,
    pub(crate) env_pool_rx: Option<Receiver<EnvironmentPoolEvent>>,
    pub(crate) env_pool_handle: Option<EnvironmentPoolHandle>,
    pub(crate) env_pool_fingerprint: Option<u64>,
}

impl AppState {
    /// 切线程唯一入口：保存旧线程的滚动位置/跟随态，载入目标线程记忆的位置，
    /// 并通知 supervisor 切换订阅（对齐上游 `readTimelinePosition` /
    /// `rememberTimelinePosition`）。
    pub(crate) fn select_thread(&mut self, next: Option<String>) {
        use t3_shared::timeline::{
            TimelineFollow, initial_timeline_follow, remember_timeline_position,
        };

        if let Some(old) = self.selected_thread.take() {
            remember_timeline_position(
                &mut self.remembered_timeline_positions,
                old,
                t3_shared::timeline::RememberedTimelinePosition {
                    row_id: self
                        .timeline
                        .items
                        .last()
                        .map(|item| item.source_item_id.clone())
                        .unwrap_or_default(),
                    offset_within_row: 0.0,
                    scroll_offset: self.minimap.scroll_offset,
                    at_end: matches!(self.timeline_follow, TimelineFollow::Following),
                },
                false,
            );
        }
        self.selected_thread = next.clone();
        self.thread_sync_synchronizing = next.is_some();
        self.thread_sync_error = false;
        self.history_cursor = None;
        self.timeline.clear();
        self.timeline_follow = match next.as_deref() {
            Some(key) => self
                .remembered_timeline_positions
                .get(key)
                .map(|pos| {
                    if !pos.at_end && pos.scroll_offset > 0.0 {
                        TimelineFollow::Released { at_end: false }
                    } else {
                        initial_timeline_follow(pos.at_end)
                    }
                })
                .unwrap_or(TimelineFollow::Following),
            None => TimelineFollow::Following,
        };
        if let Some(handle) = &self.handle {
            handle.select_thread(next);
        }
    }

    pub(crate) fn shelf_expanded(&self, section: t3_shared::thread_status::SidebarSection) -> bool {
        self.expanded_shelves.contains(&section)
    }

    pub(crate) fn toggle_shelf(&mut self, section: t3_shared::thread_status::SidebarSection) {
        if let Some(pos) = self.expanded_shelves.iter().position(|s| *s == section) {
            self.expanded_shelves.remove(pos);
        } else {
            self.expanded_shelves.push(section);
        }
    }

    pub(crate) fn theme(&self, system_dark: bool) -> theme::Theme {
        theme::Theme::from_prefs(
            self.theme_id,
            self.appearance_mode,
            self.appearance_contrast,
            system_dark,
        )
    }

    /// 已连接环境且持有 token 时返回 `(httpBaseUrl, credential)`。
    pub(crate) fn http_credentials(&self) -> Option<(String, String)> {
        if self.http_origin.is_empty() || self.credential.is_empty() {
            return None;
        }
        Some((self.http_origin.clone(), self.credential.clone()))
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

/// t3code `NodeDetails` 的 `Reconnect`：当前环境未连接时用启动凭据重新发起连接。
pub(crate) fn reconnect(s: &mut AppState) {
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
        Err(message) => s.status = message,
    }
}

/// 启动成功时返回实际使用的 `ws_url` 与后台通道。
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
    let (http_origin, credential) = match launch.as_ref() {
        Some(ConnectLaunch::Ticket { http_origin, .. }) => (http_origin.clone(), String::new()),
        Some(ConnectLaunch::Token { http_origin, token }) => (http_origin.clone(), token.clone()),
        None => (String::new(), String::new()),
    };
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
        http_origin,
        credential,
        status,
        shell: ShellState::new(),
        projects: Vec::new(),
        threads: Vec::new(),
        selected_thread: None,
        thread_sync_synchronizing: false,
        thread_sync_error: false,
        history_cursor: None,
        timeline: TimelineState::new(),
        timeline_minimap_active: None,
        minimap: MinimapState::default(),
        timeline_follow: t3_shared::timeline::TimelineFollow::Following,
        remembered_timeline_positions: std::collections::HashMap::new(),
        expanded_work_groups: std::collections::HashSet::new(),
        copied_message: None,
        copied_until_ms: 0,
        composer: TextEdit::default(),
        composer_model_picker_open: false,
        composer_model_override: None,
        composer_model_picker_instance: None,
        composer_model_search: TextEdit::default(),
        composer_model_favorites: prefs.composer_model_favorites.iter().cloned().collect(),
        composer_model_hover_row: None,
        composer_model_options: Vec::new(),
        voice: VoiceState::default(),
        voice_prefs: prefs.voice.clone(),
        sidebar_search: TextEdit::default(),
        sidebar_hovered_thread: None,
        sidebar_open: prefs.sidebar_open,
        expanded_shelves: vec![t3_shared::thread_status::SidebarSection::Working],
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
        font_drafts: std::array::from_fn(|_| FontDraft::default()),
        font_catalog: None,
        font_picker_states: std::array::from_fn(|_| rune_kit::ComboboxState::default()),
        typography_font_error: None,
        word_wrap: prefs.word_wrap,
        separate_fonts: prefs.separate_fonts,
        font_smoothing: prefs.font_smoothing,
        applied_font_smoothing: None,
        shared_panel_width: prefs.shared_panel_width,
        chat_width: prefs.chat_width.clone(),
        right_panel_width: prefs.right_panel_width,
        per_thread_panel_widths: std::collections::HashMap::new(),
        usage_limits_show_used: prefs.usage_limits_show_used,
        language: prefs.language.clone(),
        timestamp_format: prefs.timestamp_format.clone(),
        project_scope: None,
        projects_menu_open: false,
        projects_menu_anchor: "sidebar-projects",
        thread_details_prefs: prefs.thread_details.clone(),
        chat_prefs: prefs.chat.clone(),
        thread_details_items_open: false,
        settings_thread_details_menu_open: false,
        settings_open,
        settings_section,
        settings_search,
        local_environment_enabled: prefs.local_environment_enabled,
        local_env_confirm_open: false,
        server_info,
        provider_snapshot: t3_contracts::provider::ProviderSnapshot::default(),
        server_settings: t3_contracts::server_settings::ServerSettingsSnapshot::default(),
        selected_provider_instance: None,
        providers_refreshing: false,
        provider_display_name: TextEdit::default(),
        provider_display_name_for: None,
        provider_accent_picker_open: false,
        provider_model_filter: TextEdit::default(),
        provider_model_add_open: false,
        provider_model_add_slug: TextEdit::default(),
        provider_model_add_error: String::new(),
        provider_add_open: false,
        provider_add_driver: "codex".into(),
        provider_add_name: TextEdit::default(),
        provider_add_id: TextEdit::default(),
        provider_add_color: None,
        provider_add_color_open: false,
        provider_add_error: String::new(),
        provider_auth_states: std::collections::HashMap::new(),
        provider_auth_subscribed: None,
        provider_env_rows: Vec::new(),
        provider_env_for: None,
        provider_env_dirty: false,
        provider_env_error: String::new(),
        env_catalog,
        environment_label: None,
        env_client_settings,
        env_view: EnvironmentsView::from_pref(&prefs.environments_view),
        env_map_query: TextEdit::default(),
        env_map_selected: None,
        env_map_help_open: false,
        env_map_zoom: None,
        env_add_open: false,
        env_add_route_for: None,
        env_host: TextEdit::default(),
        env_pairing_code: TextEdit::default(),
        env_error: String::new(),
        env_rename_id: None,
        env_rename: TextEdit::default(),
        env_load_balancing_open: false,
        env_lb_selects: std::collections::HashMap::new(),
        env_pr_routing_open: false,
        env_pr_selects: std::collections::HashMap::new(),
        env_routes_open_for: None,
        env_permissions_open_for: None,
        settings_menu: None,
        language_select: rune_kit::SelectState::default(),
        typography_interface_size_select: rune_kit::SelectState::default(),
        typography_prompt_size_select: rune_kit::SelectState::default(),
        typography_code_size_select: rune_kit::SelectState::default(),
        typography_terminal_size_select: rune_kit::SelectState::default(),
        time_format_select: rune_kit::SelectState::default(),
        maintenance_background_profile_select: rune_kit::SelectState::default(),
        background_activity_policy_select: rune_kit::SelectState::default(),
        chat_send_shortcut_select: rune_kit::SelectState::default(),
        chat_follow_up_behavior_select: rune_kit::SelectState::default(),
        chat_side_thread_open_target_select: rune_kit::SelectState::default(),
        chat_file_link_open_target_select: rune_kit::SelectState::default(),
        chat_tool_call_visibility_select: rune_kit::SelectState::default(),
        chat_screen_reader_announcements_select: rune_kit::SelectState::default(),
        voice_language_select: rune_kit::SelectState::default(),
        chat_advanced_open: false,
        chat_advanced_hover: false,
        typography_advanced_open: false,
        typography_advanced_hover: false,
        background_activity_dialog_open: false,
        launch,
        rx,
        handle,
        available_editors: Vec::new(),
        env_connection_states: std::collections::HashMap::new(),
        env_server_configs: std::collections::HashMap::new(),
        env_pool_rx: None,
        env_pool_handle: None,
        env_pool_fingerprint: None,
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
        font_smoothing: s.font_smoothing,
        shared_panel_width: s.shared_panel_width,
        chat_width: s.chat_width.clone(),
        right_panel_width: s.right_panel_width,
        usage_limits_show_used: s.usage_limits_show_used,
        language: s.language.clone(),
        timestamp_format: s.timestamp_format.clone(),
        thread_details: s.thread_details_prefs.clone(),
        chat: s.chat_prefs.clone(),
        voice: s.voice_prefs.clone(),
        composer_model_favorites: s.composer_model_favorites.iter().cloned().collect(),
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

pub(crate) fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

fn duration_label(badge: Option<&ThreadStatusBadge>, now_ms: i64) -> Option<String> {
    let start_ms = parse_iso_ms(badge?.duration_start.as_deref()?)?;
    Some(format_working_duration_label(now_ms - start_ms))
}

fn thread_row(value: &serde_json::Value, shell: &ShellState, now_ms: i64) -> ThreadRow {
    let id = json_str(value, "id");
    let title = json_str(value, "title");
    let title = if title.is_empty() { id.clone() } else { title };
    let project_id = json_str(value, "projectId");
    let resolved = t3_client::sidebar::resolve_thread_status(value, now_ms);
    // 对齐 t3code `packages/client-runtime/src/relativeTime.ts` 的
    // `formatCompactRelativeTime`（行右侧紧凑时间 `now` / `33m` / `3h` / `2d`）。
    let updated_at = format_compact_relative_time(
        resolved.activity_at.as_deref().unwrap_or(""),
        now_ms.max(0) as u64,
    );
    let duration_label = duration_label(resolved.badge.as_ref(), now_ms);
    ThreadRow {
        project_title: shell.project_title(&project_id).unwrap_or("").to_owned(),
        id,
        project_id,
        title,
        status: resolved.status,
        badge: resolved.badge,
        duration_label,
        activity_at: resolved.activity_at,
        updated_at,
        section: t3_client::sidebar::resolve_thread_section(value, now_ms, resolved.status),
        is_unread: resolved.is_unread,
        is_woke: resolved.is_woke,
    }
}

/// 刷新行上的实时时钟（运行时长、相对时间）；仅当显示文案实际变化时返回 true。
fn update_sidebar_clocks(s: &mut AppState, now_ms: i64) -> bool {
    let mut changed = false;
    for row in &mut s.threads {
        let next_duration = duration_label(row.badge.as_ref(), now_ms);
        if row.duration_label != next_duration {
            row.duration_label = next_duration;
            changed = true;
        }
        let next_updated = format_compact_relative_time(
            row.activity_at.as_deref().unwrap_or(""),
            now_ms.max(0) as u64,
        );
        if row.updated_at != next_updated {
            row.updated_at = next_updated;
            changed = true;
        }
    }
    changed
}

/// 从领域状态 `ShellState` 派生视图行，并在选中线程/项目被删除时回退。
pub(crate) fn refresh_shell_rows(s: &mut AppState) {
    let now_ms = now_ms();
    s.projects = project_rows(&s.shell);
    s.threads = s
        .shell
        .threads
        .iter()
        .map(|t| thread_row(t, &s.shell, now_ms))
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
        s.select_thread(next);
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

/// 对齐上游 `EnvironmentRegistry.start`：目录里可拨号的已保存环境各自维持 supervisor 连接。
/// 指纹不变时不重建线程，避免每次 UI 轮询重复Sync。
pub(crate) fn sync_environment_pool(s: &mut AppState) {
    if rune::is_headless() {
        return;
    }
    let targets: Vec<DialableEnvironment> = s
        .env_catalog
        .entries()
        .into_iter()
        .filter_map(|entry| dialable_environment(&s.env_catalog, entry.target.environment_id()))
        .collect();
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    use std::hash::{Hash, Hasher};
    targets.hash(&mut hasher);
    let fingerprint = hasher.finish();
    if s.env_pool_fingerprint == Some(fingerprint) {
        return;
    }
    s.env_pool_fingerprint = Some(fingerprint);
    let active: std::collections::HashSet<&str> = targets
        .iter()
        .map(|target| target.environment_id.as_str())
        .collect();
    s.env_connection_states
        .retain(|id, _| active.contains(id.as_str()));
    s.env_server_configs
        .retain(|id, _| active.contains(id.as_str()));
    if s.env_pool_handle.is_none() {
        let (rx, handle) = spawn_pool();
        s.env_pool_rx = Some(rx);
        s.env_pool_handle = Some(handle);
    }
    if let Some(handle) = &s.env_pool_handle {
        handle.sync(targets);
    }
}

fn drain_environment_pool(s: &mut AppState) -> bool {
    let mut changed = false;
    let Some(rx) = s.env_pool_rx.take() else {
        return false;
    };
    while let Ok(event) = rx.try_recv() {
        changed = true;
        match event {
            EnvironmentPoolEvent::State {
                environment_id,
                state,
            } => {
                s.env_connection_states.insert(environment_id, state);
            }
            EnvironmentPoolEvent::Config {
                environment_id,
                config,
            } => {
                s.env_server_configs.insert(environment_id, *config);
            }
        }
    }
    s.env_pool_rx = Some(rx);
    changed
}

/// 惰性发现已安装字体，并处理 Typography 字体族输入的 400ms 防抖提交。
/// 由 `poll` 每轮最先调用，避免 `rx` 提前返回时跳过。
fn poll_font_picker(s: &mut AppState, tx: &mut Tx) -> bool {
    use crate::settings::appearance::font_picker::{COMMIT_DEBOUNCE, DraftCommit};

    if s.font_catalog.is_none() {
        s.font_catalog = Some(Arc::new(FontCatalog::discover()));
    }
    let catalog = s.font_catalog.clone();
    let catalog = catalog.as_deref();
    // 与 `family_text_input::on_edit` 使用同一墙钟基准记录防抖截止时间。
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0);
    let slots = [
        (0, s.font_family_sans.clone(), false),
        (1, s.font_family_prompt.clone(), false),
        (2, s.font_family_code.clone(), true),
        (3, s.font_family_code.clone(), true),
        (4, s.font_family_terminal.clone(), true),
    ];
    let mut changed = false;
    for (idx, saved, require_mono) in slots {
        let due = s.font_drafts[idx].due;
        let Some(due) = due else { continue };
        if due > now {
            tx.wake_after_key(
                font_wake_key(idx),
                COMMIT_DEBOUNCE.min(Duration::from_secs_f64((due - now).max(0.0))),
            );
            continue;
        }
        let generation = s.font_drafts[idx].generation;
        match s.font_drafts[idx].timer_due(&saved, generation, catalog, require_mono) {
            DraftCommit::Apply => {
                let value = s.font_drafts[idx].text.trim().to_owned();
                apply_font_family(s, idx, value);
                changed = true;
            }
            DraftCommit::None => {
                tx.cancel_wake(font_wake_key(idx));
            }
        }
    }
    changed
}

/// 将已提交的字体族值写入对应偏好字段并持久化。
pub(crate) fn apply_font_family(s: &mut AppState, slot: usize, value: String) {
    match slot {
        0 => s.font_family_sans = value.clone(),
        1 => s.font_family_prompt = value.clone(),
        2 | 3 => s.font_family_code = value.clone(),
        4 => s.font_family_terminal = value.clone(),
        _ => return,
    }
    let edit: fn(&mut AppState) -> &mut TextEdit = match slot {
        0 => |s| &mut s.font_family_sans_edit,
        1 => |s| &mut s.font_family_prompt_edit,
        2 | 3 => |s| &mut s.font_family_code_edit,
        4 => |s| &mut s.font_family_terminal_edit,
        _ => return,
    };
    edit(s).text = value;
    persist_ui(s);
}

/// 立即提交字体族草稿（Enter / blur），返回是否改变了偏好。
pub(crate) fn flush_font_draft(s: &mut AppState, slot: usize) -> bool {
    use crate::settings::appearance::font_picker::DraftCommit;
    let saved = font_family_saved(s, slot).to_owned();
    let require_mono = slot >= 2;
    let catalog = s.font_catalog.as_deref();
    let commit = s.font_drafts[slot].flush(&saved, catalog, require_mono);
    if commit == DraftCommit::Apply {
        apply_font_family(s, slot, s.font_drafts[slot].text.trim().to_owned());
        true
    } else {
        false
    }
}

/// 丢弃字体族草稿（Escape），恢复已保存值且不关闭设置页。
pub(crate) fn discard_font_draft(s: &mut AppState, slot: usize) {
    let saved = font_family_saved(s, slot).to_owned();
    s.font_drafts[slot].discard(&saved);
    let edit: fn(&mut AppState) -> &mut TextEdit = match slot {
        0 => |s| &mut s.font_family_sans_edit,
        1 => |s| &mut s.font_family_prompt_edit,
        2 | 3 => |s| &mut s.font_family_code_edit,
        4 => |s| &mut s.font_family_terminal_edit,
        _ => return,
    };
    edit(s).text = saved;
}

pub(crate) fn font_family_saved(s: &AppState, slot: usize) -> &str {
    match slot {
        0 => &s.font_family_sans,
        1 => &s.font_family_prompt,
        2 | 3 => &s.font_family_code,
        4 => &s.font_family_terminal,
        _ => "",
    }
}

/// 上游 `applyServerConfigProjection` 对 `discoveryUpdated.availableEditors` 的合并。
fn apply_discovery_updated(s: &mut AppState, payload: &serde_json::Value) -> bool {
    let Some(editors) = payload
        .get("availableEditors")
        .and_then(serde_json::Value::as_array)
    else {
        return false;
    };
    let editors = editors
        .iter()
        .filter_map(serde_json::Value::as_str)
        .map(str::to_owned)
        .collect::<Vec<_>>();
    if s.available_editors == editors
        && s.env_server_configs
            .values()
            .all(|config| config.available_editors == editors)
    {
        return false;
    }
    s.available_editors = editors.clone();
    for config in s.env_server_configs.values_mut() {
        config.available_editors = editors.clone();
    }
    true
}

pub fn poll(s: &mut AppState, _dt: f64, tx: &mut Tx) -> bool {
    let mut changed = false;
    changed |= poll_font_picker(s, tx);
    if s.applied_font_smoothing != Some(s.font_smoothing) {
        s.applied_font_smoothing = Some(s.font_smoothing);
        #[cfg(target_os = "macos")]
        tx.set_font_smoothing(if s.font_smoothing {
            rune::FontSmoothing::On
        } else {
            rune::FontSmoothing::Off
        });
        #[cfg(not(target_os = "macos"))]
        let _ = tx;
    }
    changed |= drain_voice_results(s, tx);
    sync_environment_pool(s);
    changed |= drain_environment_pool(s);
    let Some(rx) = s.rx.take() else {
        return changed;
    };
    while let Ok(event) = rx.try_recv() {
        changed = true;
        match event {
            ClientEvent::Config(t3_contracts::ConfigStreamEvent::Snapshot { config, .. }) => {
                settings::apply_config(s, &config);
                s.available_editors = config.available_editors.clone();
                // Primary 不写入 targets；若该环境同时作为已保存连接存在，只同步其标签。
                if s.env_catalog.set_environment_label(
                    &config.environment.environment_id,
                    &config.environment.label,
                ) {
                    persist_env_catalog(s);
                }
                s.environment_label = Some(config.environment.label.clone());
                s.status = format!(
                    "已连接 · {} · server {}",
                    config.environment.label, config.environment.server_version
                );
            }
            ClientEvent::Config(t3_contracts::ConfigStreamEvent::DiscoveryUpdated {
                payload,
                ..
            }) => {
                changed |= apply_discovery_updated(s, &payload);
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
                    if matches!(item, t3_contracts::ThreadStreamItem::Synchronized { .. }) {
                        s.thread_sync_synchronizing = false;
                        s.thread_sync_error = false;
                    }
                    if let t3_contracts::ThreadStreamItem::Snapshot {
                        has_more_history,
                        history_cursor,
                        ..
                    } = &item
                    {
                        s.history_cursor =
                            has_more_history.then(|| history_cursor.clone()).flatten();
                    }
                    s.timeline.apply_stream_item(&item);
                }
            }
            ClientEvent::ThreadHistoryPage { thread_id, page } => {
                if s.selected_thread.as_deref() == Some(thread_id.as_str()) {
                    s.history_cursor = page
                        .has_more_history
                        .then(|| page.next_cursor.clone())
                        .flatten();
                    if s.timeline.prepend_history_page(&page) {
                        changed = true;
                    }
                }
            }
            ClientEvent::CommandResult { tag, result, .. } => {
                if tag == t3_client::commands::REFRESH_PROVIDERS {
                    s.providers_refreshing = false;
                    s.status = match crate::settings::parse_refreshed_providers(result) {
                        Ok(providers) => {
                            s.provider_snapshot.providers = providers;
                            "provider 状态已刷新".to_owned()
                        }
                        Err(err) => format!("刷新 provider 失败: {err}"),
                    };
                } else {
                    s.status = match result {
                        Ok(value) => format!(
                            "命令已接受 · seq {}",
                            value.get("sequence").and_then(|v| v.as_u64()).unwrap_or(0)
                        ),
                        Err(msg) => format!("命令失败: {msg}"),
                    };
                }
                changed = true;
            }
            ClientEvent::ThreadSyncError(msg) => {
                s.status = msg;
                s.thread_sync_error = true;
                s.thread_sync_synchronizing = true;
            }
            ClientEvent::State(RpcState::Failed(msg)) => {
                s.status = format!("连接失败: {msg}");
            }
            ClientEvent::State(RpcState::Connecting) => {
                s.status = "正在连接…".to_owned();
            }
            ClientEvent::Raw { tag, value } => {
                if tag == t3_client::commands::PROVIDER_AUTH_SUBSCRIBE
                    && let Ok(state) = serde_json::from_value::<
                        t3_contracts::provider_setup::ProviderAuthState,
                    >(value)
                    && !state.instance_id.is_empty()
                {
                    s.provider_auth_states
                        .insert(state.instance_id.clone(), state);
                    changed = true;
                }
            }
            ClientEvent::ThreadDecodeFailed { .. }
            | ClientEvent::TerminalAttach { .. }
            | ClientEvent::TerminalMetadata { .. }
            | ClientEvent::State(_)
            | ClientEvent::Config(_)
            | ClientEvent::Cancelled { .. } => {}
        }
    }
    s.rx = Some(rx);
    let now = now_ms();
    if s.copied_message.is_some() && now >= s.copied_until_ms {
        s.copied_message = None;
        changed = true;
    }
    changed |= update_sidebar_clocks(s, now);
    if s.settings_open && s.settings_section == crate::settings::SettingsNavSection::Voice {
        request_status(s);
    }
    if s.settings_open && s.settings_section == crate::settings::SettingsNavSection::Providers {
        changed |= crate::settings::sync_provider_display_name(s);
        crate::settings::sync_provider_auth_subscription(s);
        crate::settings::sync_provider_environment(s);
    }
    if s.rx.is_some() || s.env_pool_rx.is_some() || s.voice.rx.is_some() {
        tx.wake_after(std::time::Duration::from_millis(POLL_MS));
    }
    changed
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
    s.projects_menu_anchor = "sidebar-projects";
    s.project_scope = (id != "all").then(|| id.to_owned());
}

/// New Thread 按钮：清理当前选择并进入新会话草稿（模型选择接入后再派发 thread.create）。
pub(crate) fn start_new_thread(s: &mut AppState) {
    s.select_thread(None);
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
    let theme = s.theme(cx.system_dark());
    let t = theme.tok();
    cx.titlebar_height(TITLEBAR_H);
    // Rune 默认不给 on_press 元素设置指针光标，须在每次 view 中显式启用；
    // 单个根入口覆盖所有按钮、可点击行与菜单项，禁用的控件显示 NotAllowed。
    cx.press_cursor(rune::Cursor::Pointer);
    cx.disabled_cursor(rune::Cursor::NotAllowed);

    // 全高侧边栏（theme.sidebar.bg）+ 右侧主区域（theme.palette.bg）：
    // 默认 T3 Code 深色下两者同为 #000000（对齐 index.css `[data-app-sidebar]`
    // 与 `:root` 深色变量），视觉层次由 `surface-grain` 噪点与侧边栏行/边框提供，
    // 中间 1px 分割线全高。
    // 设置以模态对话框叠在会话之上（t3code AppRouteModal），会话内容仍在背景中。
    let (viewport_w, viewport_h) = cx.window_size();
    let inline_reserve = crate::chat::thread_details::inline_reserve(s, viewport_w, viewport_h);
    let mut layer = Vec::new();
    crate::sidebar::header::projects_menu::projects_menu(s, &theme, &mut layer);
    crate::chat::thread_details::thread_details_card(s, &theme, viewport_w, viewport_h, &mut layer);
    if s.settings_open {
        settings::build_dialog(s, &theme, &mut layer);
    }
    let sidebar_w = if s.sidebar_open {
        clamp_sidebar_width(s.sidebar_width, viewport_w, s.interface_font_size)
    } else {
        0.0
    };
    let right_panel_w = if s.right_panel_open {
        crate::chrome::right_panel::panel_width(s)
    } else {
        0.0
    };
    let main_x = sidebar_w;
    let main_w = (viewport_w - sidebar_w - right_panel_w).max(0.0);
    row()
        .key("root")
        .w_full()
        .h_full()
        .fill(t.bg)
        .child(if s.sidebar_open {
            crate::sidebar::sidebar(s, cx, &theme)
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
                .child(crate::chrome::titlebar::titlebar(s, cx, &theme))
                .child(crate::chat::chat_view(
                    s,
                    crate::chat::ChatViewport {
                        main_width: main_w,
                        reserved_right: inline_reserve,
                        main_x,
                        titlebar_h: TITLEBAR_H,
                        viewport_h,
                        viewport_w,
                    },
                    &theme,
                    &mut layer,
                )),
        )
        .child(if s.right_panel_open {
            crate::chrome::right_panel::right_panel(s, &theme)
        } else {
            el()
        })
        // 对齐 t3code `data-sidebar-control` overlay：固定在窗口左上角、
        // 位于侧边栏树之外；窗口左侧按钮与 SidebarTrigger 开关时始终挂载。
        .child(crate::chrome::sidebar_control_overlay(s, &theme))
        // 拖拽 rail 叠在面板与主区域之上，命中区跨分割线两侧（悬停高亮与分割线同中心）。
        .child(if s.sidebar_open {
            crate::sidebar::resize_handle(s, viewport_w, &theme)
        } else {
            el().key("sidebar-resize-closed")
        })
        .child(if s.right_panel_open {
            crate::chrome::right_panel::resize_handle(s, viewport_w, &theme)
        } else {
            el().key("right-panel-resize-closed")
        })
        .children(layer)
}

/// 演示/快照场景：预置两个环境，用于展示多环境下的 Load balancing。
fn scene_two_environments(s: &mut AppState) {
    s.env_view = EnvironmentsView::List;
    for (environment_id, connection_id, label, http, ws) in [
        (
            "env-local",
            "bearer:env-local:http://127.0.0.1:13773",
            "dev",
            "http://127.0.0.1:13773",
            "ws://127.0.0.1:13773/",
        ),
        (
            "env-remote",
            "bearer:env-remote:https://staging.example",
            "staging",
            "https://staging.example",
            "wss://staging.example/",
        ),
    ] {
        s.env_catalog
            .register_connection(&ConnectionRegistration::BearerConnectionRegistration {
                target: ConnectionTarget::bearer(environment_id, label, connection_id),
                profile: ConnectionProfile::bearer(connection_id, environment_id, label, http, ws),
                credential: ConnectionCredential::bearer("proof-token"),
            });
    }
    s.env_catalog.set_pinned("env-local", true);
}

/// 演示/快照场景：预置覆盖各类 TurnItem 的时间线，供 headless 验证行分类渲染。
fn scene_timeline_demo(s: &mut AppState) {
    // 场景只验证时间线渲染，不连接 server，避免 shell 快照自动选线程后清空示例时间线。
    s.rx = None;
    s.handle = None;
    s.projects.clear();
    s.threads.clear();
    s.projects.push(ProjectRow {
        id: "demo-project".into(),
        title: "demo".into(),
    });
    s.threads.push(ThreadRow {
        id: "demo-thread".into(),
        project_id: "demo-project".into(),
        title: "Timeline demo".into(),
        project_title: "demo".into(),
        status: t3_shared::thread_status::ThreadListStatus::Ready,
        badge: None,
        duration_label: None,
        activity_at: None,
        updated_at: "now".into(),
        section: t3_shared::thread_status::SidebarSection::Settled,
        is_unread: false,
        is_woke: false,
    });
    s.selected_thread = Some("demo-thread".into());
    s.timeline_minimap_active = None;
    s.minimap = MinimapState::default();
    let mut items = Vec::new();
    let mut position = 0u64;
    {
        let mut push = |source_item_id: &str, item: TurnItem| {
            items.push(ProjectedTurnItem {
                position,
                visibility: "local".into(),
                source_item_id: source_item_id.into(),
                created_at_ms: None,
                item,
            });
            position += 1;
        };
        push(
            "demo-user",
            TurnItem::user_message("帮我检查 timeline 渲染"),
        );
        push(
            "demo-assistant",
            TurnItem::AssistantMessage {
                message_id: "demo-message".into(),
                text: "先看 **timeline** 的行分类，再补测试。".into(),
                streaming: false,
            },
        );
        push("demo-user-2", TurnItem::user_message("继续检查 minimap"));
        push(
            "demo-thought",
            TurnItem::Reasoning {
                text: "把 row kind 放到 t3_shared 纯逻辑里".into(),
                streaming: true,
            },
        );
        push(
            "demo-plan",
            TurnItem::ProposedPlan {
                plan_id: "demo-plan".into(),
                markdown: "- 派生 row\n- 分类渲染".into(),
                streaming: false,
            },
        );
        push(
            "demo-todo",
            TurnItem::TodoList {
                steps: vec![
                    serde_json::json!({"id": "1", "text": "检查协议", "status": "completed", "durationMs": 1200}),
                    serde_json::json!({"id": "2", "text": "补充测试", "status": "running"}),
                ],
            },
        );
        push(
            "demo-file",
            TurnItem::FileChange {
                file_name: "crates/t3_shared/src/timeline.rs".into(),
                additions: Some(12),
                deletions: Some(0),
                diff_str: Some("+ pub fn derive_timeline_rows".into()),
            },
        );
        push(
            "demo-command",
            TurnItem::CommandExecution {
                input: "cargo test -p t3_shared".into(),
            },
        );
        push(
            "demo-notice",
            TurnItem::Notification {
                summary: "Notice".into(),
                detail: Some("时间线示例通知".into()),
                title: Some("Notice".into()),
                body: None,
            },
        );
        push(
            "demo-system",
            TurnItem::SystemNotice {
                message: "System notice".into(),
                level: "info".into(),
            },
        );
        push(
            "demo-error",
            TurnItem::Error {
                title: "Error".into(),
                message: "示例错误卡片".into(),
                failure: serde_json::Value::Null,
            },
        );
    }
    s.timeline.reset(items);
}
/// 演示/快照场景：预置 provider snapshot 并打开 Providers 设置页。
fn scene_provider_demo(s: &mut AppState) {
    s.rx = None;
    s.handle = None;
    s.projects.clear();
    s.threads.clear();
    s.selected_thread = None;
    s.settings_open = true;
    s.settings_section = crate::settings::SettingsNavSection::Providers;
    s.selected_provider_instance = Some("codex".into());
    s.providers_refreshing = false;
    s.provider_display_name_for = None;
    s.provider_accent_picker_open = false;
    s.provider_model_filter = TextEdit::default();
    s.provider_model_add_open = false;
    s.provider_model_add_slug = TextEdit::default();
    s.provider_model_add_error.clear();
    s.provider_add_open = false;
    s.provider_add_driver = "codex".into();
    s.provider_add_name = TextEdit::default();
    s.provider_add_id = TextEdit::default();
    s.provider_add_color = None;
    s.provider_add_color_open = false;
    s.provider_add_error.clear();
    s.provider_auth_states.clear();
    s.provider_auth_subscribed = None;
    s.provider_env_rows.clear();
    s.provider_env_for = None;
    s.provider_env_dirty = false;
    s.provider_env_error.clear();
    let providers: Vec<t3_contracts::provider::ServerProvider> =
        serde_json::from_value(serde_json::json!([
            {
                "instanceId": "codex",
                "driver": "codex",
                "displayName": "Codex",
                "enabled": true,
                "installed": true,
                "version": "0.55.0",
                "status": "ready",
                "auth": {
                    "status": "authenticated",
                    "type": "chatgpt",
                    "label": "ChatGPT Pro Subscription",
                    "email": "dev@example.test"
                },
                "setup": { "canAuthenticate": true, "canInstall": false },
                "models": [
                    { "slug": "gpt-5.4", "name": "GPT-5.4", "isCustom": false, "isDefault": true },
                    { "slug": "gpt-5.4-mini", "name": "GPT-5.4 mini", "isCustom": false }
                ]
            },
            {
                "instanceId": "claudeAgent",
                "driver": "claudeAgent",
                "displayName": "Claude",
                "enabled": true,
                "installed": false,
                "status": "warning",
                "auth": { "status": "unauthenticated", "type": "oauth" },
                "setup": { "canAuthenticate": true, "canInstall": true },
                "models": []
            },
            {
                "instanceId": "cursor",
                "driver": "cursor",
                "displayName": "Cursor",
                "enabled": false,
                "installed": true,
                "version": "1.2.3",
                "status": "ready",
                "auth": { "status": "authenticated", "type": "cursor" },
                "setup": { "canAuthenticate": true, "canInstall": false },
                "models": []
            }
        ]))
        .unwrap();
    let instances: std::collections::BTreeMap<
        String,
        t3_contracts::provider::ProviderInstanceConfig,
    > = serde_json::from_value(serde_json::json!({
        "codex": {
            "driver": "codex",
            "displayName": "Work Codex",
            "enabled": true,
            "usageAccess": "allowed",
            "environment": [
                { "name": "OPENAI_API_KEY", "value": "", "sensitive": true, "valueRedacted": true },
                { "name": "CODEX_HOME", "value": "/tmp/codex", "sensitive": false }
            ]
        },
        "cursor": {
            "driver": "cursor",
            "enabled": false
        }
    }))
    .unwrap();
    let background_activity = serde_json::from_value(serde_json::json!({
        "schemaVersion": 1,
        "profile": "custom",
        "baseProfile": "balanced",
        "overrides": { "providerHealthRefreshInterval": 60000 }
    }))
    .unwrap();
    s.provider_snapshot = t3_contracts::provider::ProviderSnapshot {
        providers,
        instances,
    };
    s.server_settings = t3_contracts::server_settings::ServerSettingsSnapshot {
        auto_update_providers: true,
        background_activity,
        ..Default::default()
    };
    crate::settings::sync_provider_display_name(s);
    crate::settings::sync_provider_environment(s);
}

/// 演示/快照场景：打开 Maintenance 设置页并预置 server settings。
fn scene_maintenance_demo(s: &mut AppState) {
    s.rx = None;
    s.handle = None;
    s.projects.clear();
    s.threads.clear();
    s.selected_thread = None;
    s.settings_open = true;
    s.settings_section = crate::settings::SettingsNavSection::Maintenance;
    s.server_info = crate::settings::ServerInfo {
        label: "Local".into(),
        environment_id: "local".into(),
        server_version: "0.1.18".into(),
        platform: "linux".into(),
        orchestration_protocol_version: Some(1),
        hostname: "workstation".into(),
        cwd: "/repo".into(),
        machine_kind: crate::settings::EnvironmentKind::Desktop,
        detected_machine_kind: Some(crate::settings::EnvironmentKind::Desktop),
        capabilities: t3_contracts::environment::ExecutionEnvironmentCapabilities {
            environment_name: true,
            environment_icon: true,
            ..Default::default()
        },
    };
    s.server_settings = t3_contracts::server_settings::ServerSettingsSnapshot::default();
}

fn scene_timeline_attachments(s: &mut AppState) {
    use t3_contracts::ChatAttachment;
    scene_timeline_demo(s);
    s.timeline.items.push(t3_contracts::ProjectedTurnItem {
        position: 100,
        visibility: "local".into(),
        source_item_id: "attach-user".into(),
        created_at_ms: None,
        item: t3_contracts::TurnItem::UserMessage {
            text: "看看这两份附件".into(),
            attachments: vec![
                ChatAttachment::Image {
                    id: "img-1".into(),
                    name: "shot.png".into(),
                    mime_type: "image/png".into(),
                    size_bytes: 2048,
                },
                ChatAttachment::File {
                    id: "file-1".into(),
                    name: "notes.md".into(),
                    mime_type: "text/markdown".into(),
                    size_bytes: 1536 * 1024,
                },
            ],
            input_intent: Some("steer".into()),
        },
    });
}

fn scene_timeline_timers(s: &mut AppState) {
    scene_timeline_demo(s);
    let started = now_ms() - 30_000;
    for item in &mut s.timeline.items {
        if item.source_item_id == "demo-assistant" || item.source_item_id == "demo-file" {
            item.created_at_ms = Some(started);
        }
    }
    if let Some(assistant) = s
        .timeline
        .items
        .iter_mut()
        .find(|item| item.source_item_id == "demo-assistant")
        && let t3_contracts::TurnItem::AssistantMessage { streaming, .. } = &mut assistant.item
    {
        *streaming = true;
    }
}

pub type UiScene = (&'static str, fn(&mut AppState));
pub const SCENES: &[UiScene] = &[
    ("two-environments", scene_two_environments),
    ("timeline-demo", scene_timeline_demo),
    ("timeline-attachments", scene_timeline_attachments),
    ("timeline-timers", scene_timeline_timers),
    ("provider-demo", scene_provider_demo),
    ("maintenance-demo", scene_maintenance_demo),
];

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
    use t3_contracts::{ServerConfig, ShellSnapshot};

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
        apply_shell_item(
            s,
            &ShellStreamItem::Snapshot {
                snapshot,
                resolved_repository_identity_roots: None,
            },
        )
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
    fn discovery_updated_merges_available_editors_into_server_configs() {
        let mut s = empty_state();
        let config: ServerConfig = serde_json::from_value(serde_json::json!({
            "environment": {
                "environmentId": "env-1",
                "label": "Local",
                "serverVersion": "0.1.18",
                "platform": { "os": "linux", "arch": "x64" }
            },
            "cwd": "/repo"
        }))
        .unwrap();
        s.env_server_configs.insert("env-1".to_owned(), config);

        let payload = serde_json::json!({ "availableEditors": ["vscode", "file-manager"] });
        assert!(apply_discovery_updated(&mut s, &payload));
        assert_eq!(s.available_editors, ["vscode", "file-manager"]);
        assert_eq!(
            s.env_server_configs["env-1"].available_editors,
            ["vscode", "file-manager"]
        );
        assert!(!apply_discovery_updated(&mut s, &payload));
        assert!(!apply_discovery_updated(
            &mut s,
            &serde_json::json!({ "refusedUpdates": [] })
        ));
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

        // 线程 patch：标题 + 未读失败运行，保留 projectId；状态由 shell 运行信息派生。
        apply_shell_item(
            &mut s,
            &ShellStreamItem::ThreadPatched {
                sequence: 6,
                location: "active".into(),
                thread_id: "t1".into(),
                patch: serde_json::json!({
                    "title": "Renamed",
                    "status": "failed",
                    "latestRunId": "run:1",
                    "latestRunRequestedAt": "2026-12-30T12:00:00.000Z",
                    "latestRunCompletedAt": "2026-12-30T12:01:00.000Z",
                    "updatedAt": "2026-12-30T12:01:00.000Z"
                }),
            },
        );
        assert_eq!(s.threads[0].title, "Renamed");
        assert_eq!(s.threads[0].status, ThreadListStatus::Failed);
        let badge = s.threads[0].badge.as_ref().expect("failed badge");
        assert_eq!(badge.label, "Failed");
        assert_eq!(
            badge.icon,
            t3_shared::thread_status::ThreadStatusIcon::Failed
        );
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
    fn sidebar_thread_filter_combines_project_scope_and_query() {
        let mut s = empty_state();
        let row = ThreadRow {
            id: "t1".into(),
            project_id: "p1".into(),
            title: "Fix Login".into(),
            project_title: "t3code".into(),
            status: ThreadListStatus::Ready,
            badge: None,
            duration_label: None,
            activity_at: None,
            updated_at: String::new(),
            section: t3_shared::thread_status::SidebarSection::Active,
            is_unread: false,
            is_woke: false,
        };
        assert!(thread_visible(&s, &row, ""));
        assert!(thread_visible(&s, &row, "login"));
        assert!(thread_visible(&s, &row, "t3code"));
        assert!(!thread_visible(&s, &row, "settings"));
        s.project_scope = Some("p2".into());
        assert!(!thread_visible(&s, &row, ""));
    }

    #[test]
    fn resize_handles_center_on_dividers_and_show_resize_cursor() {
        let mut s = empty_state();
        s.right_panel_open = true;
        let sidebar_width = clamp_sidebar_width(s.sidebar_width, WINDOW_W, s.interface_font_size);
        // 1px 分割线中心 = 面板右缘 - 0.5；拖拽 rail 的命中区应跨分割线两侧（含主区域一侧）。
        let sidebar_center = sidebar_width - 0.5;
        let right_center = WINDOW_W - s.right_panel_width - 0.5;
        let mut rt = rune::Runtime::new(s, view, (WINDOW_W, WINDOW_H), rune::Env::new(true, 1.0));
        rt.frame(0.0);
        rt.pointer_move(sidebar_center - 4.0, 100.0);
        assert_eq!(rt.cursor(), rune::Cursor::ResizeEw);
        rt.pointer_move(sidebar_center + 4.0, 100.0);
        assert_eq!(rt.cursor(), rune::Cursor::ResizeEw);
        rt.pointer_move(right_center - 4.0, 100.0);
        assert_eq!(rt.cursor(), rune::Cursor::ResizeEw);
        rt.pointer_move(right_center + 4.0, 100.0);
        assert_eq!(rt.cursor(), rune::Cursor::ResizeEw);
        rt.pointer_move(600.0, 400.0);
        assert_ne!(rt.cursor(), rune::Cursor::ResizeEw);
    }

    #[test]
    fn clickable_elements_show_pointer_cursor_on_hover() {
        let mut s = empty_state();
        apply_snapshot(&mut s, test_snapshot());
        let mut rt = rune::Runtime::new(s, view, (WINDOW_W, WINDOW_H), rune::Env::new(true, 1.0));
        rt.frame(0.0);
        // 从真实布局树取可点击元素中心，避免不同桌面窗口按钮布局导致的坐标漂移。
        for key in ["sidebar-toggle", "thread-t1"] {
            let e = rt
                .elements()
                .into_iter()
                .find(|e| e.key.as_deref() == Some(key))
                .unwrap_or_else(|| panic!("缺少元素 {key}"));
            let center = (e.rect[0] + e.rect[2] / 2.0, e.rect[1] + e.rect[3] / 2.0);
            rt.pointer_move(center.0, center.1);
            assert_eq!(rt.cursor(), rune::Cursor::Pointer, "{key} 悬停光标");
        }
        // 空白标题栏区域不是可点击元素，保持默认箭头。
        rt.pointer_move(600.0, 17.0);
        assert_eq!(rt.cursor(), rune::Cursor::Default, "blank titlebar");
    }

    #[test]
    fn sidebar_duration_label_ticks_only_when_displayed_unit_changes() {
        let badge = ThreadStatusBadge {
            label: "Working",
            icon: t3_shared::thread_status::ThreadStatusIcon::Working,
            tone: t3_shared::thread_status::ThreadStatusTone::Info,
            duration_start: Some("2026-12-30T12:00:00.000Z".into()),
        };
        let start = parse_iso_ms("2026-12-30T12:00:00.000Z").unwrap();
        assert_eq!(
            duration_label(Some(&badge), start + 5_000).as_deref(),
            Some("5s")
        );
        assert_eq!(
            duration_label(Some(&badge), start + 59_900).as_deref(),
            Some("59s")
        );
        assert_eq!(
            duration_label(Some(&badge), start + 61_500).as_deref(),
            Some("1m")
        );

        let mut s = empty_state();
        s.threads = vec![ThreadRow {
            id: "t1".into(),
            project_id: "p1".into(),
            title: "Working".into(),
            project_title: "t3code".into(),
            status: ThreadListStatus::Working,
            badge: Some(badge),
            duration_label: Some("5s".into()),
            activity_at: Some("2026-12-30T12:00:00.000Z".into()),
            updated_at: "now".into(),
            section: t3_shared::thread_status::SidebarSection::Working,
            is_unread: false,
            is_woke: false,
        }];
        assert!(!update_sidebar_clocks(&mut s, start + 5_400));
        assert!(update_sidebar_clocks(&mut s, start + 6_000));
        assert_eq!(s.threads[0].duration_label.as_deref(), Some("6s"));
        assert!(!update_sidebar_clocks(&mut s, start + 6_500));
    }

    #[test]
    fn thread_row_projects_failed_shell_to_failed_badge() {
        let shell = ShellState::default();
        let now = parse_iso_ms("2026-12-30T20:50:00.000Z").unwrap();
        let row = thread_row(
            &serde_json::json!({
                "id": "thread:1",
                "projectId": "project:1",
                "title": "New thread",
                "status": "failed",
                "latestRunId": "run:1",
                "latestRunRequestedAt": "2026-12-30T20:45:37.881Z",
                "latestRunStartedAt": null,
                "latestRunCompletedAt": "2026-12-30T20:45:46.230Z",
                "lastVisitedAt": "2026-12-27T19:11:06.625Z",
                "updatedAt": "2026-12-30T20:45:46.347Z"
            }),
            &shell,
            now,
        );
        assert_eq!(row.status, ThreadListStatus::Failed);
        assert_eq!(row.badge.as_ref().unwrap().label, "Failed");
        assert_eq!(row.duration_label, None);
        assert_eq!(row.updated_at, "4m");
        assert!(row.is_unread);
    }

    #[test]
    fn shelf_expansion_defaults_and_toggles() {
        use t3_shared::thread_status::SidebarSection;
        let s = empty_state();
        assert!(s.shelf_expanded(SidebarSection::Working));
        assert!(!s.shelf_expanded(SidebarSection::Snoozed));
        assert!(!s.shelf_expanded(SidebarSection::Settled));

        let mut s = s;
        s.toggle_shelf(SidebarSection::Settled);
        assert!(s.shelf_expanded(SidebarSection::Settled));
        s.toggle_shelf(SidebarSection::Working);
        assert!(!s.shelf_expanded(SidebarSection::Working));
    }

    #[test]
    fn reconnect_without_launch_reports_missing_credentials() {
        let mut s = empty_state();
        s.server_url = "ws://127.0.0.1:13773/ws".into();
        s.rx = None;
        s.launch = None;
        reconnect(&mut s);
        assert!(s.status.contains("未提供凭据"), "status={}", s.status);
        assert!(s.rx.is_none());
    }

    #[test]
    fn settings_open_and_close_resets_search() {
        let mut s = empty_state();
        settings::open(&mut s);
        assert!(s.settings_open);
        assert_eq!(s.settings_section, SettingsNavSection::General);
        s.settings_section = SettingsNavSection::About;
        s.settings_search.text = "theme".into();
        settings::close(&mut s);
        assert!(!s.settings_open);
        assert!(s.settings_search.text.is_empty());
        settings::open(&mut s);
        assert_eq!(s.settings_section, SettingsNavSection::General);
    }

    #[test]
    fn settings_search_advanced_targets_open_typography_fold() {
        use crate::settings::appearance::typography::reveal_advanced_for_search;

        let mut s = empty_state();
        assert!(!s.typography_advanced_open);
        assert!(!s.separate_fonts);

        s.settings_search.text = "separate fonts".into();
        reveal_advanced_for_search(&mut s);
        assert!(s.typography_advanced_open);
        assert!(!s.separate_fonts);

        let mut s = empty_state();
        s.settings_search.text = "prompt font".into();
        reveal_advanced_for_search(&mut s);
        assert!(s.typography_advanced_open);
        assert!(s.separate_fonts);
    }

    #[test]
    fn settings_nav_text_is_not_selectable_but_search_stays_editable() {
        let mut s = empty_state();
        settings::open(&mut s);
        let mut rt = rune::Runtime::new(s, view, (WINDOW_W, WINDOW_H), rune::Env::new(true, 1.0));
        rt.frame(0.0);
        fn center(rt: &rune::Runtime<AppState>, key: &str) -> (f32, f32) {
            let e = rt
                .elements()
                .into_iter()
                .find(|e| e.key.as_deref() == Some(key))
                .unwrap_or_else(|| panic!("缺少元素 {key}"));
            (e.rect[0] + e.rect[2] / 2.0, e.rect[1] + e.rect[3] / 2.0)
        }
        // 导航按钮是可点击的，光标应是手型而不是文本 I-beam。
        let (x, y) = center(&rt, "settings-nav-general");
        rt.pointer_move(x, y);
        assert_eq!(rt.cursor(), rune::Cursor::Pointer);
        // 分组标题不是可点击元素，且不可选中，应保持默认箭头。
        let (x, y) = center(&rt, "settings-nav-group-1-heading");
        rt.pointer_move(x, y);
        assert_eq!(rt.cursor(), rune::Cursor::Default);
        // 导航里的搜索框仍可编辑（text_input 不受 selection_enabled(false) 影响）。
        let (x, y) = center(&rt, "settings-search");
        rt.pointer_move(x, y);
        assert_eq!(rt.cursor(), rune::Cursor::Text);
    }

    #[test]
    fn composer_matches_upstream_surface_and_send_button() {
        let mut s = empty_state();
        apply_snapshot(&mut s, test_snapshot());
        s.composer.text = "hello".into();
        let mut rt = rune::Runtime::new(s, view, (WINDOW_W, WINDOW_H), rune::Env::new(true, 1.0));
        rt.frame(0.0);

        let elements = rt.elements();
        let surface = elements
            .iter()
            .find(|e| e.key.as_deref() == Some("composer-surface"))
            .expect("缺少 composer-surface");
        assert_eq!(surface.radius, 16.0, "composer 卡片应为 rounded-2xl");

        let input = elements
            .iter()
            .find(|e| e.key.as_deref() == Some("composer"))
            .expect("缺少 composer 输入框");
        // 上游 leading-relaxed(1.625) × 14pt × 2 行 + 8pt = 54pt。
        let expected_min_h =
            (rt.split().1.state.font_size_prompt as f32 * 1.625 * 2.0 + 8.0).ceil();
        assert!(
            (input.rect[3] - expected_min_h).abs() < 0.5,
            "composer 输入框最小高度应为 2lh+8pt（{expected_min_h}pt），实际 {}",
            input.rect[3]
        );

        let send = elements
            .iter()
            .find(|e| e.key.as_deref() == Some("send"))
            .expect("缺少 Send 按钮");
        assert_eq!(send.rect[2], 32.0, "发送按钮宽度应为 32pt");
        assert_eq!(send.rect[3], 32.0, "发送按钮高度应为 32pt");
        assert_eq!(send.radius, 999.0, "发送按钮应为圆形");
        let arrow = elements
            .iter()
            .find(|e| e.role == "icon" && e.path.starts_with(&format!("{}/", send.path)))
            .expect("Send 按钮内缺少箭头图标");
        let dx = (arrow.rect[0] + arrow.rect[2] / 2.0) - (send.rect[0] + send.rect[2] / 2.0);
        let dy = (arrow.rect[1] + arrow.rect[3] / 2.0) - (send.rect[1] + send.rect[3] / 2.0);
        assert!(
            dx.abs() < 0.5 && dy.abs() < 0.5,
            "发送图标未居中: dx={dx}, dy={dy}"
        );
        let p = rt.split().1.state.theme(true).palette;
        assert_eq!(send.fill, p.action, "可发送时按钮底色应为 message-action");
        assert_eq!(
            send.label.as_deref(),
            Some("Submit message"),
            "发送按钮 aria-label 应对齐上游 submitLabel"
        );
        let (x, y) = (
            send.rect[0] + send.rect[2] / 2.0,
            send.rect[1] + send.rect[3] / 2.0,
        );
        rt.pointer_move(x, y);
        for step in 1..=20 {
            rt.frame(step as f64 * 0.016);
        }
        assert_eq!(
            rt.cursor(),
            rune::Cursor::Pointer,
            "发送按钮悬停应为手型光标"
        );
        let send = rt
            .elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some("send"))
            .expect("悬停后缺少 Send 按钮");
        assert_eq!(
            send.effective_fill,
            Some(p.action.mix(p.bg, 0.10)),
            "悬停底色应对齐上游 message-action-hover"
        );
        assert!(
            (send.scale - 1.05).abs() < 0.005,
            "悬停时应对齐上游 hover:scale-105，实际 {}",
            send.scale
        );
    }

    #[test]
    fn select_thread_remembers_and_restores_follow_state() {
        use t3_shared::timeline::TimelineFollow;

        let mut s = empty_state();
        s.selected_thread = Some("t1".into());
        s.timeline_follow = TimelineFollow::Released { at_end: false };
        s.minimap.scroll_offset = 320.0;

        s.select_thread(Some("t2".into()));
        assert_eq!(s.selected_thread.as_deref(), Some("t2"));
        assert_eq!(s.timeline_follow, TimelineFollow::Following);
        assert_eq!(s.remembered_timeline_positions["t1"].scroll_offset, 320.0);
        assert!(!s.remembered_timeline_positions["t1"].at_end);

        s.timeline_follow = TimelineFollow::Following;
        s.select_thread(Some("t1".into()));
        assert_eq!(
            s.timeline_follow,
            TimelineFollow::Released { at_end: false }
        );
    }
}
