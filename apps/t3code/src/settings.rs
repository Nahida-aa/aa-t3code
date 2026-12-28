//! 设置页：对齐 t3code v0.1.18 `SettingsSidebarNav` / `AppRouteModal` 的分组导航与模态框。
//!
//! 导航包含 Labs、底部登录入口，右侧内容文字可选中复制；
//! 模态遮罩对齐 `dialog-backdrop` 的 64% 暗色 + `blur(4px)`。

use rune::tok::type_;
use rune::{
    Color, El, LineCap, Shape, StrokeStyle, TextEdit, TextStyle, Tx, canvas, col, el, icon, row,
    text, text_input,
};
use rune_kit::{Kit, PopupItem, PopupList, headless};

use crate::environments::{self, LOAD_PREFERENCE_VALUES};
use crate::icons;
use crate::theme::{self, Palette};
use crate::{
    AppState, color, connect, persist_client_settings, persist_env_catalog, persist_ui,
    restore_device_defaults, set_interface_font_size,
};
use t3_contracts::ServerConfig;

/// t3code `WorkspacePageContainer` (`width="readable"` = `max-w-4xl` = 896pt,
/// `px-5 sm:px-6` = 24pt)：内容区 879pt 下页面宽 831pt，居中留白各 24pt。
const SETTINGS_PAGE_W: f32 = 831.0;

/// 设置内容区头部 `header h-12 border-b ps-5 pe-2` = 48pt。
const SETTINGS_HEADER_H: f32 = 48.0;

/// t3code Tailwind 字体标度：section 标题 text-base/600、行标题 text-sm/500、
/// 说明与摘要 text-xs/400、分组标题 text-xs/500。
const SECTION_TITLE: TextStyle = TextStyle::new(16.0, 600.0);
const ROW_TITLE: TextStyle = TextStyle::new(14.0, 500.0);
const ROW_DESC: TextStyle = TextStyle::new(12.0, 400.0);
const GROUP_HEADING: TextStyle = TextStyle::new(12.0, 500.0);
const NAV_LABEL: TextStyle = TextStyle::new(13.0, 500.0);
const NAV_GROUP_HEADING: TextStyle = TextStyle::new(12.0, 500.0);
fn selection_color(p: Palette) -> Color {
    p.action.alpha(0.45)
}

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

/// t3code `SettingsSidebarNav`: `w-60` = 15rem = 240pt。
pub const SETTINGS_NAV_W: f32 = 240.0;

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
const NAV_GROUPS: &[(Option<&str>, &[SettingsSection])] = &[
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

fn section_matches(section: SettingsSection, query: &str) -> bool {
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

fn nav_button(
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
                .font(crate::theme::ui_font(NAV_LABEL, false))
                .color(if selected { p.fg } else { p.muted })
                .selectable(true)
                .selection_color(selection_color(p)),
        )
}

/// t3code `SidebarFooter` + `T3ConnectSidebarSignIn`：设置导航底部登录入口。
fn settings_nav_footer(p: Palette) -> El {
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
                .font(crate::theme::ui_font(type_::BODY, false))
                .color(p.muted)
                .selectable(true)
                .selection_color(selection_color(p)),
        )
}

/// 设置页左侧导航：顶部搜索框 + 分组列表 + 底部登录入口。
fn settings_nav(s: &AppState, p: Palette) -> El {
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
                        .font(crate::theme::ui_font(type_::LABEL, false))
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
                    .font(crate::theme::ui_font(NAV_GROUP_HEADING, false))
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
                .font(crate::theme::ui_font(type_::BODY, false))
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

/// t3code `SettingsGroup`：`rounded-xl border border-border/60 bg-card/40`，
/// 行间用 1px `border-border/50` 分隔，而不是每张卡片独立描边。
fn settings_group(key: &str, rows: Vec<El>, p: Palette) -> El {
    let mut group = col()
        .key(key)
        .w_full()
        .radius(12.0)
        .border(1.0, p.input)
        .fill(p.card);
    for (idx, item) in rows.into_iter().enumerate() {
        if idx > 0 {
            group = group.child(el().w_full().h(1.0).fill(p.divider));
        }
        group = group.child(item);
    }
    group
}

/// t3code `SettingsSection`：`space-y-2.5` + 16px 半粗标题行 `min-h-7 px-3 sm:px-4`，
/// 下方是带圆角边框的 `SettingsGroup`。
fn settings_section(
    key: &'static str,
    title: &str,
    header_action: Option<El>,
    rows: Vec<El>,
    p: Palette,
) -> El {
    settings_section_with_title_action(key, title, None, header_action, rows, p)
}

/// 对齐 `SettingsSection` 的 `titleAction`（标题右侧，如 Map/List 切换）+ `headerAction`（最右侧）。
fn settings_section_with_title_action(
    key: &'static str,
    title: &str,
    title_action: Option<El>,
    header_action: Option<El>,
    rows: Vec<El>,
    p: Palette,
) -> El {
    let mut header = row()
        .key(format!("{key}-header"))
        .w_full()
        .min_h(28.0)
        .px(16.0)
        .gap(8.0)
        .items_center()
        .child(
            text(title.to_owned())
                .font(crate::theme::ui_font(SECTION_TITLE, false))
                .color(p.fg)
                .selectable(true)
                .selection_color(selection_color(p)),
        );
    if let Some(action) = title_action {
        header = header.child(action);
    }
    header = header.child(el().grow(1.0));
    if let Some(action) = header_action {
        header = header.child(action);
    }
    col()
        .key(key)
        .w_full()
        .gap(10.0)
        .child(header)
        .child(settings_group(&format!("{key}-group"), rows, p))
}

/// t3code `SettingsRow`：`rounded-xl px-3 sm:px-4 py-3`，
/// 内部 `grid-cols-[minmax(0,1fr)_auto] gap-8 items-center`，左侧 title + description，右侧 control。
fn settings_row(
    key: &str,
    title: &str,
    description: &str,
    status: Option<&str>,
    control: Option<El>,
    p: Palette,
) -> El {
    let mut left = col()
        .grow(1.0)
        .min_w(0.0)
        .gap(4.0)
        .child(
            text(title.to_owned())
                .font(crate::theme::ui_font(type_::BODY, false))
                .color(p.fg)
                .selectable(true)
                .selection_color(selection_color(p)),
        )
        .child(
            text(description.to_owned())
                .font(crate::theme::ui_font(type_::LABEL, false))
                .color(p.muted)
                .selectable(true)
                .selection_color(selection_color(p)),
        );
    if let Some(status) = status {
        left = left.child(
            text(status.to_owned())
                .font(crate::theme::ui_font(type_::LABEL, false))
                .color(p.muted)
                .selectable(true)
                .selection_color(selection_color(p)),
        );
    }
    let mut r = row()
        .key(key)
        .w_full()
        .px(16.0)
        .py(12.0)
        .gap(32.0)
        .items_center()
        .child(left);
    if let Some(control) = control {
        r = r.child(control);
    }
    r
}

/// t3code `SettingsRow` 的只读值展示（title + description + 右侧值）。
fn setting_row(title: &str, description: &str, value: &str, p: Palette) -> El {
    let key: &'static str = Box::leak(format!("setting-row-{title}").into_boxed_str());
    settings_row(key, title, description, Some(value), None, p)
}

fn action_button(
    key: impl Into<String>,
    label: &'static str,
    p: Palette,
    handler: impl Fn(&mut AppState, &mut Tx) + 'static,
) -> El {
    row()
        .key(key.into())
        .h(28.0)
        .px(12.0)
        .radius(6.0)
        .center()
        .fill(p.card)
        .hover(p.hover)
        .role("button")
        .label(label)
        .on_press(handler)
        .child(
            text(label)
                .font(crate::theme::ui_font(type_::LABEL, false))
                .color(p.fg)
                .selectable(true)
                .selection_color(selection_color(p)),
        )
}

/// t3code `SelectTrigger`（`ui/select.tsx:47`，`w-full sm:w-40` = 160pt，
/// `min-h-7 rounded-lg border border-input bg-background` + `ChevronDownIcon`）。
fn select_trigger(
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
                .font(crate::theme::ui_font(type_::LABEL, false))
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
fn glass_scrim_alpha(opacity: u8) -> f32 {
    (opacity.clamp(theme::MIN_GLASS_OPACITY, theme::MAX_GLASS_OPACITY) as f32 / 80.0) * 0.64
}

/// t3code `EnvironmentRow`：`grid-cols-[auto_minmax(0,1fr)_auto]`、
/// 机器图标 + 名称/副标题 + 右侧操作（Pin、Switch、更多）。
/// t3code `EnvironmentMachineKind` + Map 客户端节点（`AppWindowIcon`）。
/// 本机环境图标来自服务器上报的 `environment.platform.machine`（可由
/// `environmentIcon` / `T3CODE_ENVIRONMENT_MACHINE_KIND` 覆盖），不是固定笔记本。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum EnvironmentKind {
    Client,
    #[default]
    Desktop,
    Laptop,
    Server,
    Cloud,
}

impl EnvironmentKind {
    fn icon(self) -> &'static rune::Icon {
        match self {
            Self::Client => &icons::APP_WINDOW,
            Self::Desktop => &icons::MONITOR,
            Self::Laptop => &icons::LAPTOP,
            Self::Server => &icons::SERVER,
            Self::Cloud => &icons::CLOUD,
        }
    }
}

struct EnvironmentRowData<'a> {
    key: String,
    environment_id: &'a str,
    kind: EnvironmentKind,
    label: &'a str,
    subtitle: &'a str,
    enabled: bool,
    /// 已保存环境行右侧的 Pin / Switch / More 操作；LB/PR 行只传 Select，不带这组操作。
    saved_actions: bool,
    pinned: bool,
    active: bool,
}

/// t3code `Switch size="sm"`：30×18 轨道 + 14×14 滑块。
fn switch_el(
    key: String,
    enabled: bool,
    p: Palette,
    on_toggle: impl Fn(&mut AppState, &mut Tx) + 'static,
) -> El {
    row()
        .key(key)
        .w(30.0)
        .h(18.0)
        .radius(9.0)
        .fill(if enabled { p.accent } else { p.switch_off })
        .center()
        .role("button")
        .label(if enabled { "Switch off" } else { "Switch on" })
        .on_press(on_toggle)
        .child(
            el().w(14.0)
                .h(14.0)
                .radius(7.0)
                .fill(if enabled { p.fg } else { p.muted }),
        )
}

/// t3code `Switch` 默认尺寸（桌面 sm 断点）：38×22 轨道 + 18×18 滑块，
/// `role="switch"` + `aria-checked`。用于 `SettingsRow` 与折叠标题行（环境行用 `size="sm"`）。
fn switch_el_default(
    key: String,
    label: &'static str,
    enabled: bool,
    p: Palette,
    on_toggle: impl Fn(&mut AppState, &mut Tx) + 'static,
) -> El {
    let mut sw = row()
        .key(key)
        .w(38.0)
        .h(22.0)
        .px(2.0)
        .radius(11.0)
        .items_center()
        .fill(if enabled { p.accent } else { p.switch_off })
        .role("switch")
        .checked(enabled)
        .focusable(true)
        .label(label)
        .on_press(on_toggle);
    if enabled {
        sw = sw.justify_end();
    }
    sw.child(
        el().w(18.0)
            .h(18.0)
            .radius(9.0)
            .fill(if enabled { p.accent_fg } else { p.muted }),
    )
}

/// t3code `EnvironmentRow`：`grid-cols-[auto_minmax(0,1fr)_auto] px-3 sm:px-4 py-2.5 gap-x-3`，
/// 名称与副标题分两行，右侧操作紧凑排列 `gap-1`。
fn environment_row(data: EnvironmentRowData<'_>, p: Palette) -> El {
    let EnvironmentRowData {
        key,
        environment_id,
        kind,
        label,
        subtitle,
        enabled,
        saved_actions,
        pinned,
        active,
    } = data;
    let pin_glyph = if pinned { &icons::PIN } else { &icons::PIN_OFF };
    let pin_color = if pinned { p.fg } else { p.icon_muted };
    let env_id = environment_id.to_owned();
    let env_id_pin = environment_id.to_owned();
    let env_id_more = environment_id.to_owned();
    let more_anchor = format!("{key}-more");
    let active_key = format!("{key}-active");
    let mut r = row()
        .key(&key)
        .w_full()
        .px(16.0)
        .py(10.0)
        .gap(12.0)
        .items_center()
        .child(icon(kind.icon(), 16.0).color(p.icon_muted))
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(2.0)
                .child(
                    text(label.to_owned())
                        .font(crate::theme::ui_font(type_::BODY, false))
                        .color(p.fg)
                        .selectable(true)
                        .selection_color(selection_color(p)),
                )
                .child(
                    text(subtitle.to_owned())
                        .font(crate::theme::ui_font(type_::LABEL, false))
                        .color(if enabled { p.muted } else { p.muted.alpha(0.6) })
                        .selectable(true)
                        .selection_color(selection_color(p)),
                ),
        );
    if saved_actions {
        r = r
            .child(
                row()
                    .key(format!("{key}-pin"))
                    .w(22.0)
                    .h(22.0)
                    .radius(5.0)
                    .center()
                    .hover(p.hover)
                    .role("button")
                    .label(if pinned { "Unpin" } else { "Pin" })
                    .on_press(move |s: &mut AppState, _: &mut Tx| {
                        s.env_catalog.set_pinned(&env_id_pin, !pinned);
                        persist_env_catalog(s);
                    })
                    .child(icon(pin_glyph, 14.0).color(pin_color)),
            )
            .child(switch_el(
                format!("{key}-switch"),
                enabled,
                p,
                move |s: &mut AppState, _: &mut Tx| {
                    s.env_catalog.set_enabled(&env_id, !enabled);
                    persist_env_catalog(s);
                },
            ))
            .child(
                row()
                    .key(format!("{key}-more"))
                    .w(22.0)
                    .h(22.0)
                    .radius(5.0)
                    .center()
                    .hover(p.hover)
                    .role("button")
                    .label("More actions")
                    .on_press(move |s: &mut AppState, _: &mut Tx| {
                        s.env_routes_open =
                            if s.env_routes_open.as_ref().map(|(id, _)| id) == Some(&env_id_more) {
                                None
                            } else {
                                Some((env_id_more.clone(), more_anchor.clone()))
                            };
                    })
                    .child(icon(&icons::ELLIPSIS, 14.0).color(p.icon_muted)),
            );
    }
    if active {
        r = r.child(
            el().key(active_key)
                .w(6.0)
                .h(6.0)
                .radius(3.0)
                .fill(p.accent),
        );
    }
    r
}

/// t3code `EnvironmentRow` 的 `MenuPopup`：Rename / Routes / Remove from this device。
fn env_more_menu(s: &AppState, layer: &mut Vec<El>) {
    let Some((env_id, anchor)) = s.env_routes_open.clone() else {
        return;
    };
    let label = s
        .env_catalog
        .targets
        .iter()
        .find(|t| t.environment_id == env_id)
        .map(|t| t.label.clone())
        .unwrap_or_else(|| env_id.clone());
    let items = vec![
        PopupItem::new("rename", "Rename…").label_with(text("Rename…").key("env-more-rename")),
        PopupItem::new("routes", "Routes").label_with(text("Routes").key("env-more-routes")),
        PopupItem::new("remove", format!("Remove {label} from this device…"))
            .label_with(text("Remove from this device…").key("env-more-remove")),
    ];
    PopupList::<AppState>::new("env-more-menu", &anchor)
        .anchored(&anchor, rune::Side::Bottom, rune::Align::End, 4.0)
        .width(260.0)
        .max_height(240.0)
        .open(true)
        .label("More actions")
        .items(items)
        .on_choose(move |s: &mut AppState, id: &str, _: &mut Tx| {
            if id == "rename" {
                let target = s
                    .env_catalog
                    .targets
                    .iter()
                    .find(|t| t.environment_id == env_id)
                    .cloned();
                if let Some(target) = target {
                    s.env_rename_id = Some(target.environment_id);
                    s.env_rename.text = target.label;
                    s.env_rename.set_caret(s.env_rename.text.len());
                }
            } else if id == "remove" {
                s.env_catalog.remove_target(&env_id);
                persist_env_catalog(s);
            }
            s.env_routes_open = None;
        })
        .on_close(|s: &mut AppState| s.env_routes_open = None)
        .build(&Kit::neutral(true), layer);
}

/// t3code `SelectPopup` 的 General → Display 下拉项（Language / Time format）。
fn display_select_menu(s: &AppState, layer: &mut Vec<El>) {
    const LANGUAGE_OPTIONS: &[(&str, &str)] = &[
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
    const TIME_FORMAT_OPTIONS: &[(&str, &str)] = &[
        ("locale", "System default"),
        ("12-hour", "12-hour"),
        ("24-hour", "24-hour"),
    ];
    let Some(anchor) = s.display_select_open else {
        return;
    };
    let (label, options, current) = match anchor {
        "display-language-trigger" => ("Language", LANGUAGE_OPTIONS, s.language.as_str()),
        "display-time-format-trigger" => (
            "Timestamp format",
            TIME_FORMAT_OPTIONS,
            s.timestamp_format.as_str(),
        ),
        _ => return,
    };
    let items: Vec<PopupItem> = options
        .iter()
        .map(|(id, title)| {
            PopupItem::new(*id, *title)
                .label_with(
                    row()
                        .gap(8.0)
                        .center_y()
                        .child(
                            text(*title)
                                .font(crate::theme::ui_font(type_::LABEL, false))
                                .color(s.theme().colors.fg),
                        )
                        .child(el().grow(1.0))
                        .child(
                            icon(&icons::CHECK, 14.0)
                                .color(s.theme().colors.fg)
                                .opacity(if *id == current { 1.0 } else { 0.0 }),
                        )
                        .key(format!("{anchor}-option-{id}")),
                )
                .selected(*id == current)
        })
        .collect();
    PopupList::<AppState>::new(format!("{anchor}-menu"), anchor)
        .anchored(anchor, rune::Side::Bottom, rune::Align::End, 4.0)
        .width(160.0)
        .max_height(320.0)
        .open(true)
        .label(label)
        .items(items)
        .on_choose(move |s: &mut AppState, id: &str, _: &mut Tx| {
            if anchor == "display-language-trigger" {
                s.language = id.to_owned();
            } else {
                s.timestamp_format = id.to_owned();
            }
            persist_ui(s);
            s.display_select_open = None;
        })
        .on_close(|s: &mut AppState| s.display_select_open = None)
        .build(&Kit::neutral(true), layer);
}

/// t3code `FoldedSettingsSection`：`SettingsGroup divided={false}`，折叠行 `min-h-11 px-3 sm:px-4`
/// 内 chevron 16px + 14px 中等标题 + 摘要，展开内容以 `border-t border-border/50` 分隔。
fn folded_settings_section(
    key: &'static str,
    title: &str,
    summary: &str,
    p: Palette,
    on_toggle: impl Fn(&mut AppState, &mut Tx) + 'static,
    control: Option<El>,
    body: Option<El>,
) -> El {
    let open = body.is_some();
    let chevron = icon(&icons::CHEVRON_RIGHT, 16.0)
        .color(p.muted)
        .rotate(if open {
            std::f32::consts::FRAC_PI_2
        } else {
            0.0
        });
    let mut header = row()
        .key(format!("{key}-header"))
        .w_full()
        .min_h(44.0)
        .px(16.0)
        .gap(8.0)
        .items_center()
        .role("button")
        .label(title.to_owned())
        .on_press(on_toggle)
        .child(chevron)
        .child(
            text(title.to_owned())
                .font(crate::theme::ui_font(ROW_TITLE, false))
                .color(p.fg)
                .selectable(true)
                .selection_color(selection_color(p)),
        )
        .child(
            text(summary.to_owned())
                .font(crate::theme::ui_font(ROW_DESC, false))
                .color(p.muted)
                .grow(1.0)
                .min_w(40.0)
                .selectable(true)
                .selection_color(selection_color(p)),
        );
    if let Some(control) = control {
        header = header.child(control);
    }
    let mut group = col()
        .key(key)
        .w_full()
        .radius(12.0)
        .border(1.0, p.input)
        .fill(p.card)
        .child(header);
    if let Some(body) = body {
        group = group
            .child(el().w_full().h(1.0).fill(p.divider))
            .child(body);
    }
    group
}

/// t3code `_chat.settings.tsx` 的 48px header：左侧 `SettingsBreadcrumb`，右侧关闭按钮。
fn settings_header(s: &AppState, p: Palette) -> El {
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
                .font(crate::theme::ui_font(type_::BODY, false))
                .color(p.muted)
                .selectable(true)
                .selection_color(selection_color(p)),
        )
        .child(
            text("/")
                .font(crate::theme::ui_font(type_::BODY, false))
                .color(p.icon_muted)
                .selectable(true)
                .selection_color(selection_color(p)),
        )
        .child(
            text(s.settings_section.label().to_owned())
                .font(crate::theme::ui_font(type_::BODY, false))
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

/// t3code `WorkspacePageContainer`：`mx-auto flex w-full flex-col gap-8 px-5 sm:px-6 pt-6 pb-12 max-w-4xl`。
fn settings_page_container(key: &'static str, page: El) -> El {
    row()
        .key(format!("{key}-wrap"))
        .w_full()
        .child(el().grow(1.0))
        .child(page)
        .child(el().grow(1.0))
}

/// t3code `GeneralSettingsPanel` 的 Sidebar 与 Display 两段
/// （[SettingsPanels.tsx:1209](/home/aa/repos/ade_ls/learn_ls/t3code/apps/web/src/components/settings/SettingsPanels.tsx:1209)）。
fn general_page(s: &AppState, p: Palette) -> El {
    let sidebar_section = settings_section(
        "general-section",
        "Sidebar",
        None,
        vec![
            setting_row(
                "Sidebar width",
                "拖动侧边栏右缘调整；双击右缘复位默认宽度。",
                &format!("{:.0} pt", s.sidebar_width),
                p,
            ),
            settings_row(
                "settings-sidebar-actions",
                "Sidebar layout",
                "快速调整或恢复本机默认布局。",
                None,
                Some(
                    row()
                        .gap(8.0)
                        .child(action_button(
                            "settings-sidebar-narrow",
                            "− 16pt",
                            p,
                            |s: &mut AppState, _: &mut Tx| {
                                crate::nudge_sidebar_width(s, -16.0);
                            },
                        ))
                        .child(action_button(
                            "settings-sidebar-wide",
                            "+ 16pt",
                            p,
                            |s: &mut AppState, _: &mut Tx| {
                                crate::nudge_sidebar_width(s, 16.0);
                            },
                        ))
                        .child(action_button(
                            "settings-reset-defaults",
                            "恢复设备默认",
                            p,
                            |s: &mut AppState, _: &mut Tx| restore_device_defaults(s),
                        )),
                ),
                p,
            ),
            setting_row(
                "Sidebar visibility",
                "侧边栏折叠状态会保存在本机。",
                if s.sidebar_open { "展开" } else { "折叠" },
                p,
            ),
        ],
        p,
    );

    // t3code `SUPPORTED_LOCALES` (`apps/web/gt.config.json`) 的原生名称。
    const LANGUAGE_OPTIONS: &[(&str, &str)] = &[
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
    const TIME_FORMAT_OPTIONS: &[(&str, &str)] = &[
        ("locale", "System default"),
        ("12-hour", "12-hour"),
        ("24-hour", "24-hour"),
    ];
    let language_label = LANGUAGE_OPTIONS
        .iter()
        .find(|(id, _)| *id == s.language)
        .map(|(_, label)| *label)
        .unwrap_or("System default");
    let time_label = TIME_FORMAT_OPTIONS
        .iter()
        .find(|(id, _)| *id == s.timestamp_format)
        .map(|(_, label)| *label)
        .unwrap_or("System default");

    let display_section = settings_section(
        "general-display-section",
        "Display",
        None,
        vec![
            settings_row(
                "display-usage-consumed",
                "Show usage consumed",
                "Fill usage limit bars from 0% to 100% used instead of draining the remaining allowance.",
                None,
                Some(switch_el_default(
                    "display-usage-consumed-switch".to_owned(),
                    "Show usage consumed",
                    s.usage_limits_show_used,
                    p,
                    |s: &mut AppState, _: &mut Tx| {
                        s.usage_limits_show_used = !s.usage_limits_show_used;
                        persist_ui(s);
                    },
                )),
                p,
            ),
            settings_row(
                "display-language",
                "Language",
                "System default follows your browser or OS language.",
                None,
                Some(select_trigger(
                    "display-language-trigger",
                    "Language",
                    language_label,
                    s.display_select_open == Some("display-language-trigger"),
                    p,
                )),
                p,
            ),
            settings_row(
                "display-time-format",
                "Time format",
                "System default follows your browser or OS clock preference.",
                None,
                Some(select_trigger(
                    "display-time-format-trigger",
                    "Timestamp format",
                    time_label,
                    s.display_select_open == Some("display-time-format-trigger"),
                    p,
                )),
                p,
            ),
        ],
        p,
    );

    settings_page_container(
        "general-page",
        col()
            .key("general-page")
            .w(SETTINGS_PAGE_W)
            .gap(32.0)
            .child(sidebar_section)
            .child(display_section),
    )
}

/// t3code `AppearanceSettingsPanel` 的三段设置：Colors & themes、Interface、Typography。
fn appearance_page(s: &AppState, p: Palette) -> El {
    let appearance_mode = s.appearance_mode;
    let theme_id = s.theme_id;
    let resolved_appearance = appearance_mode.resolve();

    // `ThemeLibrary` 的 Appearance mode 三格（System / Light / Dark）与主题预览圆点。
    let mode_tiles = row()
        .key("appearance-mode-tiles")
        .w_full()
        .gap(12.0)
        .children(
            theme::AppearanceMode::ALL
                .iter()
                .enumerate()
                .map(|(idx, mode)| {
                    let active = appearance_mode == *mode;
                    let preview = if *mode == theme::AppearanceMode::System {
                        let a = theme_id.preview_colors(theme::Appearance::Light);
                        let b = theme_id.preview_colors(theme::Appearance::Dark);
                        [a[0], a[1], b[0], b[1], a[2], b[2]]
                    } else {
                        let c = theme_id.preview_colors(mode.resolve());
                        [c[0], c[1], c[2], c[0], c[1], c[2]]
                    };
                    let mut swatches = row().gap(4.0).items_center();
                    for (i, swatch) in preview.iter().enumerate() {
                        swatches = swatches.child(
                            el().key(format!("appearance-mode-{idx}-swatch-{i}"))
                                .w(14.0)
                                .h(14.0)
                                .radius(7.0)
                                .fill(*swatch),
                        );
                    }
                    col()
                        .key(format!("appearance-mode-{idx}"))
                        .grow(1.0)
                        .gap(8.0)
                        .px(10.0)
                        .py(10.0)
                        .radius(10.0)
                        .border(1.0, if active { p.action } else { p.control_border })
                        .fill(if active { p.accent_surface } else { p.card })
                        .center()
                        .role("button")
                        .label(mode.label())
                        .on_press(move |s: &mut AppState, _: &mut Tx| {
                            s.appearance_mode = *mode;
                            persist_ui(s);
                        })
                        .child(swatches)
                        .child(
                            text(mode.label().to_owned())
                                .font(crate::theme::ui_font(TextStyle::new(12.0, 500.0), false))
                                .color(if active { p.fg } else { p.muted })
                                .selectable(true)
                                .selection_color(selection_color(p)),
                        )
                }),
        );

    let theme_cards = row()
        .key("appearance-theme-cards")
        .w_full()
        .gap(10.0)
        .children(theme::ThemeId::ALL.iter().enumerate().map(|(idx, id)| {
            let active = theme_id == *id;
            let colors = id.preview_colors(resolved_appearance);
            let circles = row()
                .gap(4.0)
                .items_center()
                .children(colors.iter().enumerate().map(|(i, c)| {
                    el().key(format!("theme-card-{idx}-dot-{i}"))
                        .w(16.0)
                        .h(16.0)
                        .radius(8.0)
                        .fill(*c)
                        .border(1.0, p.border)
                }));
            let mut card = col()
                .key(format!("appearance-theme-card-{idx}"))
                .grow(1.0)
                .gap(8.0)
                .px(10.0)
                .py(10.0)
                .radius(10.0)
                .border(1.0, if active { p.action } else { p.control_border })
                .fill(if active { p.accent_surface } else { p.card })
                .role("button")
                .label(id.label())
                .on_press(move |s: &mut AppState, _: &mut Tx| {
                    s.theme_id = *id;
                    persist_ui(s);
                })
                .child(circles)
                .child(
                    text(id.label().to_owned())
                        .font(crate::theme::ui_font(TextStyle::new(12.0, 500.0), false))
                        .color(if active { p.fg } else { p.muted })
                        .selectable(true)
                        .selection_color(selection_color(p)),
                );
            if active {
                card = card.child(icon(&icons::CHECK, 12.0).color(p.action));
            }
            card
        }));

    let colors_section = settings_section(
        "appearance-colors-section",
        "Colors & themes",
        None,
        vec![
            settings_row(
                "appearance-mode-row",
                "Appearance mode",
                "Choose System, Light, or Dark appearance.",
                Some(appearance_mode.label()),
                None,
                p,
            ),
            custom_row("appearance-mode-picker", mode_tiles),
            settings_row(
                "appearance-theme-row",
                "Theme",
                "Built-in themes from t3code ThemeLibrary.",
                Some(theme_id.label()),
                None,
                p,
            ),
            custom_row("appearance-theme-picker", theme_cards),
        ],
        p,
    );

    let contrast = settings_row(
        "appearance-contrast-row",
        "Contrast",
        "Adjust the contrast of colors and borders across the interface.",
        None,
        Some(number_stepper(
            "appearance-contrast",
            s.appearance_contrast,
            theme::MIN_APPEARANCE_CONTRAST,
            theme::MAX_APPEARANCE_CONTRAST,
            5,
            "%",
            p,
            |s: &mut AppState, value| {
                s.appearance_contrast = value;
                persist_ui(s);
            },
        )),
        p,
    );
    let glass = settings_row(
        "appearance-glass-row",
        "Glass opacity",
        "Higher values make menus, dialogs, and the composer more solid.",
        None,
        Some(number_stepper(
            "appearance-glass",
            s.glass_opacity,
            theme::MIN_GLASS_OPACITY,
            theme::MAX_GLASS_OPACITY,
            5,
            "%",
            p,
            |s: &mut AppState, value| {
                s.glass_opacity = value;
                persist_ui(s);
            },
        )),
        p,
    );
    let shared_panel = settings_row(
        "appearance-shared-panel-row",
        "Shared panel width",
        "Use one right panel width in every thread. When off, each thread keeps its own width.",
        None,
        Some(switch_el_default(
            "appearance-shared-panel-switch".to_owned(),
            "Use the same right panel width in every thread",
            s.shared_panel_width,
            p,
            |s: &mut AppState, _: &mut Tx| {
                s.shared_panel_width = !s.shared_panel_width;
                persist_ui(s);
            },
        )),
        p,
    );
    let right_panel_width = settings_row(
        "appearance-right-panel-width",
        "Right panel width",
        "Drag the right panel edge to resize. Double-click resets to 240pt.",
        None,
        Some(
            row()
                .gap(8.0)
                .child(action_button(
                    "appearance-right-panel-narrow",
                    "− 16pt",
                    p,
                    |s: &mut AppState, _: &mut Tx| {
                        s.right_panel_width = (s.right_panel_width - 16.0).clamp(180.0, 480.0);
                        persist_ui(s);
                    },
                ))
                .child(action_button(
                    "appearance-right-panel-wide",
                    "+ 16pt",
                    p,
                    |s: &mut AppState, _: &mut Tx| {
                        s.right_panel_width = (s.right_panel_width + 16.0).clamp(180.0, 480.0);
                        persist_ui(s);
                    },
                )),
        ),
        p,
    );
    let chat_width = settings_row(
        "appearance-chat-width-row",
        "Chat width",
        "Set how wide messages and the composer can grow on large screens.",
        None,
        Some(action_button(
            "appearance-chat-width-cycle",
            match s.chat_width.as_str() {
                "wide" => "Wide",
                "full" => "Full",
                _ => "Comfortable",
            },
            p,
            |s: &mut AppState, _: &mut Tx| {
                s.chat_width = match s.chat_width.as_str() {
                    "comfortable" => "wide".to_owned(),
                    "wide" => "full".to_owned(),
                    _ => "comfortable".to_owned(),
                };
                persist_ui(s);
            },
        )),
        p,
    );
    let interface_section = settings_section(
        "appearance-interface-section",
        "Interface",
        None,
        vec![
            contrast,
            glass,
            shared_panel,
            right_panel_width,
            chat_width,
            setting_row(
                "Minimum sidebar width",
                "t3code resolveThreadSidebarMinimumWidth = max(13rem, 13×fontSizeInterface, ceil(brandWidth))。",
                &format!(
                    "{:.0} pt",
                    crate::resolve_sidebar_minimum_width(s.interface_font_size)
                ),
                p,
            ),
            setting_row(
                "Sidebar divider",
                "1px 全高分割线，与侧边栏和主画布区隔。",
                &p.divider.hex(),
                p,
            ),
        ],
        p,
    );

    let typography_section = settings_section(
        "appearance-typography-section",
        "Typography",
        None,
        vec![
            settings_row(
                "typography-interface-family",
                "Interface font family",
                "Leave blank for the system default sans-serif stack.",
                None,
                Some(
                    text_input(
                        &s.font_family_sans_edit,
                        crate::theme::ui_font(type_::LABEL, false),
                    )
                    .key("typography-interface-family-input")
                    .single_line()
                    .w(208.0)
                    .h(28.0)
                    .px(8.0)
                    .radius(6.0)
                    .border(1.0, p.control_border)
                    .color(p.fg)
                    .placeholder("System default", p.icon_muted)
                    .label("Interface font family")
                    .on_edit(|s: &mut AppState| {
                        s.font_family_sans = s.font_family_sans_edit.text.clone();
                        persist_ui(s);
                        &mut s.font_family_sans_edit
                    }),
                ),
                p,
            ),
            settings_row(
                "typography-code-family",
                "Monospace font family",
                "Font for code blocks, diffs, and file previews.",
                None,
                Some(
                    text_input(
                        &s.font_family_code_edit,
                        crate::theme::ui_font(type_::LABEL, false),
                    )
                    .key("typography-code-family-input")
                    .single_line()
                    .w(208.0)
                    .h(28.0)
                    .px(8.0)
                    .radius(6.0)
                    .border(1.0, p.control_border)
                    .color(p.fg)
                    .placeholder("System monospace", p.icon_muted)
                    .label("Monospace font family")
                    .on_edit(|s: &mut AppState| {
                        s.font_family_code = s.font_family_code_edit.text.clone();
                        persist_ui(s);
                        &mut s.font_family_code_edit
                    }),
                ),
                p,
            ),
            settings_row(
                "typography-prompt-family",
                "Prompt font family",
                "Only applied when Separate fonts is on; blank keeps the monospace font.",
                None,
                Some(
                    text_input(
                        &s.font_family_prompt_edit,
                        crate::theme::ui_font_slot(type_::LABEL, theme::FontSlot::Prompt),
                    )
                    .key("typography-prompt-family-input")
                    .single_line()
                    .w(208.0)
                    .h(28.0)
                    .px(8.0)
                    .radius(6.0)
                    .border(1.0, p.control_border)
                    .color(p.fg)
                    .placeholder("Same as monospace", p.icon_muted)
                    .label("Prompt font family")
                    .on_edit(|s: &mut AppState| {
                        s.font_family_prompt = s.font_family_prompt_edit.text.clone();
                        persist_ui(s);
                        &mut s.font_family_prompt_edit
                    }),
                ),
                p,
            ),
            settings_row(
                "typography-terminal-family",
                "Terminal font family",
                "Only applied when Separate fonts is on; blank keeps the monospace font.",
                None,
                Some(
                    text_input(
                        &s.font_family_terminal_edit,
                        crate::theme::ui_font_slot(type_::LABEL, theme::FontSlot::Terminal),
                    )
                    .key("typography-terminal-family-input")
                    .single_line()
                    .w(208.0)
                    .h(28.0)
                    .px(8.0)
                    .radius(6.0)
                    .border(1.0, p.control_border)
                    .color(p.fg)
                    .placeholder("Same as monospace", p.icon_muted)
                    .label("Terminal font family")
                    .on_edit(|s: &mut AppState| {
                        s.font_family_terminal = s.font_family_terminal_edit.text.clone();
                        persist_ui(s);
                        &mut s.font_family_terminal_edit
                    }),
                ),
                p,
            ),
            settings_row(
                "typography-interface-font",
                "Interface font",
                "Everything outside code blocks and the terminal.",
                None,
                Some(number_stepper(
                    "typography-interface-size",
                    s.interface_font_size,
                    crate::prefs::MIN_INTERFACE_FONT_SIZE,
                    crate::prefs::MAX_INTERFACE_FONT_SIZE,
                    1,
                    "px",
                    p,
                    |s: &mut AppState, value| set_interface_font_size(s, value),
                )),
                p,
            ),
            settings_row(
                "typography-prompt-font",
                "Prompt font",
                "Only the box you write prompts in. Mono works well here.",
                None,
                Some(number_stepper(
                    "typography-prompt-size",
                    s.font_size_prompt,
                    12,
                    20,
                    1,
                    "px",
                    p,
                    |s: &mut AppState, value| {
                        s.font_size_prompt = value;
                        persist_ui(s);
                    },
                )),
                p,
            ),
            settings_row(
                "typography-code-font",
                "Code font",
                "Code blocks, diffs, and file previews.",
                None,
                Some(number_stepper(
                    "typography-code-size",
                    s.font_size_code,
                    10,
                    18,
                    1,
                    "px",
                    p,
                    |s: &mut AppState, value| {
                        s.font_size_code = value;
                        persist_ui(s);
                    },
                )),
                p,
            ),
            settings_row(
                "typography-terminal-font",
                "Terminal font",
                "Terminal output, independent from code blocks and diffs.",
                None,
                Some(number_stepper(
                    "typography-terminal-size",
                    s.font_size_terminal,
                    8,
                    20,
                    1,
                    "px",
                    p,
                    |s: &mut AppState, value| {
                        s.font_size_terminal = value;
                        persist_ui(s);
                    },
                )),
                p,
            ),
            settings_row(
                "typography-word-wrap",
                "Word wrap",
                "Wrap long lines in code blocks, diffs, and file previews by default.",
                None,
                Some(switch_el_default(
                    "typography-word-wrap-switch".to_owned(),
                    "Wrap code, diffs, and file previews by default",
                    s.word_wrap,
                    p,
                    |s: &mut AppState, _: &mut Tx| {
                        s.word_wrap = !s.word_wrap;
                        persist_ui(s);
                    },
                )),
                p,
            ),
            settings_row(
                "typography-separate-fonts",
                "Separate fonts",
                "Set the prompt, code, and terminal fonts separately instead of one monospace font.",
                None,
                Some(switch_el_default(
                    "typography-separate-fonts-switch".to_owned(),
                    "Separate fonts",
                    s.separate_fonts,
                    p,
                    |s: &mut AppState, _: &mut Tx| {
                        s.separate_fonts = !s.separate_fonts;
                        persist_ui(s);
                    },
                )),
                p,
            ),
        ],
        p,
    );

    settings_page_container(
        "appearance-page",
        col()
            .key("appearance-page")
            .w(SETTINGS_PAGE_W)
            .gap(32.0)
            .child(colors_section)
            .child(interface_section)
            .child(typography_section),
    )
}

/// 自定义整行控件（用于主题卡片与外观模式选择器，占整行宽度）。
fn custom_row(key: &'static str, control: El) -> El {
    row().key(key).w_full().px(16.0).py(4.0).child(control)
}

/// t3code 数值步进器（`-` / 数值 readout / `+`），用于对比度、字号等连续设置。
#[allow(clippy::too_many_arguments)]
fn number_stepper(
    key: &'static str,
    value: u8,
    min: u8,
    max: u8,
    step: u8,
    suffix: &str,
    p: Palette,
    apply: fn(&mut AppState, u8),
) -> El {
    let apply_step = move |s: &mut AppState, delta: i32| {
        let next = (value as i32 + delta).clamp(min as i32, max as i32) as u8;
        apply(s, next);
    };
    let dec = apply_step;
    let inc = apply_step;
    row()
        .key(key)
        .gap(6.0)
        .items_center()
        .child(action_button(
            format!("{key}-dec"),
            "−",
            p,
            move |s: &mut AppState, _: &mut Tx| dec(s, -(step as i32)),
        ))
        .child(
            row()
                .key(format!("{key}-value"))
                .min_w(56.0)
                .h(28.0)
                .px(8.0)
                .radius(6.0)
                .center()
                .fill(p.input)
                .child(
                    text(format!("{value}{suffix}"))
                        .font(crate::theme::ui_font(TextStyle::new(12.0, 500.0), false))
                        .color(p.fg)
                        .selectable(true)
                        .selection_color(selection_color(p)),
                ),
        )
        .child(action_button(
            format!("{key}-inc"),
            "+",
            p,
            move |s: &mut AppState, _: &mut Tx| inc(s, step as i32),
        ))
}

fn settings_content(s: &AppState, p: Palette) -> El {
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

fn env_action_button(
    key: &str,
    label: &'static str,
    p: Palette,
    handler: impl Fn(&mut AppState, &mut Tx) + 'static,
) -> El {
    row()
        .key(key)
        .h(28.0)
        .px(10.0)
        .radius(6.0)
        .center()
        .fill(p.border)
        .hover(p.hover)
        .role("button")
        .label(label)
        .on_press(handler)
        .child(
            text(label)
                .font(crate::theme::ui_font(type_::LABEL, false))
                .color(p.fg)
                .selectable(true)
                .selection_color(selection_color(p)),
        )
}

fn env_text_field(
    key: &'static str,
    label: &'static str,
    placeholder: &'static str,
    field: &TextEdit,
    p: Palette,
) -> El {
    col()
        .key(format!("{key}-field"))
        .w_full()
        .gap(6.0)
        .child(
            text(label.to_owned())
                .font(crate::theme::ui_font(type_::LABEL, false))
                .color(p.muted)
                .selectable(true)
                .selection_color(selection_color(p)),
        )
        .child(
            row()
                .w_full()
                .h(32.0)
                .px(10.0)
                .radius(6.0)
                .border(1.0, p.control_border)
                .items_center()
                .child(
                    text_input(field, TextStyle::new(13.0, 400.0))
                        .key(key)
                        .single_line()
                        .grow(1.0)
                        .color(p.fg)
                        .placeholder(placeholder, p.muted)
                        .label(label)
                        .on_edit(move |s: &mut AppState| {
                            if key == "env-host-input" {
                                &mut s.env_host
                            } else if key == "env-pairing-input" {
                                &mut s.env_pairing_code
                            } else {
                                &mut s.env_rename
                            }
                        }),
                ),
        )
}

/// t3code `ToggleGroup variant="segmented" size="segmented"`（Map / List 切换）：
/// `gap-0.5 rounded-lg bg-input/40 p-0.5`，每个 toggle `h-6 px-2.5 text-xs`，
/// 选中态 `bg-input/72 text-foreground`。
fn environments_view_toggle(s: &AppState, p: Palette) -> El {
    let seg = |key: &'static str, label: &'static str, view: EnvironmentsView| {
        let active = s.env_view == view;
        row()
            .key(key)
            .h(24.0)
            .px(10.0)
            .radius(6.0)
            .center()
            .fill(if active {
                p.surface_raised
            } else {
                Color::TRANSPARENT
            })
            .hover(if active { p.surface_raised } else { p.hover })
            .role("button")
            .label(label)
            .on_press(move |s: &mut AppState, _: &mut Tx| {
                s.env_view = view;
                crate::persist_ui(s);
            })
            .child(
                text(label)
                    .font(crate::theme::ui_font(ROW_TITLE, false))
                    .color(if active { p.fg } else { p.muted })
                    .selectable(true)
                    .selection_color(selection_color(p)),
            )
    };
    row()
        .key("env-view-toggle")
        .gap(2.0)
        .padding(2.0)
        .radius(8.0)
        .fill(p.border)
        .role("group")
        .label("Show environments as")
        .child(seg("env-view-map", "Map", EnvironmentsView::Map))
        .child(seg("env-view-list", "List", EnvironmentsView::List))
}

/// 地图列/节点尺寸，对齐 t3code `FleetMetrics`（app 136×44、card 164×68、app→card 间距 310）。
const MAP_CLIENT_W: f32 = 136.0;
const MAP_CLIENT_H: f32 = 44.0;
const MAP_ENV_W: f32 = 164.0;
const MAP_ENV_H: f32 = 68.0;
const MAP_COLUMN_GAP: f32 = 310.0 - MAP_CLIENT_W;
const MAP_HEADER_H: f32 = 28.0;
const MAP_ENV_GAP: f32 = 28.0;

/// 路线配色对齐 `EnvironmentsMap.tsx` 的 `ROUTE_STYLES`：`in-use` 用 `text-success`
/// （深色主题 `--success: var(--color-emerald-500)` = `#10b981`，宽 1.75）；
/// 其余状态为低对比灰线。
fn map_route_wire(in_use: bool, p: Palette) -> (Color, f32) {
    if in_use {
        (p.success, 1.75)
    } else {
        (p.muted.alpha(0.6), 1.0)
    }
}

/// t3code `EnvironmentsMap` 的精简节点图：`FleetCanvas` + `FleetDetails` 外观，
/// 展示 This app 客户端节点、Environments 环境卡片与它们之间的路线连线。
fn environments_map(s: &AppState, p: Palette) -> El {
    let query = s.env_map_query.text.trim().to_lowercase();
    let current_id = s.server_info.environment_id.clone();
    let connected = s.rx.is_some();

    #[derive(Clone)]
    struct MapNode {
        id: String,
        label: String,
        subtitle: String,
        kind: EnvironmentKind,
        client: bool,
    }

    // `EnvironmentsMap.tsx:343`：`clientLabel: isElectron ? "This device" : "This browser"`，
    // 客户端节点图标是 `AppWindowIcon`（EnvironmentsMap.tsx:2026），不是机器图标。
    let client_node = MapNode {
        id: "client".to_owned(),
        label: "This device".to_owned(),
        subtitle: String::new(),
        kind: EnvironmentKind::Client,
        client: true,
    };

    // 对齐 `buildFleetGraph`：本机环境始终是 `Environments` 列中的一张卡片，
    // 与 `This app` 客户端节点分列显示，而不是把本机当成客户端节点。
    let local_label = s
        .env_catalog
        .targets
        .iter()
        .find(|t| t.environment_id == current_id)
        .map(|t| t.label.clone())
        .unwrap_or_else(|| info_label(s));
    let local_enabled = s.env_catalog.is_enabled(&current_id);
    let local_status = if !local_enabled {
        "Off"
    } else if connected {
        "Connected"
    } else {
        "Not connected"
    };
    let mut env_nodes: Vec<MapNode> = vec![MapNode {
        id: current_id.clone(),
        label: local_label,
        subtitle: local_status.to_owned(),
        kind: s.server_info.machine_kind,
        client: false,
    }];
    for target in &s.env_catalog.targets {
        if target.environment_id == current_id {
            continue;
        }
        let enabled = s.env_catalog.is_enabled(&target.environment_id);
        env_nodes.push(MapNode {
            id: target.environment_id.clone(),
            label: target.label.clone(),
            subtitle: if enabled { "Not connected" } else { "Off" }.to_owned(),
            kind: EnvironmentKind::Server,
            client: false,
        });
    }
    let matches: Vec<bool> = env_nodes
        .iter()
        .map(|n| query.is_empty() || n.label.to_lowercase().contains(&query))
        .collect();
    let selected_id = s.env_map_selected.as_deref();
    let selected_entry = selected_id.and_then(|id| {
        if id == client_node.id {
            Some(client_node.clone())
        } else {
            env_nodes.iter().find(|n| n.id == id).cloned()
        }
    });
    let count = env_nodes.len();
    let match_count = matches.iter().filter(|hit| **hit).count();
    // `FleetCanvas` 工具栏状态文案：`No machine by that name` / `N match(es)`。
    let search_status = if query.is_empty() {
        None
    } else if match_count == 0 {
        Some("No machine by that name".to_owned())
    } else {
        Some(format!(
            "{match_count} {}",
            if match_count == 1 { "match" } else { "matches" }
        ))
    };
    // `FleetSummary`：`N machines, no links`（`fleetSummary` 不计客户端节点）。
    let summary = format!(
        "{count} {}, no links",
        if count == 1 { "machine" } else { "machines" }
    );

    // t3code `FleetCanvas` 的缩放：按钮以 0.8 / 1.25 步进改变 z，Fit 复位 1.0。
    let z = s.env_map_zoom.clamp(0.5, 2.0);
    let client_w = MAP_CLIENT_W * z;
    let client_h = MAP_CLIENT_H * z;
    let env_w = MAP_ENV_W * z;
    let env_h = MAP_ENV_H * z;
    let column_gap = MAP_COLUMN_GAP * z;
    let env_gap = MAP_ENV_GAP * z;
    let header_h = MAP_HEADER_H * z;
    let canvas_w = SETTINGS_PAGE_W;
    let env_stack_h = count as f32 * env_h + count.saturating_sub(1) as f32 * env_gap;
    let content_h = header_h + env_stack_h;
    let canvas_h = (content_h + 56.0).max(180.0);
    let top = (canvas_h - content_h) / 2.0;
    let env_top = top + header_h;
    let mid_y = env_top + env_stack_h / 2.0;
    let scene_w = client_w + column_gap + env_w;
    let client_x = ((canvas_w - scene_w) / 2.0).max(16.0);
    let env_x = client_x + client_w + column_gap;

    // 路线从客户端节点右缘出发，以 S 曲线接到每张环境卡片左缘。
    let mut wires = Shape::new();
    for (idx, node) in env_nodes.iter().enumerate() {
        let env_cy = env_top + idx as f32 * (env_h + env_gap) + env_h / 2.0;
        let x0 = client_x + client_w;
        let x1 = env_x;
        let reach = (x1 - x0) / 2.0;
        let d = format!(
            "M{x0:.2} {mid_y:.2}C{:.2} {mid_y:.2} {:.2} {env_cy:.2} {x1:.2} {env_cy:.2}",
            x0 + reach,
            x1 - reach
        );
        let in_use = node.id == current_id && connected && local_enabled;
        let (wire_color, width) = map_route_wire(in_use, p);
        wires = wires.stroke_svg(&d, width, LineCap::Round, wire_color);
    }

    let client_selected = selected_id == Some(client_node.id.as_str());
    let client_card = row()
        .key("env-map-node-0")
        .absolute(client_x, mid_y - client_h / 2.0)
        .w(client_w)
        .h(client_h)
        .px(14.0)
        .gap(8.0)
        .items_center()
        .radius(client_h / 2.0)
        .border(
            1.0,
            if client_selected {
                p.accent
            } else {
                p.control_border
            },
        )
        .fill(p.selected)
        .role("button")
        .label(client_node.label.clone())
        .on_press(|s: &mut AppState, _: &mut Tx| {
            s.env_map_selected = Some("client".to_owned());
        })
        .child(icon(&icons::APP_WINDOW, 16.0).color(p.icon_muted))
        .child(
            text(client_node.label.clone())
                .font(crate::theme::ui_font(TextStyle::new(12.0, 600.0), false))
                .color(p.fg)
                .selectable(true)
                .selection_color(selection_color(p)),
        );

    let mut cards = Vec::new();
    for (idx, node) in env_nodes.iter().enumerate() {
        let y = env_top + idx as f32 * (env_h + env_gap);
        let id = node.id.clone();
        let is_selected = selected_id == Some(node.id.as_str());
        cards.push(
            row()
                .key(format!("env-map-node-{}", idx + 1))
                .absolute(env_x, y)
                .w(env_w)
                .h(env_h)
                .px(10.0)
                .gap(8.0)
                .items_center()
                .radius(8.0)
                .border(
                    1.0,
                    if is_selected {
                        p.accent
                    } else {
                        p.control_border
                    },
                )
                .fill(p.selected)
                .opacity(if matches[idx] { 1.0 } else { 0.35 })
                .role("button")
                .label(node.label.clone())
                .on_press(move |s: &mut AppState, _: &mut Tx| {
                    s.env_map_selected = Some(id.clone());
                })
                .child(
                    el().w(24.0)
                        .h(24.0)
                        .radius(6.0)
                        .fill(p.surface_raised)
                        .center()
                        .child(icon(node.kind.icon(), 14.0).color(p.icon_muted)),
                )
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .gap(2.0)
                        .child(
                            text(node.label.clone())
                                .font(crate::theme::ui_font(TextStyle::new(12.0, 600.0), false))
                                .color(p.fg)
                                .selectable(true)
                                .selection_color(selection_color(p)),
                        )
                        .child(
                            text(node.subtitle.clone())
                                .font(crate::theme::ui_font(TextStyle::new(11.0, 400.0), false))
                                .color(p.muted)
                                .selectable(true)
                                .selection_color(selection_color(p)),
                        ),
                ),
        );
    }

    let mut toolbar = row()
        .key("env-map-toolbar")
        .w_full()
        .min_h(32.0)
        .px(12.0)
        .py(6.0)
        .gap(12.0)
        .items_center()
        .border_sides([0.0, 0.0, 1.0, 0.0], p.divider)
        .fill(p.card)
        .child(
            row()
                .key("env-map-search-row")
                .w(192.0)
                .h(26.0)
                .px(8.0)
                .gap(6.0)
                .radius(6.0)
                .center()
                .border(1.0, p.control_border)
                .child(icon(&icons::SEARCH, 14.0).color(p.icon_muted))
                .child(
                    text_input(&s.env_map_query, TextStyle::new(12.0, 400.0))
                        .key("env-map-search")
                        .single_line()
                        .grow(1.0)
                        .min_w(0.0)
                        .color(p.fg)
                        .placeholder("Find a machine", p.icon_muted)
                        .label("Find a machine on the map")
                        .on_edit(|s: &mut AppState| &mut s.env_map_query),
                ),
        );
    if let Some(status) = search_status {
        toolbar = toolbar.child(
            text(status)
                .font(crate::theme::ui_font(ROW_DESC, false))
                .color(p.muted)
                .selectable(true)
                .selection_color(selection_color(p)),
        );
    }
    // `EnvironmentsMap.tsx:960-1015`：问号按钮左侧是 `Link several…` 按钮，
    // 有可链接环境时显示；问号按钮打开 `How to use the map` 说明气泡。
    toolbar = toolbar
        .child(el().grow(1.0))
        .child(
            row()
                .key("env-map-link-several")
                .h(24.0)
                .px(9.0)
                .radius(6.0)
                .center()
                .hover(p.hover)
                .border(1.0, p.control_border)
                .role("button")
                .label("Link several…")
                .on_press(|s: &mut AppState, _: &mut Tx| {
                    s.env_map_help_open = false;
                })
                .child(
                    text("Link several…")
                        .font(crate::theme::ui_font(type_::LABEL, false))
                        .color(p.fg)
                        .selectable(true)
                        .selection_color(selection_color(p)),
                ),
        )
        .child(
            row()
                .key("env-map-help")
                .w(22.0)
                .h(22.0)
                .radius(5.0)
                .center()
                .hover(p.hover)
                .role("button")
                .label("How to use the map")
                .on_press(|s: &mut AppState, _: &mut Tx| {
                    s.env_map_help_open = !s.env_map_help_open;
                })
                .child(icon(&icons::CIRCLE_HELP, 14.0).color(p.icon_muted)),
        );
    let help_popover = if s.env_map_help_open {
        Some(
            col()
                .key("env-map-help-popover")
                .absolute(SETTINGS_PAGE_W - 220.0, 38.0)
                .w(208.0)
                .px(12.0)
                .py(10.0)
                .gap(6.0)
                .radius(8.0)
                .border(1.0, p.control_border)
                .fill(p.hover)
                .child(
                    text("Select a machine to manage it.")
                        .font(crate::theme::ui_font(ROW_DESC, false))
                        .max_w(184.0)
                        .wrap()
                        .color(p.muted)
                        .selectable(true)
                        .selection_color(selection_color(p)),
                )
                .child(
                    text("Shift-click or Shift-drag to select several")
                        .font(crate::theme::ui_font(ROW_DESC, false))
                        .max_w(184.0)
                        .wrap()
                        .color(p.muted)
                        .selectable(true)
                        .selection_color(selection_color(p)),
                )
                .child(
                    text("A link reaches one machine and stops there.")
                        .font(crate::theme::ui_font(ROW_DESC, false))
                        .max_w(184.0)
                        .wrap()
                        .color(p.muted)
                        .selectable(true)
                        .selection_color(selection_color(p)),
                ),
        )
    } else {
        None
    };

    // `COLUMN_TITLES`：标题与各自列左缘对齐，位于节点左上方；
    // `Linked machines` 仅在有 target 列时出现（当前模型尚无 link target 节点）。
    let column_titles = el()
        .key("env-map-columns")
        .absolute(0.0, 0.0)
        .w(canvas_w)
        .h(canvas_h)
        .child(
            text("This app")
                .key("env-map-col-client")
                .font(crate::theme::ui_font(TextStyle::new(11.0, 500.0), false))
                .color(p.muted)
                .absolute(client_x, top)
                .selectable(true)
                .selection_color(selection_color(p)),
        )
        .child(
            text("Environments")
                .key("env-map-col-environments")
                .font(crate::theme::ui_font(TextStyle::new(11.0, 500.0), false))
                .color(p.muted)
                .absolute(env_x, top)
                .selectable(true)
                .selection_color(selection_color(p)),
        );

    let map_canvas = el()
        .key("env-map-canvas")
        .w_full()
        .h(canvas_h)
        .fill(p.bg)
        .child(column_titles)
        .child(
            canvas(wires)
                .key("env-map-wires")
                .absolute(0.0, 0.0)
                .w(canvas_w)
                .h(canvas_h),
        )
        .child(client_card)
        .children(cards);

    // `FleetDetails`：未选中节点时显示 `FleetSummary`；选中时复用统一的 `EnvironmentRow`
    // 身份行（不手写第二套机器卡片）。
    let details_body = if let Some(selected_node) = selected_entry.as_ref() {
        environment_row(
            EnvironmentRowData {
                key: "env-map-details-row".to_owned(),
                environment_id: &selected_node.id,
                kind: selected_node.kind,
                label: &selected_node.label,
                subtitle: if selected_node.client {
                    "This app"
                } else {
                    &selected_node.subtitle
                },
                enabled: true,
                saved_actions: false,
                pinned: false,
                active: false,
            },
            p,
        )
    } else {
        row()
            .key("env-map-summary")
            .w_full()
            .px(16.0)
            .py(12.0)
            .child(
                text(summary)
                    .font(crate::theme::ui_font(ROW_TITLE, false))
                    .color(p.fg)
                    .selectable(true)
                    .selection_color(selection_color(p)),
            )
    };
    let details = col()
        .key("env-map-details")
        .w_full()
        .min_h(80.0)
        .border_sides([1.0, 0.0, 0.0, 0.0], p.divider)
        .child(details_body);

    col()
        .key("environments-map")
        .w_full()
        .child(toolbar)
        .child(map_canvas)
        .child(map_legend_bar(s, p))
        .child(details)
        .children(help_popover)
}

/// `EnvironmentsMap.tsx:1075-1109`：画布下方（不覆盖画布）的图例与缩放按钮组。
/// 左侧 `FleetLegend` 说明路线颜色/线型，右侧 `Zoom out` / `Zoom in` / `Fit the map to view`。
fn map_legend_bar(_s: &AppState, p: Palette) -> El {
    let legend_item = |key: &str, label: &str, stroke: Color, width: f32, dash: &[f32]| {
        let style = StrokeStyle::new()
            .with_cap(LineCap::Round)
            .with_dash_array(dash);
        row()
            .key(key)
            .gap(6.0)
            .items_center()
            .child(
                canvas(Shape::new().stroke_svg_styled("M0 2H18", width, &style, stroke))
                    .w(18.0)
                    .h(4.0),
            )
            .child(
                text(label.to_owned())
                    .font(crate::theme::ui_font(TextStyle::new(10.0, 400.0), false))
                    .color(p.muted)
                    .selectable(true)
                    .selection_color(selection_color(p)),
            )
    };
    let legend = row()
        .key("env-map-legend")
        .gap(12.0)
        .items_center()
        .child(legend_item(
            "env-map-legend-in-use",
            "In use",
            p.success,
            2.0,
            &[],
        ))
        .child(legend_item(
            "env-map-legend-standby",
            "Standby",
            p.muted.alpha(0.6),
            1.0,
            &[],
        ))
        .child(legend_item(
            "env-map-legend-offline",
            "Offline",
            p.muted.alpha(0.6),
            1.0,
            &[4.0, 4.0],
        ))
        .child(
            row()
                .key("env-map-legend-link")
                .gap(6.0)
                .items_center()
                .child(
                    canvas(Shape::new().fill_svg("M0 3L22 0.5V5.5Z", p.fg.alpha(0.7)))
                        .w(22.0)
                        .h(6.0),
                )
                .child(
                    text("Link".to_owned())
                        .font(crate::theme::ui_font(TextStyle::new(10.0, 400.0), false))
                        .color(p.muted)
                        .selectable(true)
                        .selection_color(selection_color(p)),
                ),
        );

    let zoom_btn =
        |key: &str, label: &str, glyph: &'static rune::Icon, action: fn(&mut AppState)| {
            row()
                .key(key)
                .w(22.0)
                .h(22.0)
                .radius(5.0)
                .center()
                .hover(p.hover)
                .role("button")
                .label(label)
                .on_press(move |s: &mut AppState, _: &mut Tx| action(s))
                .child(icon(glyph, 13.0).color(p.icon_muted))
        };
    let controls = row()
        .key("env-map-zoom-controls")
        .gap(2.0)
        .px(2.0)
        .py(2.0)
        .radius(8.0)
        .border(1.0, p.control_border.alpha(0.6))
        .fill(p.surface_overlay.alpha(0.9))
        .child(zoom_btn(
            "env-map-zoom-out",
            "Zoom out",
            &icons::MINUS,
            |s| s.env_map_zoom = (s.env_map_zoom * 0.8).clamp(0.5, 2.0),
        ))
        .child(zoom_btn("env-map-zoom-in", "Zoom in", &icons::PLUS, |s| {
            s.env_map_zoom = (s.env_map_zoom * 1.25).clamp(0.5, 2.0)
        }))
        .child(zoom_btn(
            "env-map-zoom-fit",
            "Fit the map to view",
            &icons::MAXIMIZE,
            |s| s.env_map_zoom = 1.0,
        ));

    row()
        .key("env-map-footer")
        .w_full()
        .px(12.0)
        .py(4.0)
        .gap(12.0)
        .items_center()
        .fill(p.bg.alpha(0.5))
        .child(legend)
        .child(el().grow(1.0))
        .child(controls)
}

/// t3code `LocalEnvironmentSetting` 行说明文案（按开关状态切换）。
fn local_env_description(enabled: bool) -> &'static str {
    if enabled {
        "Run agents on this computer. Turn off to use T3 Code only with remote environments."
    } else {
        "Turned off. Agents only run in remote environments."
    }
}

/// t3code `LocalEnvironmentSetting` 确认弹窗文案：(标题, 描述, 确认按钮)。
fn local_env_confirm_copy(enabled: bool) -> (&'static str, &'static str, &'static str) {
    if enabled {
        (
            "Turn off local environment?",
            "T3 Code will restart without running a server on this computer. Any agents and terminals running here will stop, and other devices will no longer be able to connect to this computer. Your projects, history, and remote environments are unaffected.",
            "Restart and turn off",
        )
    } else {
        (
            "Turn on local environment?",
            "T3 Code will restart and start running a server on this computer again.",
            "Restart and turn on",
        )
    }
}

/// t3code `LocalEnvironmentSetting`（`ConnectionsSettings.tsx:1623` 的 `This app` 区块）：
/// `Local environment` 行 + Switch，切换先弹出 `AlertDialog` 确认。
fn local_environment_section(s: &AppState, p: Palette) -> El {
    let enabled = s.local_environment_enabled;
    let description = local_env_description(enabled);
    let control = switch_el_default(
        "local-environment-switch".to_owned(),
        "Local environment",
        enabled,
        p,
        |s: &mut AppState, _: &mut Tx| {
            s.local_env_confirm_open = true;
        },
    );
    settings_section(
        "this-app",
        "This app",
        None,
        vec![settings_row(
            "local-environment",
            "Local environment",
            description,
            None,
            Some(control),
            p,
        )],
        p,
    )
}

/// t3code `ConnectionsSettings` 的 Environments 视图：`max-w-4xl` 居中页面 +
/// `This app` 区块 + `SettingsSection("Environments")` + 折叠的 Load balancing / Pull request sharing。
fn environments_page(s: &AppState, p: Palette) -> El {
    let connected = s.rx.is_some();
    let current_id = s.server_info.environment_id.clone();
    let add_action = row()
        .key("env-add-action")
        .h(28.0)
        .px(8.0)
        .gap(6.0)
        .radius(6.0)
        .center()
        .hover(p.hover)
        .role("button")
        .label("Add environment")
        .on_press(|s: &mut AppState, _: &mut Tx| s.env_add_open = !s.env_add_open)
        .child(icon(&icons::PLUS, 14.0).color(p.fg))
        .child(
            text("Add environment")
                .font(crate::theme::ui_font(type_::LABEL, false))
                .color(p.fg)
                .selectable(true)
                .selection_color(selection_color(p)),
        );

    // 对齐 `orderPinnedEnvironmentsFirst`：Pinned 在前，Other environments 在后。
    let mut targets = s.env_catalog.targets.clone();
    targets.sort_by(|a, b| {
        s.env_catalog
            .is_pinned(&b.environment_id)
            .cmp(&s.env_catalog.is_pinned(&a.environment_id))
    });
    let has_pinned = targets
        .iter()
        .any(|t| s.env_catalog.is_pinned(&t.environment_id));
    // `ConnectionsSettings.tsx`：只有存在 pinned 环境时才显示 `Pinned` / `Other environments`
    // 分组标题；全未 pinned 时直接展示所有行，不显示任何分组标题。
    let mut rows: Vec<El> = Vec::new();
    if has_pinned {
        rows.push(env_group_heading("env-pinned-heading", "Pinned", p));
    }
    for (idx, target) in targets.iter().enumerate() {
        let pinned = s.env_catalog.is_pinned(&target.environment_id);
        let enabled = s.env_catalog.is_enabled(&target.environment_id);
        if idx > 0
            && has_pinned
            && pinned != s.env_catalog.is_pinned(&targets[idx - 1].environment_id)
            && !pinned
        {
            rows.push(env_group_heading(
                "env-other-heading",
                "Other environments",
                p,
            ));
        }
        let is_current = target.environment_id == current_id;
        let enabled_label = if enabled { "Connected" } else { "Switched off" };
        let subtitle = if is_current {
            format!("This machine · {enabled_label}")
        } else {
            format!("Remote link · {enabled_label}")
        };
        let key = format!("env-row-{idx}");
        rows.push(environment_row(
            EnvironmentRowData {
                key,
                environment_id: &target.environment_id,
                kind: if is_current {
                    s.server_info.machine_kind
                } else {
                    EnvironmentKind::Server
                },
                label: &target.label,
                subtitle: &subtitle,
                enabled,
                saved_actions: true,
                pinned,
                active: is_current && connected && enabled,
            },
            p,
        ));
    }
    if targets.is_empty() {
        rows.push(environment_row(
            EnvironmentRowData {
                key: "env-row-current".to_owned(),
                environment_id: &current_id,
                kind: if connected {
                    s.server_info.machine_kind
                } else {
                    EnvironmentKind::Server
                },
                label: &info_label(s),
                subtitle: if connected {
                    "This machine · Connected"
                } else {
                    "Remote link · Disconnected"
                },
                enabled: true,
                saved_actions: true,
                pinned: true,
                active: connected,
            },
            p,
        ));
    }

    // Map 与 List 共用同一个 `SettingsSection` 标题行（titleAction = Map/List，
    // headerAction = Add environment），只替换 section 的内容体。
    let env_section = settings_section_with_title_action(
        "env-section",
        "Environments",
        Some(environments_view_toggle(s, p)),
        Some(add_action),
        match s.env_view {
            EnvironmentsView::Map => vec![environments_map(s, p)],
            EnvironmentsView::List => rows,
        },
        p,
    );
    let mut page = col()
        .key("env-page")
        .w(SETTINGS_PAGE_W)
        .gap(32.0)
        .child(local_environment_section(s, p))
        .child(env_section);

    if s.env_add_open {
        let mut add_rows = vec![
            env_add_dialog_inputs(s, p),
            settings_row(
                "env-add-actions",
                "Connection",
                "Pair another environment to this client.",
                None,
                Some(env_action_button(
                    "env-add-submit",
                    "Add environment",
                    p,
                    |s: &mut AppState, _: &mut Tx| match environments::pair_remote_host(
                        &s.env_host.text,
                        &s.env_pairing_code.text,
                    ) {
                        Ok(result) => {
                            let is_first = s.env_catalog.targets.is_empty();
                            s.env_catalog.upsert_target(environments::StoredTarget {
                                environment_id: result.environment_id.clone(),
                                label: result.label,
                                http_base_url: result.http_base_url,
                            });
                            if is_first {
                                s.env_catalog.set_pinned(&result.environment_id, true);
                            }
                            persist_env_catalog(s);
                            s.env_add_open = false;
                            s.env_error.clear();
                            s.env_host.text.clear();
                            s.env_pairing_code.text.clear();
                        }
                        Err(error) => s.env_error = error,
                    },
                )),
                p,
            ),
            settings_row(
                "env-add-connect-row",
                "Current server",
                "Reconnect to the configured t3code server.",
                None,
                Some(env_action_button(
                    "settings-connect",
                    "Connect",
                    p,
                    |s: &mut AppState, _: &mut Tx| connect(s),
                )),
                p,
            ),
        ];
        if !s.env_error.is_empty() {
            add_rows.push(
                row().key("env-add-error").w_full().px(16.0).py(8.0).child(
                    text(s.env_error.clone())
                        .font(crate::theme::ui_font(type_::LABEL, false))
                        .color(p.destructive)
                        .selectable(true)
                        .selection_color(selection_color(p)),
                ),
            );
        }
        page = page.child(settings_section(
            "env-add-section",
            "Add Environment",
            None,
            add_rows,
            p,
        ));
    }

    if let Some(rename_id) = s.env_rename_id.clone() {
        page = page.child(settings_section(
            "env-rename-section",
            "Rename environment",
            None,
            vec![settings_row(
                "env-rename-row",
                "Name",
                "The name shown for this environment.",
                None,
                Some(
                    row()
                        .gap(8.0)
                        .child(
                            text_input(&s.env_rename, TextStyle::new(13.0, 400.0))
                                .key("env-rename-input")
                                .single_line()
                                .w(220.0)
                                .color(p.fg)
                                .label("Name")
                                .on_edit(|s: &mut AppState| &mut s.env_rename),
                        )
                        .child(env_action_button(
                            "env-rename-save",
                            "Save",
                            p,
                            move |s: &mut AppState, _: &mut Tx| {
                                let name = s.env_rename.text.trim().to_owned();
                                if !name.is_empty()
                                    && let Some(target) = s
                                        .env_catalog
                                        .targets
                                        .iter_mut()
                                        .find(|t| t.environment_id == rename_id)
                                {
                                    target.label = name;
                                    persist_env_catalog(s);
                                }
                                s.env_rename_id = None;
                            },
                        )),
                ),
                p,
            )],
            p,
        ));
    }

    // t3code `LoadBalancingSettings`：折叠标题行右侧常驻 Switch，
    // 展开后是 12px 说明段 + 每个环境的 `EnvironmentRow`（偏好 Select）。
    let lb_enabled = s.env_client_settings.load_balancing_enabled;
    let lb_summary = if lb_enabled { "On" } else { "Off" };
    let lb_control = switch_el_default(
        "env-load-balancing-switch".to_owned(),
        "Automatically balance load",
        lb_enabled,
        p,
        |s: &mut AppState, _: &mut Tx| {
            s.env_client_settings.load_balancing_enabled =
                !s.env_client_settings.load_balancing_enabled;
            persist_client_settings(s);
        },
    );
    let lb_body = if s.env_load_balancing_open {
        let mut lb_rows: Vec<El> = vec![
            row()
                .key("env-load-balancing-description")
                .w_full()
                .px(16.0)
                .py(10.0)
                .child(
                    text(
                        "New threads in shared projects start on the machine with the most free CPU and memory, weighted by each machine's preference."
                            .to_owned(),
                    )
                    .font(crate::theme::ui_font(ROW_DESC, false))
                    .color(p.muted)
                    .max_w(SETTINGS_PAGE_W - 32.0)
                    .wrap()
                    .selectable(true)
                    .selection_color(selection_color(p)),
                ),
        ];
        for (idx, target) in targets.iter().enumerate() {
            let weight = s.env_client_settings.weight_for(&target.environment_id);
            let id = target.environment_id.clone();
            lb_rows.push(
                environment_row(
                    EnvironmentRowData {
                        key: format!("env-lb-row-{idx}"),
                        environment_id: &target.environment_id,
                        kind: if target.environment_id == current_id {
                            s.server_info.machine_kind
                        } else {
                            EnvironmentKind::Server
                        },
                        label: &target.label,
                        subtitle: if target.environment_id == current_id {
                            "This machine"
                        } else {
                            "Remote link"
                        },
                        enabled: true,
                        saved_actions: false,
                        pinned: false,
                        active: false,
                    },
                    p,
                )
                .child(env_action_button(
                    &format!("env-lb-cycle-{idx}"),
                    environments::load_preference_label(weight),
                    p,
                    move |s: &mut AppState, _: &mut Tx| {
                        let current = s.env_client_settings.weight_for(&id);
                        let pos = LOAD_PREFERENCE_VALUES
                            .iter()
                            .position(|w| *w == current)
                            .unwrap_or(1);
                        let next = LOAD_PREFERENCE_VALUES[(pos + 1) % LOAD_PREFERENCE_VALUES.len()];
                        s.env_client_settings.set_weight(&id, next);
                        persist_client_settings(s);
                    },
                )),
            );
        }
        Some(
            lb_rows
                .into_iter()
                .fold(col().key("env-load-balancing-body").w_full(), |c, r| {
                    c.child(r)
                }),
        )
    } else {
        None
    };
    page = page.child(folded_settings_section(
        "env-load-balancing",
        "Load balancing",
        lb_summary,
        p,
        |s: &mut AppState, _: &mut Tx| {
            s.env_load_balancing_open = !s.env_load_balancing_open;
        },
        Some(lb_control),
        lb_body,
    ));

    // t3code `PullRequestRoutingSettings`：折叠标题 + 摘要，展开后是说明段 +
    // 每个环境的 `EnvironmentRow`（权限 Select）。
    let mut pr_summary = "Off".to_owned();
    for target in &targets {
        let perm = s.env_catalog.pr_permission(&target.environment_id);
        if perm != "off" {
            pr_summary = if perm == "read-write" {
                format!("{} read and act", target.label)
            } else {
                format!("{} read PRs", target.label)
            };
            break;
        }
    }
    let pr_body = if s.env_pr_routing_open {
        let mut pr_rows: Vec<El> = vec![
            row()
                .key("env-pr-routing-description")
                .w_full()
                .px(16.0)
                .py(10.0)
                .child(
                    text(
                        "Machines you trust here can read PR data through each other's source control access. Enable both machines. Read and act may use broader permissions than the machine that owns them. This applies only to this device."
                            .to_owned(),
                    )
                    .font(crate::theme::ui_font(ROW_DESC, false))
                    .color(p.muted)
                    .max_w(SETTINGS_PAGE_W - 32.0)
                    .wrap()
                    .selectable(true)
                    .selection_color(selection_color(p)),
                ),
        ];
        for (idx, target) in targets.iter().enumerate() {
            let perm = s
                .env_catalog
                .pr_permission(&target.environment_id)
                .to_owned();
            let id = target.environment_id.clone();
            let label = match perm.as_str() {
                "read" => "Read PRs",
                "read-write" => "Read and act",
                _ => "Off",
            };
            let subtitle = if target.environment_id == current_id {
                "This machine"
            } else {
                "Remote link"
            };
            pr_rows.push(
                environment_row(
                    EnvironmentRowData {
                        key: format!("env-pr-row-{idx}"),
                        environment_id: &target.environment_id,
                        kind: if target.environment_id == current_id {
                            s.server_info.machine_kind
                        } else {
                            EnvironmentKind::Server
                        },
                        label: &target.label,
                        subtitle,
                        enabled: true,
                        saved_actions: false,
                        pinned: false,
                        active: false,
                    },
                    p,
                )
                .child(env_action_button(
                    &format!("env-pr-cycle-{idx}"),
                    label,
                    p,
                    move |s: &mut AppState, _: &mut Tx| {
                        let next = match s.env_catalog.pr_permission(&id) {
                            "off" => "read",
                            "read" => "read-write",
                            _ => "off",
                        };
                        s.env_catalog.set_pr_permission(&id, next);
                        persist_env_catalog(s);
                    },
                )),
            );
        }
        Some(
            pr_rows
                .into_iter()
                .fold(col().key("env-pr-routing-body").w_full(), |c, r| c.child(r)),
        )
    } else {
        None
    };
    page = page.child(folded_settings_section(
        "env-pr-routing",
        "Pull request sharing",
        &pr_summary,
        p,
        |s: &mut AppState, _: &mut Tx| {
            s.env_pr_routing_open = !s.env_pr_routing_open;
        },
        None,
        pr_body,
    ));

    settings_page_container("env-page", page)
}

/// t3code `/settings/access`（`Sharing & access`）：`Clients` + `Settings` 两个
/// `SettingsSection`；访问授权与设备配对相关控制都在此页，而不是 Environments。
fn sharing_access_page(s: &AppState, p: Palette) -> El {
    let current_label = info_label(s);
    let clients_action = row()
        .key("access-create-link")
        .h(28.0)
        .px(10.0)
        .gap(6.0)
        .radius(6.0)
        .center()
        .hover(p.hover)
        .role("button")
        .label("Create link")
        .on_press(|s: &mut AppState, _: &mut Tx| {
            s.settings_section = SettingsSection::Environments;
            s.env_add_open = true;
        })
        .child(icon(&icons::PLUS, 14.0).color(p.fg))
        .child(
            text("Create link")
                .font(crate::theme::ui_font(type_::LABEL, false))
                .color(p.fg)
                .selectable(true)
                .selection_color(selection_color(p)),
        );

    let page = col()
        .key("access-page")
        .w(SETTINGS_PAGE_W)
        .gap(32.0)
        .child(settings_section(
            "access-clients-section",
            "Clients",
            Some(clients_action),
            vec![
                setting_row(
                    "This client",
                    "Every device and browser that can connect, and when each environment last saw it.",
                    &current_label,
                    p,
                ),
                settings_row(
                    "access-connect-row",
                    "Pairing",
                    "Pair another environment or device to share access.",
                    None,
                    Some(env_action_button(
                        "access-pair-device",
                        "Pair device",
                        p,
                        |s: &mut AppState, _: &mut Tx| {
                            s.settings_section = SettingsSection::Environments;
                            s.env_add_open = true;
                        },
                    )),
                    p,
                ),
            ],
            p,
        ))
        .child(settings_section(
            "access-settings-section",
            "Settings",
            None,
            vec![
                setting_row(
                    "Require device approval",
                    "Devices that sign in to your T3 Connect account wait until someone already connected approves them.",
                    "Off",
                    p,
                ),
                setting_row(
                    "Preview tunnel",
                    "Lets other devices open an environment's local servers. Off: browser tabs stream from it instead.",
                    "Off",
                    p,
                ),
                setting_row(
                    "Publish agent activity",
                    "Sends activity to mobile notifications and Live Activities. Works without T3 Connect.",
                    "Off",
                    p,
                ),
            ],
            p,
        ));
    settings_page_container("access-page", page)
}

fn info_label(s: &AppState) -> String {
    if s.server_info.label.is_empty() {
        "This machine".to_owned()
    } else {
        s.server_info.label.clone()
    }
}

fn env_group_heading(key: &'static str, title: &'static str, p: Palette) -> El {
    row()
        .key(key)
        .w_full()
        .px(16.0)
        .py(6.0)
        .fill(p.hover)
        .child(
            text(title.to_owned())
                .font(crate::theme::ui_font(GROUP_HEADING, false))
                .color(p.muted)
                .selectable(true)
                .selection_color(selection_color(p)),
        )
}
fn env_add_dialog_inputs(s: &AppState, p: Palette) -> El {
    col()
        .key("env-add-fields")
        .w_full()
        .gap(6.0)
        .child(
            row()
                .key("env-add-field-row")
                .w_full()
                .gap(12.0)
                .child(col().grow(1.0).min_w(0.0).child(env_text_field(
                    "env-host-input",
                    "Host",
                    "backend.example.com",
                    &s.env_host,
                    p,
                )))
                .child(col().w(160.0).child(env_text_field(
                    "env-pairing-input",
                    "Pairing code",
                    "PAIRCODE",
                    &s.env_pairing_code,
                    p,
                ))),
        )
        .child(
            text("Paste a full pairing URL here to fill both fields automatically.")
                .font(crate::theme::ui_font(TextStyle::new(10.0, 400.0), false))
                .color(p.muted)
                .selectable(true)
                .selection_color(selection_color(p)),
        )
}

/// t3code `LocalEnvironmentSetting` 的确认弹窗（`AlertDialog`）：
/// 标题/描述按当前开关状态切换，底部 Cancel + `Restart and turn off/on`。
/// 确认后更新本机偏好并持久化（headless 不落盘）；当前原生客户端没有 Electron 的
/// 本地 server 重启流程，因此只切换并保存本地环境开关状态。
fn local_env_confirm_dialog(s: &AppState, layer: &mut Vec<El>) {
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
                .font(crate::theme::ui_font(TextStyle::new(20.0, 600.0), false))
                .color(p.fg)
                .wrap()
                .selectable(true)
                .selection_color(selection_color(p)),
        )
        .child(
            text(description.to_owned())
                .key("local-env-confirm-description")
                .font(crate::theme::ui_font(TextStyle::new(14.0, 400.0), false))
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
                .font(crate::theme::ui_font(TextStyle::new(14.0, 500.0), false))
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
                .font(crate::theme::ui_font(TextStyle::new(14.0, 500.0), false))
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
fn resolve_environment_machine_kind(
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

#[cfg(test)]
mod tests {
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
