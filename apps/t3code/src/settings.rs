//! 设置页：对齐 t3code v0.1.18 `SettingsSidebarNav` / `AppRouteModal` 的分组导航与模态框。
//!
//! 导航包含 Labs、底部登录入口，右侧内容文字可选中复制；
//! 模态遮罩对齐 `dialog-backdrop` 的 64% 暗色 + `blur(4px)`。

use rune::tok::type_;
use rune::{Color, El, TextEdit, TextStyle, Tx, col, el, icon, row, text, text_input};
use rune_kit::headless;

use crate::icons;
use crate::{AppState, color, connect, restore_device_defaults, set_interface_font_size};
use t3_contracts::ServerConfig;

/// 设置内容区 879pt 内按 t3code `WorkspacePageContainer` 的左右 24pt 留白居中，
/// 页面可用宽度 831pt（大窗口下由 `max-w-4xl` = 896pt 封顶）。
const SETTINGS_PAGE_W: f32 = 831.0;

/// t3code `SettingsSidebarNav`: `w-60` = 15rem = 240pt。
pub const SETTINGS_NAV_W: f32 = 240.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingsSection {
    General,
    Appearance,
    Environments,
    Diagnostics,
    Labs,
    About,
}

impl SettingsSection {
    fn id(self) -> &'static str {
        match self {
            Self::General => "general",
            Self::Appearance => "appearance",
            Self::Environments => "connections",
            Self::Diagnostics => "diagnostics",
            Self::Labs => "labs",
            Self::About => "about",
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::General => "General",
            Self::Appearance => "Appearance",
            Self::Environments => "Environments",
            Self::Diagnostics => "Diagnostics",
            Self::Labs => "Labs",
            Self::About => "About",
        }
    }

    fn icon(self) -> &'static rune::Icon {
        match self {
            Self::General => &icons::SETTINGS,
            Self::Appearance => &icons::PALETTE,
            Self::Environments => &icons::SERVER,
            Self::Diagnostics => &icons::WRENCH,
            Self::Labs => &icons::FLASK_CONICAL,
            Self::About => &icons::INFO,
        }
    }

    fn search_terms(self) -> &'static str {
        match self {
            Self::General => "general sidebar language width show columns layout",
            Self::Appearance => "appearance theme dark accent color interface",
            Self::Environments => "connections environments server url label environment id",
            Self::Diagnostics => {
                "diagnostics maintenance status version platform protocol socket hostname cwd workspace client"
            }
            Self::Labs => "labs experimental features beta preview flask",
            Self::About => "about version compatibility runtime release",
        }
    }
}

/// 对齐 t3code `settingsNavGroups`：Preferences（无标题）→ Connections → More（无标题）。
/// More 中的顺序为 Diagnostics → Labs → About。
const NAV_GROUPS: &[(Option<&str>, &[SettingsSection])] = &[
    (
        None,
        &[SettingsSection::General, SettingsSection::Appearance],
    ),
    (Some("Connections"), &[SettingsSection::Environments]),
    (
        None,
        &[
            SettingsSection::Diagnostics,
            SettingsSection::Labs,
            SettingsSection::About,
        ],
    ),
];

/// 设置页配色（对齐 t3code v0.1.18 深色主题与侧边栏 token）。
#[derive(Clone, Copy)]
struct Palette {
    bg: Color,
    nav: Color,
    divider: Color,
    fg: Color,
    muted: Color,
    icon_muted: Color,
    hover: Color,
    selected: Color,
    card: Color,
    accent: Color,
}

fn palette() -> Palette {
    Palette {
        bg: color("#0a0a0a"),
        nav: color("#000000"),
        divider: color("#141414"),
        fg: color("#f1f3f7"),
        muted: color("#a3a3a3"),
        icon_muted: color("#8a8a8a"),
        hover: color("#141414"),
        selected: color("#111111"),
        card: color("#0d0d0d"),
        accent: color("#346bf1"),
    }
}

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
    s.settings_search.set_caret(0);
}

pub fn close(s: &mut AppState) {
    s.settings_open = false;
    s.settings_search.text.clear();
    s.settings_search.set_caret(0);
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
        .child(icon(section.icon(), 16.0).color(if selected { p.fg } else { p.icon_muted }))
        .child(
            text(label)
                .font(type_::BODY)
                .color(if selected { p.fg } else { p.muted })
                .selectable(true),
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
                .font(type_::BODY)
                .color(p.muted)
                .selectable(true),
        )
}

/// 设置页左侧导航：顶部搜索框 + 分组列表 + 底部登录入口。
fn settings_nav(s: &AppState, p: Palette) -> El {
    let query = s.settings_search.text.to_lowercase();
    let mut nav_list = col()
        .key("settings-nav-list")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(8.0);

    let mut search = row()
        .w_full()
        .h(32.0)
        .px(8.0)
        .gap(6.0)
        .radius(6.0)
        .items_center()
        .fill(color("#111111"))
        .child(icon(&icons::SEARCH, 14.0).color(p.icon_muted))
        .child(
            text_input(&s.settings_search, TextStyle::new(13.0, 400.0))
                .key("settings-search")
                .single_line()
                .grow(1.0)
                .color(p.fg)
                .placeholder("Search", p.muted)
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
                .label("清除搜索")
                .on_press(|s: &mut AppState, _: &mut Tx| {
                    s.settings_search.text.clear();
                    s.settings_search.set_caret(0);
                })
                .child(icon(&icons::X, 12.0).color(p.muted)),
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
        if let Some(title) = heading {
            nav_list = nav_list.child(
                text(*title)
                    .key(format!("settings-nav-group-{group_idx}"))
                    .font(type_::LABEL)
                    .color(p.muted.alpha(0.7))
                    .pl(8.0)
                    .selectable(true),
            );
        } else {
            nav_list = nav_list.child(
                text("")
                    .key(format!("settings-nav-group-{group_idx}"))
                    .font(type_::LABEL)
                    .color(p.muted),
            );
        }
        for section in visible {
            let selected = s.settings_section == section;
            nav_list = nav_list.child(nav_button(
                format!("settings-nav-{}", section.id()),
                section,
                section.label().to_owned(),
                selected,
                p,
            ));
        }
    }
    if found == 0 {
        nav_list = nav_list.child(
            text("No settings found")
                .key("settings-nav-empty")
                .font(type_::BODY)
                .color(p.muted)
                .pl(8.0)
                .selectable(true),
        );
    }
    col()
        .key("settings-nav")
        .w(SETTINGS_NAV_W)
        .h_full()
        .fill(p.nav)
        .px(8.0)
        .py(8.0)
        .gap(8.0)
        .child(
            nav_list
                .scroll(rune::ScrollSpec {
                    stick_bottom: false,
                })
                .selection_group(true),
        )
        .child(settings_nav_footer(p))
}

/// t3code `SettingsGroup`：`rounded-xl border border-border/60 bg-card/40`，
/// 行间用 1px `border-border/50` 分隔，而不是每张卡片独立描边。
fn settings_group(key: &str, rows: Vec<El>, p: Palette) -> El {
    let mut group = col()
        .key(key)
        .w_full()
        .radius(12.0)
        .border(1.0, color("#262626"))
        .fill(color("#0d0d0d"))
        .selection_group(true);
    for (idx, item) in rows.into_iter().enumerate() {
        if idx > 0 {
            group = group.child(el().w_full().h(1.0).fill(p.divider));
        }
        group = group.child(item);
    }
    group
}

/// t3code `SettingsSection`：16px 半粗标题（含 titleAction / headerAction），
/// 下方是带圆角边框的 `SettingsGroup`。
fn settings_section(
    key: &'static str,
    title: &str,
    header_action: Option<El>,
    rows: Vec<El>,
    p: Palette,
) -> El {
    let mut header = row()
        .key(format!("{key}-header"))
        .w_full()
        .h(28.0)
        .gap(8.0)
        .items_center()
        .child(
            text(title.to_owned())
                .font(type_::TITLE)
                .color(p.fg)
                .selectable(true),
        )
        .child(el().grow(1.0));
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

/// t3code `SettingsRow`：左侧 title + description，右侧 status / control。
fn settings_row(
    key: &'static str,
    title: &str,
    description: &str,
    status: Option<&str>,
    control: Option<El>,
    p: Palette,
) -> El {
    let mut r = row()
        .key(key)
        .w_full()
        .px(16.0)
        .py(12.0)
        .gap(12.0)
        .items_center()
        .selection_group(true)
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(4.0)
                .child(
                    text(title.to_owned())
                        .font(type_::BODY)
                        .color(p.fg)
                        .selectable(true),
                )
                .child(
                    text(description.to_owned())
                        .font(type_::LABEL)
                        .color(p.muted)
                        .selectable(true),
                ),
        );
    if let Some(status) = status {
        r = r.child(
            text(status.to_owned())
                .font(type_::LABEL)
                .color(p.muted)
                .selectable(true),
        );
    }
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
    key: &'static str,
    label: &'static str,
    p: Palette,
    handler: impl Fn(&mut AppState, &mut Tx) + 'static,
) -> El {
    row()
        .key(key)
        .h(28.0)
        .px(12.0)
        .radius(6.0)
        .center()
        .fill(p.card)
        .hover(p.hover)
        .role("button")
        .label(label)
        .on_press(handler)
        .child(text(label).font(type_::LABEL).color(p.fg).selectable(true))
}

/// t3code `EnvironmentRow`：`grid-cols-[auto_minmax(0,1fr)_auto]`、
/// 机器图标 + 名称/副标题 + 右侧操作（Pin、Switch、更多）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum EnvironmentKind {
    Laptop,
    Server,
}

impl EnvironmentKind {
    fn icon(self) -> &'static rune::Icon {
        match self {
            Self::Laptop => &icons::LAPTOP,
            Self::Server => &icons::SERVER,
        }
    }
}

struct EnvironmentRowData<'a> {
    key: &'static str,
    kind: EnvironmentKind,
    label: &'a str,
    subtitle: &'a str,
    enabled: bool,
    pinned: bool,
}

fn environment_row(
    data: EnvironmentRowData<'_>,
    p: Palette,
    on_toggle: impl Fn(&mut AppState, &mut Tx) + 'static,
    on_pin: impl Fn(&mut AppState, &mut Tx) + 'static,
) -> El {
    let EnvironmentRowData {
        key,
        kind,
        label,
        subtitle,
        enabled,
        pinned,
    } = data;
    let pin_glyph = if pinned { &icons::PIN } else { &icons::PIN_OFF };
    let pin_color = if pinned { p.fg } else { p.icon_muted };
    let switch_fill = if enabled { p.accent } else { color("#2b2b2b") };
    let knob_color = if enabled {
        color("#f5f5f5")
    } else {
        color("#a3a3a3")
    };
    row()
        .key(key)
        .w_full()
        .px(16.0)
        .py(10.0)
        .gap(12.0)
        .items_center()
        .selection_group(true)
        .child(icon(kind.icon(), 16.0).color(p.icon_muted))
        .child(
            col().grow(1.0).min_w(0.0).gap(3.0).child(
                row()
                    .gap(8.0)
                    .items_center()
                    .child(
                        text(label.to_owned())
                            .font(type_::BODY)
                            .color(p.fg)
                            .selectable(true),
                    )
                    .child(
                        text(subtitle.to_owned())
                            .font(type_::LABEL)
                            .color(if enabled { p.muted } else { p.muted.alpha(0.6) })
                            .selectable(true),
                    ),
            ),
        )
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
                .on_press(on_pin)
                .child(icon(pin_glyph, 14.0).color(pin_color)),
        )
        .child(
            row()
                .key(format!("{key}-switch"))
                .w(30.0)
                .h(18.0)
                .radius(9.0)
                .fill(switch_fill)
                .center()
                .role("button")
                .label(if enabled { "Switch off" } else { "Switch on" })
                .on_press(on_toggle)
                .child(
                    el().key(format!("{key}-knob"))
                        .w(14.0)
                        .h(14.0)
                        .radius(7.0)
                        .fill(knob_color),
                ),
        )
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
                .child(icon(&icons::ELLIPSIS, 14.0).color(p.icon_muted)),
        )
}

/// t3code `FoldedSettingsSection`：折叠行 + chevron + 右侧控件，展开后是设置组。
fn folded_settings_section(
    key: &'static str,
    title: &str,
    summary: &str,
    p: Palette,
    on_toggle: impl Fn(&mut AppState, &mut Tx) + 'static,
    body: Option<El>,
) -> El {
    let mut section = col().key(key).w_full().gap(10.0).child(
        row()
            .key(format!("{key}-header"))
            .w_full()
            .h(40.0)
            .px(16.0)
            .gap(8.0)
            .items_center()
            .radius(12.0)
            .border(1.0, color("#262626"))
            .fill(color("#0d0d0d"))
            .role("button")
            .label(title.to_owned())
            .on_press(on_toggle)
            .child(icon(&icons::CHEVRON_RIGHT, 14.0).color(p.icon_muted))
            .child(
                text(title.to_owned())
                    .font(type_::BODY)
                    .color(p.fg)
                    .selectable(true),
            )
            .child(
                text(summary.to_owned())
                    .font(type_::LABEL)
                    .color(p.muted)
                    .selectable(true),
            ),
    );
    if let Some(body) = body {
        section = section.child(body);
    }
    section
}

fn settings_content(s: &AppState, p: Palette) -> El {
    let title = s.settings_section.label().to_owned();
    let padded = s.settings_section != SettingsSection::Environments;
    let mut body = col()
        .key("settings-content")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .px(if padded { 24.0 } else { 0.0 })
        .py(16.0)
        .gap(12.0)
        .selection_group(true)
        .child(
            row()
                .key("settings-content-header")
                .w_full()
                .h(48.0)
                .gap(10.0)
                .items_center()
                .border_sides([0.0, 0.0, 1.0, 0.0], p.divider)
                .child(icon(s.settings_section.icon(), 18.0).color(p.fg))
                .child(
                    text(format!("Settings / {title}"))
                        .font(type_::TITLE)
                        .color(p.fg)
                        .selectable(true),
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
                ),
        );
    let info = &s.server_info;
    match s.settings_section {
        SettingsSection::General => {
            body = body
                .child(setting_row(
                    "Sidebar width",
                    "拖动侧边栏右缘调整；双击右缘复位默认宽度。",
                    &format!("{:.0} pt", s.sidebar_width),
                    p,
                ))
                .child(
                    row()
                        .key("settings-sidebar-actions")
                        .w_full()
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
                )
                .child(setting_row(
                    "Sidebar visibility",
                    "侧边栏折叠状态会保存在本机。",
                    if s.sidebar_open { "展开" } else { "折叠" },
                    p,
                ));
        }
        SettingsSection::Appearance => {
            body = body
                .child(setting_row(
                    "Theme",
                    "对齐 t3code 深色主题：主画布 #0a0a0a，侧边栏 #000000。",
                    "Dark",
                    p,
                ))
                .child(setting_row(
                    "Interface font size",
                    "对齐 t3code fontSizeInterface（12–20）；按 13rem×字号放大侧边栏最小宽度。",
                    &format!("{} px", s.interface_font_size),
                    p,
                ))
                .child(
                    row()
                        .key("settings-font-actions")
                        .w_full()
                        .gap(8.0)
                        .child(action_button(
                            "settings-font-dec",
                            "− 1px",
                            p,
                            |s: &mut AppState, _: &mut Tx| {
                                set_interface_font_size(s, s.interface_font_size.saturating_sub(1));
                            },
                        ))
                        .child(action_button(
                            "settings-font-inc",
                            "+ 1px",
                            p,
                            |s: &mut AppState, _: &mut Tx| {
                                set_interface_font_size(s, s.interface_font_size + 1);
                            },
                        )),
                )
                .child(setting_row(
                    "Minimum sidebar width",
                    "t3code resolveThreadSidebarMinimumWidth = max(13rem, 13×fontSizeInterface, ceil(brandWidth))。",
                    &format!("{:.0} pt", crate::resolve_sidebar_minimum_width(s.interface_font_size)),
                    p,
                ))
                .child(setting_row(
                    "Sidebar divider",
                    "1px 全高分割线，与侧边栏和主画布区隔。",
                    "#141414",
                    p,
                ));
        }
        SettingsSection::Environments => {
            // 对齐 t3code v0.1.18 `ConnectionsSettings` 的 `Environments` 视图：
            // `SettingsPageContainer(max-w-4xl)` → `SettingsSection("Environments")`
            // 标题右侧 `Add environment`、分组标题 `Pinned` / `Other environments`、
            // `EnvironmentRow`（机器图标、名称、副标题、Pin、Switch、更多操作），
            // 下方为折叠的 `Load balancing` / `Pull request sharing`。
            let connected = s.rx.is_some();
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
                        .font(type_::LABEL)
                        .color(p.fg)
                        .selectable(true),
                );

            let transport = if connected {
                "This machine · Connected"
            } else {
                "Remote link · Disconnected"
            };
            let subtitle = transport.to_owned();
            let env_row = environment_row(
                EnvironmentRowData {
                    key: "env-row-current",
                    kind: if connected {
                        EnvironmentKind::Laptop
                    } else {
                        EnvironmentKind::Server
                    },
                    label: &info.label,
                    subtitle: &subtitle,
                    enabled: s.env_enabled,
                    pinned: s.env_pinned,
                },
                p,
                |s: &mut AppState, _: &mut Tx| {
                    s.env_enabled = !s.env_enabled;
                },
                |s: &mut AppState, _: &mut Tx| {
                    s.env_pinned = !s.env_pinned;
                },
            );

            let mut rows: Vec<El> = Vec::new();
            if s.env_pinned {
                rows.push(
                    row()
                        .key("env-pinned-heading")
                        .w_full()
                        .px(16.0)
                        .py(6.0)
                        .fill(color("#141414"))
                        .child(
                            text("Pinned")
                                .font(type_::LABEL)
                                .color(p.muted)
                                .selectable(true),
                        ),
                );
            }
            rows.push(env_row);
            if !s.env_pinned {
                rows.push(
                    row()
                        .key("env-other-heading")
                        .w_full()
                        .px(16.0)
                        .py(6.0)
                        .fill(color("#141414"))
                        .child(
                            text("Other environments")
                                .font(type_::LABEL)
                                .color(p.muted)
                                .selectable(true),
                        ),
                );
            }

            let mut page = col()
                .key("env-page")
                .w(SETTINGS_PAGE_W)
                .gap(24.0)
                .selection_group(true)
                .child(settings_section(
                    "env-section",
                    "Environments",
                    Some(add_action),
                    rows,
                    p,
                ));

            if s.env_add_open {
                page = page.child(settings_section(
                    "env-add-section",
                    "Add Environment",
                    None,
                    vec![
                        setting_row(
                            "Pair another environment",
                            "Pair another environment to this client.",
                            &s.server_url,
                            p,
                        ),
                        settings_row(
                            "env-add-actions",
                            "Connection",
                            "当前客户端直连的 t3code server。",
                            None,
                            Some(action_button(
                                "settings-connect",
                                if connected { "Connected" } else { "Connect" },
                                p,
                                |s: &mut AppState, _: &mut Tx| connect(s),
                            )),
                            p,
                        ),
                    ],
                    p,
                ));
            }

            page = page.child(folded_settings_section(
                "env-load-balancing",
                "Load balancing",
                if s.env_load_balancing_open { "On" } else { "Off" },
                p,
                |s: &mut AppState, _: &mut Tx| {
                    s.env_load_balancing_open = !s.env_load_balancing_open;
                },
                if s.env_load_balancing_open {
                    Some(settings_section(
                        "env-load-balancing-body",
                        "Load balancing",
                        None,
                        vec![setting_row(
                            "Load balancing",
                            "New threads in shared projects start on the machine with the most free CPU and memory.",
                            "Off",
                            p,
                        )],
                        p,
                    ))
                } else {
                    None
                },
            ));
            page = page.child(folded_settings_section(
                "env-pr-routing",
                "Pull request sharing",
                "Off",
                p,
                |s: &mut AppState, _: &mut Tx| {
                    s.env_pr_routing_open = !s.env_pr_routing_open;
                },
                if s.env_pr_routing_open {
                    Some(settings_section(
                        "env-pr-routing-body",
                        "Pull request sharing",
                        None,
                        vec![setting_row(
                            "Pull request sharing",
                            "Machines you trust here can read PR data through each other's source control access.",
                            "Off",
                            p,
                        )],
                        p,
                    ))
                } else {
                    None
                },
            ));

            body = body.child(
                row()
                    .key("env-page-wrap")
                    .w_full()
                    .child(el().grow(1.0))
                    .child(page)
                    .child(el().grow(1.0)),
            );
        }
        SettingsSection::Diagnostics => {
            body = body
                .child(setting_row(
                    "Connection status",
                    &s.status,
                    if s.rx.is_some() {
                        "Connected"
                    } else {
                        "Disconnected"
                    },
                    p,
                ))
                .child(setting_row(
                    "Server version",
                    "来自 config snapshot。",
                    &info.server_version,
                    p,
                ))
                .child(setting_row(
                    "Platform / protocol",
                    "运行平台与 orchestration protocol 版本。",
                    &format!(
                        "{} · v{}",
                        info.platform,
                        info.orchestration_protocol_version.unwrap_or(0)
                    ),
                    p,
                ))
                .child(setting_row("Host / cwd", &info.cwd, &info.hostname, p));
        }
        SettingsSection::Labs => {
            body = body
                .child(setting_row(
                    "Experimental features",
                    "对齐 t3code /settings/labs：实验性能力开关在此集中展示。",
                    "Off",
                    p,
                ))
                .child(setting_row(
                    "Projects menu",
                    "侧边栏 Projects 弹出菜单（多选范围与项目图标）。",
                    "Enabled",
                    p,
                ))
                .child(setting_row(
                    "Native modal blur",
                    "AppRouteModal 遮罩模糊，对齐 dialog-backdrop 的 blur(4px)。",
                    "Enabled",
                    p,
                ));
        }
        SettingsSection::About => {
            body = body
                .child(setting_row(
                    "aa-t3code",
                    "直连 t3code server 的 Rune 原生 GUI 客户端。",
                    "0.1.0",
                    p,
                ))
                .child(setting_row(
                    "Compatibility target",
                    "导航分组、侧边栏宽度约束与样式对齐的目标版本。",
                    "t3code v0.1.18",
                    p,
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
pub fn build_dialog(s: &AppState, layer: &mut Vec<El>) {
    let p = palette();
    let surface = row()
        .key("settings-view")
        .w_full()
        .h_full()
        .fill(p.bg)
        .child(settings_nav(s, p))
        .child(el().key("settings-divider").w(1.0).h_full().fill(p.divider))
        .child(settings_content(s, p));
    let panel = col()
        .key("settings-panel")
        .w(1120.0)
        .h(680.0)
        .radius(16.0)
        .border(1.0, color("#262626"))
        .fill(p.bg)
        .child(surface);
    // `rune_kit::Dialog` 的默认 scrim 是 `.fill(k.c.scrim)`，没有 backdrop_blur；
    // 这里改用 `headless::Dialog` 的自定义 scrim 对齐 t3code `dialog-backdrop`：
    // `color-mix(in srgb, var(--background) 64%, transparent)` + `backdrop-filter: blur(4px)`。
    let scrim = el()
        .key("settings-dialog-scrim")
        .fill(color("#0a0a0a").alpha(0.64))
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
    };
}
