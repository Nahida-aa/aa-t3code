//! 设置页：对齐 t3code v0.1.18 `SettingsSidebarNav` 的分组导航与右侧内容区。
//!
//! 打开设置时替换主区域内容，而不是以浮层覆盖时间线；
//! 侧边栏底部的 Settings 按钮与标题栏的返回按钮负责进出。

use rune::tok::type_;
use rune::{Color, El, TextEdit, TextStyle, Tx, col, el, icon, row, text, text_input};
use rune_kit::{Dialog, Kit};

use crate::icons;
use crate::{AppState, color, connect, restore_device_defaults, set_interface_font_size};
use t3_contracts::ServerConfig;

/// t3code `SettingsSidebarNav`: `w-60` = 15rem = 240pt。
pub const SETTINGS_NAV_W: f32 = 240.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingsSection {
    General,
    Appearance,
    Environments,
    Diagnostics,
    About,
}

impl SettingsSection {
    fn id(self) -> &'static str {
        match self {
            Self::General => "general",
            Self::Appearance => "appearance",
            Self::Environments => "connections",
            Self::Diagnostics => "diagnostics",
            Self::About => "about",
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::General => "General",
            Self::Appearance => "Appearance",
            Self::Environments => "Environments",
            Self::Diagnostics => "Diagnostics",
            Self::About => "About",
        }
    }

    fn icon(self) -> &'static rune::Icon {
        match self {
            Self::General => &icons::SETTINGS,
            Self::Appearance => &icons::PALETTE,
            Self::Environments => &icons::SERVER,
            Self::Diagnostics => &icons::WRENCH,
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
            Self::About => "about version compatibility runtime release",
        }
    }
}

/// 对齐 t3code `settingsNavGroups`：Preferences（无标题）→ Connections → More（无标题）。
const NAV_GROUPS: &[(Option<&str>, &[SettingsSection])] = &[
    (
        None,
        &[SettingsSection::General, SettingsSection::Appearance],
    ),
    (Some("Connections"), &[SettingsSection::Environments]),
    (
        None,
        &[SettingsSection::Diagnostics, SettingsSection::About],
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
                .color(if selected { p.fg } else { p.muted }),
        )
}

/// 设置页左侧导航：顶部搜索框 + 分组列表。
fn settings_nav(s: &AppState, p: Palette) -> El {
    let query = s.settings_search.text.to_lowercase();
    let mut col_el = col()
        .key("settings-nav")
        .w(SETTINGS_NAV_W)
        .h_full()
        .fill(p.nav)
        .px(8.0)
        .py(8.0)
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
    col_el = col_el.child(search);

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
            col_el = col_el.child(
                text(*title)
                    .key(format!("settings-nav-group-{group_idx}"))
                    .font(type_::LABEL)
                    .color(p.muted.alpha(0.7))
                    .pl(8.0),
            );
        } else {
            col_el = col_el.child(
                text("")
                    .key(format!("settings-nav-group-{group_idx}"))
                    .font(type_::LABEL)
                    .color(p.muted),
            );
        }
        for section in visible {
            let selected = s.settings_section == section;
            col_el = col_el.child(nav_button(
                format!("settings-nav-{}", section.id()),
                section,
                section.label().to_owned(),
                selected,
                p,
            ));
        }
    }
    if found == 0 {
        col_el = col_el.child(
            text("No settings found")
                .key("settings-nav-empty")
                .font(type_::BODY)
                .color(p.muted)
                .pl(8.0),
        );
    }
    col_el.scroll(rune::ScrollSpec {
        stick_bottom: false,
    })
}

fn setting_row(title: &str, description: &str, value: &str, p: Palette) -> El {
    col()
        .key(format!("setting-row-{title}"))
        .w_full()
        .px(14.0)
        .py(10.0)
        .gap(4.0)
        .fill(p.card)
        .child(text(title).font(type_::BODY).color(p.fg))
        .child(text(description).font(type_::LABEL).color(p.muted))
        .child(text(value).font(type_::LABEL).color(p.accent))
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
        .child(text(label).font(type_::LABEL).color(p.fg))
}

fn settings_content(s: &AppState, p: Palette) -> El {
    let title = s.settings_section.label().to_owned();
    let mut body = col()
        .key("settings-content")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .px(24.0)
        .py(16.0)
        .gap(12.0)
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
                        .color(p.fg),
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
            body = body
                .child(setting_row(
                    "Server",
                    "当前连接的 t3code server 地址。",
                    &s.server_url,
                    p,
                ))
                .child(setting_row(
                    "Environment",
                    "配置快照中的环境名称与 ID。",
                    &format!("{} · {}", info.label, info.environment_id),
                    p,
                ))
                .child(action_button(
                    "settings-connect",
                    if s.rx.is_some() {
                        "已连接"
                    } else {
                        "Connect"
                    },
                    p,
                    |s: &mut AppState, _: &mut Tx| connect(s),
                ));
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
    Dialog::new("settings-dialog", "Settings")
        .open(s.settings_open)
        .width(1120.0)
        .height(680.0)
        .layer_margin(40.0)
        .header(false)
        .body_padded(false)
        .body_scrollable(false)
        .click_outside(true)
        .on_close(|s: &mut AppState| close(s))
        .child(surface)
        .build(&Kit::neutral(true), layer);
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
