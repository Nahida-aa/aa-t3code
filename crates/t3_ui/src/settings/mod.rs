//! Settings 模态：分组导航、页面分发、弹层与对话框。
//!
//! 子模块按功能拆分：`general` / `appearance` / `environments`（列表与添加表单，含
//! `map` 子模块的 FleetCanvas 地图）/ `sharing_access`；共享类型与模态壳留在本模块。
//! 视觉原语在 `primitives`（仍通过 `crate::settings::*` 导出），Load balancing 组件在
//! `load_balancing`。

pub(crate) mod appearance;
mod chat;
pub(crate) mod environments;
mod general;
mod maintenance;
mod primitives;
mod projects;
mod providers;
pub mod scoped_settings;
mod sharing_access;
mod voice;

pub(crate) use self::providers::{
    EnvironmentDraftRow, parse_refreshed_providers, sync_provider_auth_subscription,
    sync_provider_display_name, sync_provider_environment,
};

pub mod load_balancing;
pub use load_balancing::{
    LoadBalancingEnvironment, LoadBalancingHost, LoadBalancingSettings, LoadPreference,
    summarize_load_preferences,
};
pub use primitives::*;

pub(crate) use self::environments::{EnvironmentKind, EnvironmentsView};

use self::environments::{env_dialogs, env_more_menu, local_env_confirm_dialog};
use self::general::display_select_menu;

use rune::tok::type_;
use rune::{Color, El, TextEdit, TextStyle, Tx, col, el, icon, row, text, text_input};
// `provider appearance` 的 TextEdit 状态由 app 的 poll 同步，详见 `providers::sync_provider_display_name`。
use rune_kit::headless;

use crate::theme::color;
use crate::theme::{self, Palette};
use aa_ui_rune::icons;

use crate::app::AppState;
use t3_contracts::ServerConfig;

/// t3code `WorkspacePageContainer` (`width="readable"` = `max-w-4xl` = 896pt,
/// `px-5 sm:px-6` = 24pt)：内容区 879pt 下页面宽 831pt，居中留白各 24pt。
pub(crate) const SETTINGS_PAGE_W: f32 = 831.0;

/// 设置内容区头部 `header h-12 border-b ps-5 pe-2` = 48pt。
pub(crate) const SETTINGS_HEADER_H: f32 = 48.0;

pub(crate) const NAV_LABEL: TextStyle = TextStyle::new(13.0, 500.0);

pub(crate) const NAV_GROUP_HEADING: TextStyle = TextStyle::new(12.0, 500.0);

/// t3code `SettingsSidebarNav`: `w-60` = 15rem = 240pt。
pub const SETTINGS_NAV_W: f32 = 240.0;

/// 设置页弹出菜单的 UI 状态（对齐 `rune-kit::SelectState` 的存放方式：
/// 组件自有状态由独立类型承载，实例存放在根 `AppState`，由视图纯函数读写）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum SettingsMenu {
    /// Environments 列表的 `More actions` 菜单。
    EnvironmentMore { env_id: String, anchor: String },
    /// Sharing & access 单环境区块的 `More actions for this machine` 菜单。
    /// `icon_open` 对应 `EnvironmentIconMenu` 的 `MenuSub` 展开状态。
    MachineMore { icon_open: bool },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingsNavSection {
    General,
    Appearance,
    Chat,
    Providers,
    Projects,
    Environments,
    SharingAccess,
    Voice,
    Maintenance,
    Labs,
    About,
}

impl SettingsNavSection {
    fn id(self) -> &'static str {
        match self {
            Self::General => "general",
            Self::Appearance => "appearance",
            Self::Chat => "chat",
            Self::Environments => "connections",
            Self::Providers => "providers",
            Self::Projects => "projects",
            Self::SharingAccess => "access",
            Self::Voice => "voice",
            Self::Maintenance => "maintenance",
            Self::Labs => "labs",
            Self::About => "about",
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::General => "General",
            Self::Appearance => "Appearance",
            Self::Chat => "Chat",
            Self::Environments => "Environments",
            Self::Providers => "Providers",
            Self::Projects => "Projects",
            Self::SharingAccess => "Sharing & access",
            Self::Voice => "Voice",
            Self::Maintenance => "Maintenance",
            Self::Labs => "Labs",
            Self::About => "About",
        }
    }

    fn icon(self) -> &'static rune::Icon {
        match self {
            Self::General => &icons::SETTINGS_2,
            Self::Appearance => &icons::PALETTE,
            Self::Chat => &icons::MESSAGE_SQUARE_TEXT,
            Self::Environments => &icons::SERVER,
            Self::Providers => &icons::BOT,
            Self::Projects => &icons::FOLDER_OPEN,
            Self::SharingAccess => &icons::SHIELD_CHECK,
            Self::Voice => &icons::MIC,
            Self::Maintenance => &icons::WRENCH,
            Self::Labs => &icons::FLASK_CONICAL,
            Self::About => &icons::INFO_1,
        }
    }

    fn search_terms(self) -> &'static str {
        match self {
            Self::General => "general sidebar language width show columns layout",
            Self::Appearance => {
                "appearance theme dark accent color interface typography font family size monospace prompt code terminal word wrap separate fonts smoothing grayscale panel width chat width contrast glass"
            }
            Self::Chat => chat::SEARCH_TERMS,
            Self::Environments => {
                "connections environments server url label environment id local environment local-environment restart agents remote"
            }
            Self::Providers => {
                "providers agents models codex claude cursor opencode authentication installed"
            }
            Self::Projects => "projects code checkouts importing actions name icon",
            Self::SharingAccess => {
                "sharing access clients pairing link approval preview tunnel permissions"
            }
            Self::Voice => voice::SEARCH_TERMS,
            Self::Maintenance => {
                "diagnostics maintenance status version platform protocol socket hostname cwd workspace client"
            }
            Self::Labs => "labs experimental features beta preview flask",
            Self::About => "about version compatibility runtime release",
        }
    }
}

/// 对齐 v0.1.18 `settingsSearch.ts` `ALL_SETTINGS_NAV_GROUPS`：
/// Preferences（隐藏标题）→ Agents → Code → Connections → More（隐藏标题）。
pub(crate) const NAV_GROUPS: &[(Option<&str>, &[SettingsNavSection])] = &[
    (
        None,
        &[
            SettingsNavSection::General,
            SettingsNavSection::Appearance,
            SettingsNavSection::Chat,
            SettingsNavSection::Voice,
        ],
    ),
    (Some("Agents"), &[SettingsNavSection::Providers]),
    (Some("Code"), &[SettingsNavSection::Projects]),
    (
        Some("Connections"),
        &[
            SettingsNavSection::Environments,
            SettingsNavSection::SharingAccess,
        ],
    ),
    (
        None,
        &[
            SettingsNavSection::Maintenance,
            SettingsNavSection::Labs,
            SettingsNavSection::About,
        ],
    ),
];

/// 从 config snapshot 汇总出的 server 信息，供 Environments / Diagnostics / About 展示。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ServerInfo {
    pub label: String,
    pub environment_id: String,
    pub server_version: String,
    pub platform: String,
    pub orchestration_protocol_version: Option<i64>,
    pub hostname: String,
    pub cwd: String,
    /// `resolveEnvironmentMachineKind(config)`：`settings.environmentIcon` >
    /// `environment.platform.machine` > `desktop`。
    pub machine_kind: EnvironmentKind,
    /// `environment.platform.machine`：上游 `EnvironmentIconMenu` 的 `detected` 项。
    pub detected_machine_kind: Option<EnvironmentKind>,
    /// `environment.capabilities` 中 Environments 相关能力的强类型解析。
    pub capabilities: t3_contracts::environment::ExecutionEnvironmentCapabilities,
}

#[derive(Clone, Debug)]
pub enum ConnectLaunch {
    Ticket { http_origin: String, ticket: String },
    Token { http_origin: String, token: String },
}

pub fn open(s: &mut AppState) {
    s.settings_open = true;
    s.settings_section = SettingsNavSection::General;
    s.settings_search.text.clear();
    s.local_env_confirm_open = false;
    s.background_activity_dialog_open = false;
}

pub fn close(s: &mut AppState) {
    s.settings_open = false;
    s.settings_search.text.clear();
    s.local_env_confirm_open = false;
    s.env_add_open = false;
    s.env_error.clear();
    s.env_rename_id = None;
    s.background_activity_dialog_open = false;
    s.settings_thread_details_menu_open = false;
}

pub(crate) fn section_matches(section: SettingsNavSection, query: &str) -> bool {
    if query.is_empty() {
        return true;
    }
    let haystack = format!(
        "{} {} {}",
        section.label(),
        section.id(),
        section.search_terms()
    )
    .to_lowercase();
    haystack.contains(query)
}

pub(crate) fn nav_button(
    key: String,
    section: SettingsNavSection,
    label: String,
    selected: bool,
    p: Palette,
) -> El {
    // t3code `SidebarMenuButton` `size="sm"`：h-8、rounded-md、gap-2、px-2，图标 16px。
    row()
        .key(key)
        .w_full()
        .h(32.0)
        .px(8.0)
        .gap(8.0)
        .radius(6.0)
        .items_center()
        .fill(if selected {
            p.selected
        } else {
            Color::TRANSPARENT
        })
        .hover(p.hover)
        .role("button")
        .label(label.clone())
        .on_press(move |s: &mut AppState, _: &mut Tx| {
            s.settings_section = section;
        })
        .child(icon(section.icon(), 16.0).color(p.icon_muted))
        .child(
            text(label)
                .font(theme::ui_font(NAV_LABEL, false))
                .color(if selected { p.fg } else { p.muted }),
        )
}

/// t3code `SidebarFooter` + `T3ConnectSidebarSignIn`：设置导航底部登录入口。
pub(crate) fn settings_nav_footer(p: Palette) -> El {
    row()
        .key("settings-nav-footer")
        .w_full()
        .h(40.0)
        .px(8.0)
        .gap(8.0)
        .items_center()
        .border_sides([1.0, 0.0, 0.0, 0.0], p.divider)
        .role("button")
        .label("Sign in to T3 Connect")
        .help("Sign in to T3 Connect")
        .hover(p.hover)
        .child(icon(&icons::LOG_IN, 16.0).color(p.icon_muted))
        .child(
            text("Sign in to T3 Connect")
                .font(theme::ui_font(type_::BODY, false))
                .color(p.muted),
        )
}

/// 设置页左侧导航：顶部搜索框 + 分组列表 + 底部登录入口。
pub(crate) fn settings_nav(s: &AppState, p: Palette) -> El {
    let query = s.settings_search.text.to_lowercase();
    // t3code `SettingsSidebarNav`：`SidebarGroup` → `flex flex-col gap-2`；
    // 分组之间 `gap-4`，每组标题 `text-xs font-medium text-sidebar-muted-foreground/80 px-2`，
    // 组内菜单 `gap-1`。
    let mut nav_list = col()
        .key("settings-nav-list")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(8.0)
        .px(8.0)
        .py(8.0);

    let mut search = row()
        .key("settings-search-row")
        .w_full()
        .h(32.0)
        .px(8.0)
        .gap(8.0)
        .radius(6.0)
        .items_center()
        .fill(p.selected)
        .child(icon(&icons::SEARCH, 16.0).color(p.icon_muted))
        .child(
            text_input(&s.settings_search, TextStyle::new(13.0, 500.0))
                .key("settings-search")
                .single_line()
                .grow(1.0)
                .min_w(0.0)
                .color(p.fg)
                .placeholder("Search", p.icon_muted)
                .label("Search settings")
                .on_edit(|s: &mut AppState| {
                    appearance::typography::reveal_advanced_for_search(s);
                    &mut s.settings_search
                }),
        );
    if !query.is_empty() {
        search = search.child(
            row()
                .key("settings-search-clear")
                .w(20.0)
                .h(20.0)
                .radius(4.0)
                .center()
                .hover(p.hover)
                .role("button")
                .label("Clear settings search")
                .on_press(|s: &mut AppState, _: &mut Tx| {
                    s.settings_search.text.clear();
                    s.settings_search.set_caret(0);
                })
                .child(icon(&icons::X, 12.0).color(p.muted)),
        );
    } else {
        search = search.child(
            row()
                .key("settings-search-kbd")
                .w(16.0)
                .h(18.0)
                .radius(4.0)
                .border(1.0, p.input)
                .center()
                .child(
                    text("/".to_owned())
                        .font(theme::ui_font(type_::LABEL, false))
                        .color(p.icon_muted),
                ),
        );
    }
    nav_list = nav_list.child(search);

    let mut found = 0usize;
    for (group_idx, (heading, sections)) in NAV_GROUPS.iter().enumerate() {
        let visible: Vec<SettingsNavSection> = sections
            .iter()
            .copied()
            .filter(|sec| section_matches(*sec, &query))
            .collect();
        if visible.is_empty() {
            continue;
        }
        found += visible.len();
        let mut group = col()
            .key(format!("settings-nav-group-{group_idx}"))
            .w_full()
            .gap(4.0);
        if let Some(title) = heading {
            group = group.child(
                text(*title)
                    .key(format!("settings-nav-group-{group_idx}-heading"))
                    .font(theme::ui_font(NAV_GROUP_HEADING, false))
                    .color(p.muted.alpha(0.8))
                    .px(8.0),
            );
        }
        for section in visible {
            let selected = s.settings_section == section;
            group = group.child(nav_button(
                format!("settings-nav-{}", section.id()),
                section,
                section.label().to_owned(),
                selected,
                p,
            ));
        }
        nav_list = nav_list.child(group);
    }
    if found == 0 {
        nav_list = nav_list.child(
            text("No settings found")
                .key("settings-nav-empty")
                .font(theme::ui_font(type_::BODY, false))
                .color(p.muted)
                .px(8.0)
                .py(24.0),
        );
    }
    col()
        .key("settings-nav")
        .w(SETTINGS_NAV_W)
        .h_full()
        .fill(p.nav)
        // 设置侧边栏是导航而非正文：文本不需要可选中/复制，避免点选导航时误拖出文本选区。
        .selection_enabled(false)
        .child(nav_list.scroll(rune::ScrollSpec {
            stick_bottom: false,
        }))
        .child(settings_nav_footer(p))
}

/// t3code `glassOpacity` 50..=100（默认 80 → 0.64）映射为模态遮罩不透明度。
pub(crate) fn glass_scrim_alpha(opacity: u8) -> f32 {
    (opacity.clamp(theme::MIN_GLASS_OPACITY, theme::MAX_GLASS_OPACITY) as f32 / 80.0) * 0.64
}

/// t3code `_chat.settings.tsx` 的 48px header：左侧 `SettingsBreadcrumb`，右侧关闭按钮。
pub(crate) fn settings_header(s: &AppState, p: Palette) -> El {
    row()
        .key("settings-header")
        .w_full()
        .h(SETTINGS_HEADER_H)
        .px(20.0)
        .pr(8.0)
        .gap(12.0)
        .items_center()
        .border_sides([0.0, 0.0, 1.0, 0.0], p.divider)
        .child(
            text("Settings")
                .font(theme::ui_font(type_::BODY, false))
                .color(p.muted)
                .selectable(true)
                .selection_color(selection_color(p)),
        )
        .child(
            text("/")
                .font(theme::ui_font(type_::BODY, false))
                .color(p.icon_muted)
                .selectable(true)
                .selection_color(selection_color(p)),
        )
        .child(
            text(s.settings_section.label().to_owned())
                .font(theme::ui_font(type_::BODY, false))
                .color(p.fg)
                .selectable(true)
                .selection_color(selection_color(p)),
        )
        .child(el().grow(1.0))
        .child(
            row()
                .key("settings-close")
                .w(28.0)
                .h(28.0)
                .radius(6.0)
                .center()
                .hover(p.hover)
                .role("button")
                .label("关闭设置")
                .on_press(|s: &mut AppState, _: &mut Tx| close(s))
                .child(icon(&icons::X, 16.0).color(p.muted)),
        )
}

/// 通过 `server.updateSettings` 发送 settings patch / provider mutation；未连接时仅更新本地状态并提示。
pub(crate) fn send_settings_update(s: &mut AppState, payload: serde_json::Value, status: String) {
    if let Some(handle) = &s.handle {
        handle.request_unary(t3_client::commands::UPDATE_SETTINGS, payload);
        s.status = status;
    } else {
        s.status = "未连接 server，无法保存设置".into();
    }
}

/// 对齐上游 `SettingsScopeSentence` 的「Applying settings for … across …」句子。
/// 所有非 device-only 设置页共用这一个构造器；项目轴复用侧边栏唯一 `projects_menu`。
fn settings_scope_sentence(s: &AppState, p: Palette) -> El {
    let project = s
        .projects
        .iter()
        .find(|p| s.project_scope.as_deref() == Some(p.id.as_str()))
        .map(|p| p.title.as_str())
        .unwrap_or("All projects");
    let environment = if s.server_info.label.trim().is_empty() {
        "All environments"
    } else {
        s.server_info.label.as_str()
    };
    row()
        .key("settings-scope-sentence")
        .w_full()
        .gap(6.0)
        .items_center()
        .child(
            text("Applying settings for")
                .font(theme::ui_font(type_::BODY, false))
                .color(p.muted)
                .selectable(true)
                .selection_color(selection_color(p)),
        )
        .child(
            row()
                .key("settings-scope-project")
                .gap(6.0)
                .px(8.0)
                .py(4.0)
                .radius(6.0)
                .border(1.0, p.input)
                .hover(p.hover)
                .role("button")
                .label("Project scope")
                .on_press(|s: &mut AppState, _: &mut Tx| {
                    s.projects_menu_open = true;
                    s.projects_menu_anchor = "settings-scope-project";
                })
                .child(
                    text(project.to_owned())
                        .font(theme::ui_font(type_::BODY, false))
                        .color(p.fg),
                )
                .child(icon(&icons::CHEVRON_DOWN_1, 14.0).color(p.icon_muted)),
        )
        .child(
            text("across")
                .font(theme::ui_font(type_::BODY, false))
                .color(p.muted)
                .selectable(true)
                .selection_color(selection_color(p)),
        )
        .child(
            text(environment.to_owned())
                .font(theme::ui_font(type_::BODY, false))
                .color(p.fg)
                .selectable(true)
                .selection_color(selection_color(p)),
        )
}

/// 对齐上游 `SETTINGS_DEVICE_ONLY_PATHS`：这些页面不显示 scope 选择器。
fn shows_settings_scope(section: SettingsNavSection) -> bool {
    matches!(
        section,
        SettingsNavSection::Providers
            | SettingsNavSection::Projects
            | SettingsNavSection::Maintenance
            | SettingsNavSection::Labs
    )
}

pub(crate) fn settings_content(s: &AppState, theme: &theme::Theme, overlays: &mut Vec<El>) -> El {
    let p = theme.palette;
    let mut body = col()
        .key("settings-content")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(32.0)
        .py(24.0);
    if shows_settings_scope(s.settings_section) {
        body = body.child(settings_page_container(
            "settings-scope-wrap",
            settings_scope_sentence(s, p),
        ));
    }
    match s.settings_section {
        SettingsNavSection::General => {
            body = body.child(general::view(s, p));
        }
        SettingsNavSection::Appearance => {
            body = body.child(appearance::view(s, p, theme.appearance, overlays));
        }
        SettingsNavSection::Chat => {
            body = body.child(chat::view(s, p));
        }
        SettingsNavSection::Voice => {
            body = body.child(voice::view(s, p));
        }
        SettingsNavSection::Environments => {
            body = body.child(environments::view(s, p, overlays));
        }
        SettingsNavSection::Providers => {
            body = body.child(providers::view(s, p, overlays));
        }
        SettingsNavSection::Projects => {
            body = body.child(projects::view(s, p));
        }
        SettingsNavSection::SharingAccess => {
            body = body.child(sharing_access::view(s, p, overlays));
        }
        SettingsNavSection::Maintenance => {
            body = body.child(maintenance::view(s, p, overlays));
        }
        SettingsNavSection::Labs => {
            body = body.child(settings_page_container(
                "labs-page",
                col().key("labs-page").w(SETTINGS_PAGE_W).gap(32.0).child(
                    SettingsSection::new("labs-section", "Labs")
                        .rows(vec![
                            setting_row(
                                "Experimental features",
                                "对齐 t3code /settings/labs：实验性能力开关在此集中展示。",
                                "Off",
                                p,
                            ),
                            setting_row(
                                "Projects menu",
                                "侧边栏 Projects 弹出菜单（多选范围与项目图标）。",
                                "Enabled",
                                p,
                            ),
                            setting_row(
                                "Native modal blur",
                                "AppRouteModal 遮罩模糊，对齐 dialog-backdrop 的 blur(4px)。",
                                "Enabled",
                                p,
                            ),
                        ])
                        .build(&crate::theme::kit(&p)),
                ),
            ));
        }
        SettingsNavSection::About => {
            body = body.child(settings_page_container(
                "about-page",
                col().key("about-page").w(SETTINGS_PAGE_W).gap(32.0).child(
                    SettingsSection::new("about-section", "About")
                        .rows(vec![
                            setting_row(
                                "aa-t3code",
                                "直连 t3code server 的 Rune 原生 GUI 客户端。",
                                "0.1.0",
                                p,
                            ),
                            setting_row(
                                "Compatibility target",
                                "导航分组、侧边栏宽度约束与样式对齐的目标版本。",
                                "t3code v0.1.18",
                                p,
                            ),
                        ])
                        .build(&crate::theme::kit(&p)),
                ),
            ));
        }
    }
    body.scroll(rune::ScrollSpec {
        stick_bottom: false,
    })
}

/// 设置模态对话框（对齐 t3code v0.1.18 `AppRouteModal`）：
/// 遮罩 + 居中大面板（1200×760 窗口下 1120×680、40pt 外边距），
/// 面板内为 240pt 导航 + 1px 分割线 + 右侧内容；会话主区域仍在背景中。
pub fn build_dialog(s: &AppState, theme: &theme::Theme, layer: &mut Vec<El>) {
    let p = theme.palette;
    let mut page_overlays: Vec<El> = Vec::new();
    let surface = row()
        .key("settings-view")
        .w_full()
        .h_full()
        .fill(p.bg)
        .child(settings_nav(s, p))
        .child(el().key("settings-divider").w(1.0).h_full().fill(p.divider))
        .child(
            col()
                .key("settings-content-area")
                .grow(1.0)
                .min_w(0.0)
                .h_full()
                .child(settings_header(s, p))
                .child(settings_content(s, theme, &mut page_overlays)),
        );
    let panel = col()
        .key("settings-panel")
        // 模态打开时焦点落在面板本身而不是搜索框：否则焦点中的 TextEdit 会
        // 阻止同一模态内静态文本的双击/划词选择（Rune 的 modal focus + selection 交互）。
        .autofocus()
        .w(1120.0)
        .h(680.0)
        .radius(16.0)
        // `AppRouteModal`：`sm:rounded-2xl sm:border sm:shadow-2xl/40`。
        // 暗色 `--border: rgb(255 255 255 / 8%)` 叠在 `#0a0a0a` 上约 `#1b1b1b`；
        // `shadow-2xl/40` ≈ `0 25px 50px -12px rgb(0 0 0 / 0.4)`。
        // `border_layout()` 让边框像 CSS border-box 一样占据内容区 1px，避免铺满的
        // 子元素把边框盖住（此前 `surface` 的 `w_full/h_full` 正好遮住了整圈边框）。
        .border_layout()
        .border(1.0, p.border)
        .clip_rounded(16.0)
        .shadow(25.0, 50.0, color("#000000").alpha(0.4))
        .fill(p.bg)
        .child(surface);
    // `rune_kit::Dialog` 的默认 scrim 是 `.fill(k.c.scrim)`，没有 backdrop_blur；
    // 这里改用 `headless::Dialog` 的自定义 scrim 对齐 t3code `dialog-backdrop`：
    // `color-mix(in srgb, var(--background) 64%, transparent)` + `backdrop-filter: blur(4px)`。
    let scrim = el()
        .key("settings-dialog-scrim")
        .fill(p.bg.alpha(glass_scrim_alpha(s.glass_opacity)))
        .backdrop_blur(4.0);
    headless::Dialog::new("settings-dialog")
        .open(s.settings_open)
        .modal(true)
        .click_outside(true)
        .label("Settings")
        .scrim(scrim)
        .layer_box(col().padding(40.0).center())
        .content(panel)
        .content_key("settings-panel")
        .on_close(|s: &mut AppState| close(s))
        .build(layer);
    env_more_menu(s, p, layer);
    display_select_menu(s, p, layer);
    chat::chat_select_menu(s, p, layer);
    voice::voice_select_menu(s, p, layer);
    if s.settings_thread_details_menu_open {
        use rune::{Align, Side, Tx};
        use rune_kit::PopupList;
        let mut items = crate::chat::thread_details::items_menu_rows(s, theme);
        // 上游 `ThreadDetailsItemsRow` 的菜单不含标题行，直接是 16 个勾选行 + 重置。
        items.remove(0);
        PopupList::<AppState>::new(
            "settings-thread-details-items-menu",
            "appearance-thread-details-items-trigger",
        )
        .anchored(
            "appearance-thread-details-items-trigger",
            Side::Bottom,
            Align::End,
            4.0,
        )
        .width(320.0)
        .max_height(440.0)
        .padding(10.0)
        .open(true)
        .label("Show in thread details")
        .items(items)
        .on_choose(|s: &mut AppState, id: &str, _: &mut Tx| {
            crate::chat::thread_details::choose_items_action(s, id);
        })
        .on_close(|s: &mut AppState| {
            s.settings_thread_details_menu_open = false;
        })
        .build(
            &crate::chat::thread_details::details_kit(theme),
            &mut page_overlays,
        );
    }
    layer.extend(page_overlays);
    local_env_confirm_dialog(s, p, layer);
    env_dialogs(s, p, layer);
    maintenance::background_activity::dialog(s, p, layer);
}

/// 初始设置状态（供 `base_state` 构造）。
pub fn default_state() -> (bool, SettingsNavSection, TextEdit, ServerInfo) {
    (
        false,
        SettingsNavSection::General,
        TextEdit::default(),
        ServerInfo::default(),
    )
}

pub fn apply_config(s: &mut AppState, config: &ServerConfig) {
    let env = &config.environment;
    s.server_info = ServerInfo {
        label: env.label.clone(),
        environment_id: env.environment_id.clone(),
        server_version: env.server_version.clone(),
        platform: env
            .platform
            .as_str()
            .map(str::to_owned)
            .unwrap_or_else(|| env.platform.to_string()),
        orchestration_protocol_version: env.orchestration_protocol_version,
        hostname: config.hostname.clone().unwrap_or_default(),
        cwd: config.cwd.clone(),
        machine_kind: resolve_environment_machine_kind(&env.platform, config.settings.as_ref()),
        detected_machine_kind: parse_machine_kind(env.platform.get("machine")),
        capabilities: t3_contracts::environment::ExecutionEnvironmentCapabilities::from_config(
            config,
        ),
    };
    s.provider_snapshot = t3_contracts::provider::ProviderSnapshot::from_config(config);
    s.server_settings = t3_contracts::server_settings::ServerSettingsSnapshot::from_config(config);
    if let Some(selected) = &s.selected_provider_instance
        && !s.provider_snapshot.instances.contains_key(selected)
        && !s
            .provider_snapshot
            .providers
            .iter()
            .any(|provider| &provider.instance_id == selected)
    {
        s.selected_provider_instance = None;
    }
}

/// `packages/contracts/src/environment.ts:38 ENVIRONMENT_MACHINE_KINDS`。
pub(crate) fn parse_machine_kind(value: Option<&serde_json::Value>) -> Option<EnvironmentKind> {
    match value.and_then(|v| v.as_str()) {
        Some("server") => Some(EnvironmentKind::Server),
        Some("cloud") => Some(EnvironmentKind::Cloud),
        Some("linux") => Some(EnvironmentKind::Linux),
        Some("desktop") => Some(EnvironmentKind::Desktop),
        Some("laptop") => Some(EnvironmentKind::Laptop),
        Some("mac-mini") => Some(EnvironmentKind::MacMini),
        Some("mac-studio") => Some(EnvironmentKind::MacStudio),
        _ => None,
    }
}

/// `packages/contracts/src/server.ts:1324 resolveEnvironmentMachineKind`。
pub(crate) fn resolve_environment_machine_kind(
    platform: &serde_json::Value,
    settings: Option<&serde_json::Value>,
) -> EnvironmentKind {
    parse_machine_kind(settings.and_then(|s| s.get("environmentIcon")))
        .or_else(|| parse_machine_kind(platform.get("machine")))
        .unwrap_or(EnvironmentKind::Server)
}

pub(crate) fn info_label(s: &AppState) -> String {
    if s.server_info.label.is_empty() {
        "This machine".to_owned()
    } else {
        s.server_info.label.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::environments::map::{MapRouteState, map_route_color, map_route_stroke};
    use super::environments::{local_env_confirm_copy, local_env_description};
    use super::*;

    #[test]
    fn settings_nav_matches_t3code_v0_1_18_groups() {
        assert_eq!(NAV_GROUPS.len(), 5);
        assert_eq!(NAV_GROUPS[0].0, None);
        assert_eq!(
            NAV_GROUPS[0].1,
            &[
                SettingsNavSection::General,
                SettingsNavSection::Appearance,
                SettingsNavSection::Chat,
                SettingsNavSection::Voice
            ]
        );
        assert_eq!(SettingsNavSection::Voice.id(), "voice");
        assert_eq!(SettingsNavSection::Voice.label(), "Voice");
        assert_eq!(SettingsNavSection::Voice.icon().name, "mic");
        assert!(section_matches(SettingsNavSection::Voice, "transcription"));
        assert_eq!(SettingsNavSection::Chat.id(), "chat");
        assert_eq!(SettingsNavSection::Chat.label(), "Chat");
        assert_eq!(SettingsNavSection::Chat.icon().name, "message-square-text");
        assert!(section_matches(SettingsNavSection::Chat, "tool calls"));
        assert_eq!(NAV_GROUPS[1].0, Some("Agents"));
        assert_eq!(NAV_GROUPS[1].1, &[SettingsNavSection::Providers]);
        assert_eq!(NAV_GROUPS[2].0, Some("Code"));
        assert_eq!(NAV_GROUPS[2].1, &[SettingsNavSection::Projects]);
        assert_eq!(NAV_GROUPS[3].0, Some("Connections"));
        assert_eq!(
            NAV_GROUPS[3].1,
            &[
                SettingsNavSection::Environments,
                SettingsNavSection::SharingAccess
            ]
        );
        assert_eq!(NAV_GROUPS[4].0, None);
        assert_eq!(
            NAV_GROUPS[4].1,
            &[
                SettingsNavSection::Maintenance,
                SettingsNavSection::Labs,
                SettingsNavSection::About
            ]
        );
        assert_eq!(SettingsNavSection::General.icon().name, "settings-2");
        assert_eq!(
            SettingsNavSection::SharingAccess.icon().name,
            "shield-check"
        );
        assert_eq!(SettingsNavSection::Environments.id(), "connections");
        assert_eq!(SettingsNavSection::Providers.id(), "providers");
        assert_eq!(SettingsNavSection::Providers.label(), "Providers");
        assert_eq!(SettingsNavSection::Projects.id(), "projects");
        assert_eq!(SettingsNavSection::Projects.label(), "Projects");
        assert_eq!(SettingsNavSection::Projects.icon().name, "folder-open");
        assert_eq!(SettingsNavSection::SharingAccess.id(), "access");
        assert_eq!(
            SettingsNavSection::SharingAccess.label(),
            "Sharing & access"
        );
    }

    #[test]
    fn resolve_environment_machine_kind_matches_upstream_precedence() {
        let platform = serde_json::json!({ "machine": "laptop" });
        assert_eq!(
            resolve_environment_machine_kind(&platform, None),
            EnvironmentKind::Laptop
        );
        assert_eq!(
            resolve_environment_machine_kind(
                &platform,
                Some(&serde_json::json!({ "environmentIcon": "cloud" }))
            ),
            EnvironmentKind::Cloud
        );
        assert_eq!(
            resolve_environment_machine_kind(&serde_json::json!({}), None),
            EnvironmentKind::Server
        );
        assert_eq!(EnvironmentKind::Client.icon().name, "app-window");
        assert_eq!(
            EnvironmentKind::ALL
                .iter()
                .map(|kind| kind.as_setting_str())
                .collect::<Vec<_>>(),
            vec![
                Some("server"),
                Some("cloud"),
                Some("linux"),
                Some("desktop"),
                Some("laptop"),
                Some("mac-mini"),
                Some("mac-studio"),
            ]
        );
        assert_eq!(
            EnvironmentKind::ALL
                .iter()
                .map(|kind| kind.icon().name)
                .collect::<Vec<_>>(),
            vec![
                "server",
                "cloud",
                "linux_tux",
                "monitor",
                "laptop",
                "machine_mac_mini",
                "machine_mac_studio",
            ]
        );
        assert_eq!(
            parse_machine_kind(Some(&serde_json::json!("linux"))),
            Some(EnvironmentKind::Linux)
        );
        assert_eq!(
            parse_machine_kind(Some(&serde_json::json!("unknown"))),
            None
        );
    }

    #[test]
    fn apply_config_parses_environment_capabilities() {
        let config: t3_contracts::ServerConfig = serde_json::from_value(serde_json::json!({
            "cwd": "/repo",
            "environment": {
                "environmentId": "env-1",
                "label": "Local",
                "serverVersion": "0.1.18",
                "platform": { "os": "linux", "arch": "x64" },
                "capabilities": {
                    "environmentName": true,
                    "environmentIcon": true,
                    "serverSelfUpdate": "respawn",
                    "peerLinks": true,
                    "connectionProbe": true
                }
            }
        }))
        .unwrap();
        let capabilities =
            t3_contracts::environment::ExecutionEnvironmentCapabilities::from_config(&config);
        assert!(capabilities.environment_name);
        assert!(capabilities.environment_icon);
        assert_eq!(
            capabilities.server_self_update,
            Some(t3_contracts::environment::ServerSelfUpdateCapability::Respawn)
        );
        assert!(capabilities.peer_links);
        assert!(capabilities.connection_probe);
        assert!(!capabilities.local_server_stop);
    }

    #[test]
    fn local_env_copy_matches_t3code_v0_1_18() {
        assert_eq!(
            local_env_description(true),
            "Run agents on this computer. Turn off to use T3 Code only with remote environments."
        );
        assert_eq!(
            local_env_description(false),
            "Turned off. Agents only run in remote environments."
        );
        assert_eq!(
            local_env_confirm_copy(true),
            (
                "Turn off local environment?",
                "T3 Code will restart without running a server on this computer. Any agents and terminals running here will stop, and other devices will no longer be able to connect to this computer. Your projects, history, and remote environments are unaffected.",
                "Restart and turn off"
            )
        );
        assert_eq!(
            local_env_confirm_copy(false),
            (
                "Turn on local environment?",
                "T3 Code will restart and start running a server on this computer again.",
                "Restart and turn on"
            )
        );
    }

    #[test]
    fn map_route_in_use_wire_matches_route_styles_success() {
        let palette = theme::Theme::from_prefs(
            theme::ThemeId::T3Code,
            theme::AppearanceMode::Dark,
            100,
            true,
        )
        .palette;
        let wire = map_route_color(MapRouteState::InUse, palette);
        let (width, dash) = map_route_stroke(MapRouteState::InUse);
        assert_eq!(wire.hex(), "#10b981ff");
        assert!((width - 1.75).abs() < f32::EPSILON);
        assert!(dash.is_empty());
        let idle = map_route_color(MapRouteState::Offline, palette);
        let (idle_width, idle_dash) = map_route_stroke(MapRouteState::Offline);
        assert!(idle.a < 1.0);
        assert!(idle_width < width);
        assert_eq!(idle_dash, &[4.0, 4.0]);
    }
}
