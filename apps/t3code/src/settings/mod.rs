//! Settings 模态：分组导航、页面分发、弹层与对话框。
//!
//! 子模块按功能拆分：`general` / `appearance` / `environments`（列表与添加表单）/
//! `environments_map`（FleetCanvas 地图）/ `sharing`；共享类型与模态壳留在本模块。

mod appearance;
mod environments_map;
mod environments_page;
mod general;
mod sharing;

pub(crate) use self::environments_page::EnvironmentKind;

use self::appearance::appearance_page;
use self::environments_page::{env_more_menu, environments_page, local_env_confirm_copy};
use self::general::{display_select_menu, general_page};
use self::sharing::sharing_access_page;

use rune::tok::type_;
use rune::{Color, El, TextEdit, TextStyle, Tx, col, el, icon, row, text, text_input};
use rune_kit::headless;

use aa_ui_rune::icons;
use t3_ui::settings::{selection_color, setting_row, settings_page_container, settings_section};
use t3_ui::theme::color;
use t3_ui::theme::{self, Palette};

use crate::app::{AppState, persist_ui};
use t3_contracts::ServerConfig;

/// t3code `WorkspacePageContainer` (`width="readable"` = `max-w-4xl` = 896pt,
/// `px-5 sm:px-6` = 24pt)：内容区 879pt 下页面宽 831pt，居中留白各 24pt。
pub(crate) const SETTINGS_PAGE_W: f32 = 831.0;

/// 设置内容区头部 `header h-12 border-b ps-5 pe-2` = 48pt。
pub(crate) const SETTINGS_HEADER_H: f32 = 48.0;

pub(crate) const NAV_LABEL: TextStyle = TextStyle::new(13.0, 500.0);

pub(crate) const NAV_GROUP_HEADING: TextStyle = TextStyle::new(12.0, 500.0);

/// t3code `SUPPORTED_LOCALES` (`apps/web/gt.config.json`) 的原生名称。
pub(crate) const LANGUAGE_OPTIONS: &[(&str, &str)] = &[
    ("system", "System default"),
    ("en", "English"),
    ("de", "Deutsch"),
    ("es", "Español"),
    ("fr", "Français"),
    ("ja", "日本語"),
    ("ko", "한국어"),
    ("pl", "Polski"),
    ("pt-BR", "Português (Brasil)"),
    ("ru", "Русский"),
    ("sv", "Svenska"),
    ("zh", "中文"),
];

pub(crate) const TIME_FORMAT_OPTIONS: &[(&str, &str)] = &[
    ("locale", "System default"),
    ("12-hour", "12-hour"),
    ("24-hour", "24-hour"),
];

/// t3code `SettingsSidebarNav`: `w-60` = 15rem = 240pt。
pub const SETTINGS_NAV_W: f32 = 240.0;

/// t3code `ConnectionsSettings` 的 `pickedEnvironmentsView`（`"map"` / `"list"`）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum EnvironmentsView {
    #[default]
    Map,
    List,
}

impl EnvironmentsView {
    pub fn from_pref(value: &str) -> Self {
        match value {
            "list" => Self::List,
            _ => Self::Map,
        }
    }

    pub fn as_pref(self) -> &'static str {
        match self {
            Self::Map => "map",
            Self::List => "list",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingsSection {
    General,
    Appearance,
    Environments,
    SharingAccess,
    Maintenance,
    Labs,
    About,
}

impl SettingsSection {
    fn id(self) -> &'static str {
        match self {
            Self::General => "general",
            Self::Appearance => "appearance",
            Self::Environments => "connections",
            Self::SharingAccess => "access",
            Self::Maintenance => "maintenance",
            Self::Labs => "labs",
            Self::About => "about",
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::General => "General",
            Self::Appearance => "Appearance",
            Self::Environments => "Environments",
            Self::SharingAccess => "Sharing & access",
            Self::Maintenance => "Maintenance",
            Self::Labs => "Labs",
            Self::About => "About",
        }
    }

    fn icon(self) -> &'static rune::Icon {
        match self {
            Self::General => &icons::SETTINGS_2,
            Self::Appearance => &icons::PALETTE,
            Self::Environments => &icons::SERVER,
            Self::SharingAccess => &icons::SHIELD_CHECK,
            Self::Maintenance => &icons::WRENCH,
            Self::Labs => &icons::FLASK_CONICAL,
            Self::About => &icons::INFO,
        }
    }

    fn search_terms(self) -> &'static str {
        match self {
            Self::General => "general sidebar language width show columns layout",
            Self::Appearance => "appearance theme dark accent color interface",
            Self::Environments => {
                "connections environments server url label environment id local environment local-environment restart agents remote"
            }
            Self::SharingAccess => {
                "sharing access clients pairing link approval preview tunnel permissions"
            }
            Self::Maintenance => {
                "diagnostics maintenance status version platform protocol socket hostname cwd workspace client"
            }
            Self::Labs => "labs experimental features beta preview flask",
            Self::About => "about version compatibility runtime release",
        }
    }
}

/// 对齐 v0.1.18 `settingsSearch.ts` `ALL_SETTINGS_NAV_GROUPS`：
/// Preferences（隐藏标题）→ Connections → More（隐藏标题）。
pub(crate) const NAV_GROUPS: &[(Option<&str>, &[SettingsSection])] = &[
    (
        None,
        &[SettingsSection::General, SettingsSection::Appearance],
    ),
    (
        Some("Connections"),
        &[
            SettingsSection::Environments,
            SettingsSection::SharingAccess,
        ],
    ),
    (
        None,
        &[
            SettingsSection::Maintenance,
            SettingsSection::Labs,
            SettingsSection::About,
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
}

#[derive(Clone, Debug)]
pub enum ConnectLaunch {
    Ticket { http_origin: String, ticket: String },
    Token { http_origin: String, token: String },
}

pub fn open(s: &mut AppState) {
    s.settings_open = true;
    s.settings_section = SettingsSection::General;
    s.settings_search.text.clear();
    s.local_env_confirm_open = false;
}

pub fn close(s: &mut AppState) {
    s.settings_open = false;
    s.settings_search.text.clear();
    s.local_env_confirm_open = false;
}

pub(crate) fn section_matches(section: SettingsSection, query: &str) -> bool {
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
    section: SettingsSection,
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
                .color(if selected { p.fg } else { p.muted })
                .selectable(true)
                .selection_color(selection_color(p)),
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
                .color(p.muted)
                .selectable(true)
                .selection_color(selection_color(p)),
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
                .on_edit(|s: &mut AppState| &mut s.settings_search),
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
                .border(1.0, p.control_border)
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
        let visible: Vec<SettingsSection> = sections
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
                    .px(8.0)
                    .selectable(true)
                    .selection_color(selection_color(p)),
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
                .py(24.0)
                .selectable(true)
                .selection_color(selection_color(p)),
        );
    }
    col()
        .key("settings-nav")
        .w(SETTINGS_NAV_W)
        .h_full()
        .fill(p.nav)
        .child(nav_list.scroll(rune::ScrollSpec {
            stick_bottom: false,
        }))
        .child(settings_nav_footer(p))
}

/// t3code `SelectTrigger`（`ui/select.tsx:47`，`w-full sm:w-40` = 160pt，
/// `min-h-7 rounded-lg border border-input bg-background` + `ChevronDownIcon`）。
pub(crate) fn select_trigger(
    key: &'static str,
    label: &'static str,
    value: &str,
    open: bool,
    p: Palette,
) -> El {
    row()
        .key(key)
        .w(160.0)
        .h(28.0)
        .px(10.0)
        .gap(8.0)
        .radius(8.0)
        .center_y()
        .fill(p.input.alpha(0.32))
        .border(1.0, p.input)
        .hover(p.hover)
        .role("button")
        .label(label)
        .on_press(move |s: &mut AppState, _: &mut Tx| {
            s.display_select_open = if s.display_select_open == Some(key) {
                None
            } else {
                Some(key)
            };
        })
        .child(
            text(value.to_owned())
                .font(theme::ui_font(type_::LABEL, false))
                .color(p.fg)
                .selectable(true)
                .selection_color(selection_color(p)),
        )
        .child(el().grow(1.0))
        .child(
            icon(&icons::CHEVRON_DOWN, 14.0)
                .color(p.icon_muted)
                .rotate(if open { std::f32::consts::PI } else { 0.0 }),
        )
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

pub(crate) fn settings_content(s: &AppState, p: Palette) -> El {
    let info = &s.server_info;
    let mut body = col()
        .key("settings-content")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(32.0)
        .py(24.0);
    match s.settings_section {
        SettingsSection::General => {
            body = body.child(general_page(s, p));
        }
        SettingsSection::Appearance => {
            body = body.child(appearance_page(s, p));
        }
        SettingsSection::Environments => {
            body = body.child(environments_page(s, p));
        }
        SettingsSection::SharingAccess => {
            body = body.child(sharing_access_page(s, p));
        }
        SettingsSection::Maintenance => {
            body = body.child(settings_page_container(
                "maintenance-page",
                col()
                    .key("maintenance-page")
                    .w(SETTINGS_PAGE_W)
                    .gap(32.0)
                    .child(settings_section(
                        "maintenance-section",
                        "Diagnostics",
                        None,
                        vec![
                            setting_row(
                                "Connection status",
                                &s.status,
                                if s.rx.is_some() {
                                    "Connected"
                                } else {
                                    "Disconnected"
                                },
                                p,
                            ),
                            setting_row(
                                "Server version",
                                "来自 config snapshot。",
                                &info.server_version,
                                p,
                            ),
                            setting_row(
                                "Platform / protocol",
                                "运行平台与 orchestration protocol 版本。",
                                &format!(
                                    "{} · v{}",
                                    info.platform,
                                    info.orchestration_protocol_version.unwrap_or(0)
                                ),
                                p,
                            ),
                            setting_row("Host / cwd", &info.cwd, &info.hostname, p),
                        ],
                        p,
                    )),
            ));
        }
        SettingsSection::Labs => {
            body = body.child(settings_page_container(
                "labs-page",
                col()
                    .key("labs-page")
                    .w(SETTINGS_PAGE_W)
                    .gap(32.0)
                    .child(settings_section(
                        "labs-section",
                        "Labs",
                        None,
                        vec![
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
                        ],
                        p,
                    )),
            ));
        }
        SettingsSection::About => {
            body = body.child(settings_page_container(
                "about-page",
                col()
                    .key("about-page")
                    .w(SETTINGS_PAGE_W)
                    .gap(32.0)
                    .child(settings_section(
                        "about-section",
                        "About",
                        None,
                        vec![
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
                        ],
                        p,
                    )),
            ));
        }
    }
    body.scroll(rune::ScrollSpec {
        stick_bottom: false,
    })
}

/// t3code `LocalEnvironmentSetting` 的确认弹窗（`AlertDialog`）：
/// 标题/描述按当前开关状态切换，底部 Cancel + `Restart and turn off/on`。
/// 确认后更新本机偏好并持久化（headless 不落盘）；当前原生客户端没有 Electron 的
/// 本地 server 重启流程，因此只切换并保存本地环境开关状态。
pub(crate) fn local_env_confirm_dialog(s: &AppState, layer: &mut Vec<El>) {
    if !s.settings_open || !s.local_env_confirm_open {
        return;
    }
    let p = s.theme().palette;
    let enabled = s.local_environment_enabled;
    let (title, description, confirm_label) = local_env_confirm_copy(enabled);

    let header = col()
        .key("local-env-confirm-header")
        .w_full()
        .px(24.0)
        .py(24.0)
        .gap(8.0)
        .child(
            text(title.to_owned())
                .key("local-env-confirm-title")
                .font(theme::ui_font(TextStyle::new(20.0, 600.0), false))
                .color(p.fg)
                .wrap()
                .selectable(true)
                .selection_color(selection_color(p)),
        )
        .child(
            text(description.to_owned())
                .key("local-env-confirm-description")
                .font(theme::ui_font(TextStyle::new(14.0, 400.0), false))
                .color(p.muted)
                .wrap()
                .selectable(true)
                .selection_color(selection_color(p)),
        );

    let cancel = row()
        .key("local-env-confirm-cancel")
        .h(32.0)
        .px(12.0)
        .radius(8.0)
        .center()
        .border(1.0, p.control_border)
        .fill(p.selected)
        .hover(p.hover)
        .role("button")
        .label("Cancel")
        .on_press(|s: &mut AppState, _: &mut Tx| {
            s.local_env_confirm_open = false;
        })
        .child(
            text("Cancel")
                .font(theme::ui_font(TextStyle::new(14.0, 500.0), false))
                .color(p.fg)
                .selectable(true)
                .selection_color(selection_color(p)),
        );

    let confirm = row()
        .key("local-env-confirm-submit")
        .h(32.0)
        .px(12.0)
        .radius(8.0)
        .center()
        .border(1.0, if enabled { p.destructive } else { p.accent })
        .fill(if enabled { p.destructive } else { p.accent })
        .hover(if enabled { p.destructive } else { p.action })
        .role("button")
        .label(confirm_label)
        .on_press(|s: &mut AppState, _: &mut Tx| {
            s.local_environment_enabled = !s.local_environment_enabled;
            s.local_env_confirm_open = false;
            persist_ui(s);
        })
        .child(
            text(confirm_label.to_owned())
                .font(theme::ui_font(TextStyle::new(14.0, 500.0), false))
                .color(p.action_fg)
                .selectable(true)
                .selection_color(selection_color(p)),
        );

    let footer = row()
        .key("local-env-confirm-footer")
        .w_full()
        .justify_end()
        .gap(8.0)
        .px(24.0)
        .py(16.0)
        .border_sides([1.0, 0.0, 0.0, 0.0], p.border)
        .fill(p.selected)
        .child(cancel)
        .child(confirm);

    let panel = col()
        .key("local-env-confirm-panel")
        .w(512.0)
        .radius(16.0)
        .border_layout()
        .border(1.0, p.border)
        .clip_rounded(16.0)
        .shadow(24.0, 72.0, color("#000000").alpha(0.9))
        .fill(p.bg)
        .child(header)
        .child(footer);

    let scrim = el()
        .fill(p.bg.alpha(glass_scrim_alpha(s.glass_opacity)))
        .backdrop_blur(4.0);
    headless::AlertDialog::new("local-env-confirm")
        .open(true)
        .label(title)
        .description(description)
        .scrim(scrim)
        .layer_box(col().padding(16.0).center())
        .content(panel)
        .on_close(|s: &mut AppState| {
            s.local_env_confirm_open = false;
        })
        .build(layer);
}

/// 设置模态对话框（对齐 t3code v0.1.18 `AppRouteModal`）：
/// 遮罩 + 居中大面板（1200×760 窗口下 1120×680、40pt 外边距），
/// 面板内为 240pt 导航 + 1px 分割线 + 右侧内容；会话主区域仍在背景中。
pub fn build_dialog(s: &AppState, layer: &mut Vec<El>) {
    let p = s.theme().palette;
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
                .child(settings_content(s, p)),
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
    env_more_menu(s, layer);
    display_select_menu(s, layer);
    local_env_confirm_dialog(s, layer);
}

/// 初始设置状态（供 `base_state` 构造）。
pub fn default_state() -> (bool, SettingsSection, TextEdit, ServerInfo) {
    (
        false,
        SettingsSection::General,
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
    };
}

/// `packages/contracts/src/server.ts:1324 resolveEnvironmentMachineKind`。
pub(crate) fn resolve_environment_machine_kind(
    platform: &serde_json::Value,
    settings: Option<&serde_json::Value>,
) -> EnvironmentKind {
    let from = |value: Option<&serde_json::Value>| match value.and_then(|v| v.as_str()) {
        Some("laptop") => Some(EnvironmentKind::Laptop),
        Some("desktop") => Some(EnvironmentKind::Desktop),
        Some("server") => Some(EnvironmentKind::Server),
        Some("cloud") => Some(EnvironmentKind::Cloud),
        _ => None,
    };
    from(settings.and_then(|s| s.get("environmentIcon")))
        .or_else(|| from(platform.get("machine")))
        .unwrap_or(EnvironmentKind::Desktop)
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
    use super::environments_map::map_route_wire;
    use super::environments_page::local_env_description;
    use super::*;

    #[test]
    fn settings_nav_matches_t3code_v0_1_18_groups() {
        assert_eq!(NAV_GROUPS.len(), 3);
        assert_eq!(NAV_GROUPS[0].0, None);
        assert_eq!(NAV_GROUPS[1].0, Some("Connections"));
        assert_eq!(
            NAV_GROUPS[1].1,
            &[
                SettingsSection::Environments,
                SettingsSection::SharingAccess
            ]
        );
        assert_eq!(NAV_GROUPS[2].0, None);
        assert_eq!(
            NAV_GROUPS[2].1,
            &[
                SettingsSection::Maintenance,
                SettingsSection::Labs,
                SettingsSection::About
            ]
        );
        assert_eq!(SettingsSection::General.icon().name, "lucide-settings-2");
        assert_eq!(
            SettingsSection::SharingAccess.icon().name,
            "lucide-shield-check"
        );
        assert_eq!(SettingsSection::Environments.id(), "connections");
        assert_eq!(SettingsSection::SharingAccess.id(), "access");
        assert_eq!(SettingsSection::SharingAccess.label(), "Sharing & access");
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
            EnvironmentKind::Desktop
        );
        assert_eq!(EnvironmentKind::Client.icon().name, "lucide-app-window");
        assert_eq!(EnvironmentKind::Desktop.icon().name, "lucide-monitor");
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
        let (wire, width) = map_route_wire(
            true,
            theme::Theme::from_prefs(theme::ThemeId::T3Code, theme::AppearanceMode::Dark, 100)
                .palette,
        );
        assert_eq!(wire.hex(), "#10b981ff");
        assert!((width - 1.75).abs() < f32::EPSILON);
        let (idle, idle_width) = map_route_wire(
            false,
            theme::Theme::from_prefs(theme::ThemeId::T3Code, theme::AppearanceMode::Dark, 100)
                .palette,
        );
        assert!(idle.a < 1.0);
        assert!(idle_width < width);
    }
}
