//! Settings → Environments 的 `Environments` 区块：环境列表/地图、添加/重命名、
//! Load balancing 与 Pull request sharing。地图视图在 `map.rs`。

pub(crate) mod add_environment_dialog;
pub(crate) mod map;
pub(crate) mod rename_environment_dialog;

use super::super::EnvironmentsView;
use crate::settings::{SETTINGS_PAGE_W, info_label};
use rune::tok::type_;
use rune::{Color, El, Tx, col, el, icon, row, text};
use rune_kit::{PopupItem, PopupList};

use crate::settings::load_balancing::{
    LoadBalancingEnvironment, LoadBalancingSettings, LoadPreference,
};
use crate::settings::{
    GROUP_HEADING, ROW_DESC, ROW_TITLE, SettingsSection, environment_row_shell,
    folded_settings_section, selection_color, styled_action_button, switch_el,
};
use crate::theme::{self, Palette};
use aa_ui_rune::icons;

use crate::app::{AppState, persist_client_settings, persist_env_catalog};

/// t3code `EnvironmentRow`：`grid-cols-[auto_minmax(0,1fr)_auto]`、
/// 机器图标 + 名称/副标题 + 右侧操作（Pin、Switch、更多）。
/// t3code `EnvironmentMachineKind` + Map 客户端节点（`AppWindowIcon`）。
/// 本机环境图标来自服务器上报的 `environment.platform.machine`（可由
/// `environmentIcon` / `T3CODE_ENVIRONMENT_MACHINE_KIND` 覆盖），不是固定笔记本。
/// 对齐上游 `ENVIRONMENT_MACHINE_KINDS` / `EnvironmentMachineIcon`。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum EnvironmentKind {
    Client,
    Server,
    Cloud,
    Linux,
    #[default]
    Desktop,
    Laptop,
    MacMini,
    MacStudio,
}

/// 全应用唯一的机器图标构造器，对齐 t3code `EnvironmentMachineIcon`
/// （`apps/web/src/components/EnvironmentMachineIcon.tsx`）：侧边栏线程行、
/// Settings 区块标题、Icon 菜单等所有位置都由 `EnvironmentKind` 派生，
/// 不各自写死 `ServerIcon` / `MonitorIcon`。
pub(crate) fn environment_machine_icon(kind: EnvironmentKind, size: f32, color: rune::Color) -> El {
    icon(kind.icon(), size).color(color)
}

impl EnvironmentKind {
    pub(crate) const ALL: &'static [Self] = &[
        Self::Server,
        Self::Cloud,
        Self::Linux,
        Self::Desktop,
        Self::Laptop,
        Self::MacMini,
        Self::MacStudio,
    ];

    pub(crate) fn icon(self) -> &'static rune::Icon {
        match self {
            Self::Client => &icons::APP_WINDOW,
            Self::Server => &icons::SERVER,
            Self::Cloud => &icons::CLOUD,
            Self::Linux => &icons::LINUX,
            Self::Desktop => &icons::MONITOR,
            Self::Laptop => &icons::LAPTOP,
            Self::MacMini => &icons::MACHINE_MAC_MINI,
            Self::MacStudio => &icons::MACHINE_MAC_STUDIO,
        }
    }

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Client => "Client",
            Self::Server => "Server",
            Self::Cloud => "Cloud VM",
            Self::Linux => "Linux/WSL",
            Self::Desktop => "Desktop",
            Self::Laptop => "Laptop",
            Self::MacMini => "Mini PC",
            Self::MacStudio => "Workstation",
        }
    }

    pub(crate) fn as_setting_str(self) -> Option<&'static str> {
        match self {
            Self::Client => None,
            Self::Server => Some("server"),
            Self::Cloud => Some("cloud"),
            Self::Linux => Some("linux"),
            Self::Desktop => Some("desktop"),
            Self::Laptop => Some("laptop"),
            Self::MacMini => Some("mac-mini"),
            Self::MacStudio => Some("mac-studio"),
        }
    }
}

/// t3code `savedBackendStatus` 在本客户端的连接状态文案（单连接模型：远端已保存环境恒为未连接）。
pub(crate) fn environment_status_text(
    is_current: bool,
    enabled: bool,
    connected: bool,
) -> &'static str {
    if !enabled {
        "Off"
    } else if is_current && connected {
        "Connected"
    } else {
        "Not connected"
    }
}

/// t3code `SavedBackendListRow` 的副标题：`<transport> · <status>`（Map 详情行与 List 行共用）。
pub(crate) fn environment_subtitle(is_current: bool, enabled: bool, connected: bool) -> String {
    let transport = if is_current {
        "This machine"
    } else {
        "Remote link"
    };
    format!(
        "{transport} · {}",
        environment_status_text(is_current, enabled, connected)
    )
}

pub(crate) struct EnvironmentRowData<'a> {
    pub(crate) key: String,
    pub(crate) environment_id: &'a str,
    pub(crate) kind: EnvironmentKind,
    pub(crate) label: &'a str,
    pub(crate) subtitle: &'a str,
    pub(crate) enabled: bool,
    /// 已保存环境行右侧的 Pin / Switch / More 操作；LB/PR 行只传 Select，不带这组操作。
    pub(crate) saved_actions: bool,
    pub(crate) pinned: bool,
    pub(crate) active: bool,
}

/// t3code `EnvironmentRow`：`grid-cols-[auto_minmax(0,1fr)_auto] px-3 sm:px-4 py-2.5 gap-x-3`，
/// 名称与副标题分两行，右侧操作紧凑排列 `gap-1`。
pub(crate) fn environment_row(data: EnvironmentRowData<'_>, p: Palette) -> El {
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
    let mut r = environment_row_shell(&key, kind.icon(), label, subtitle, enabled, p);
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
                        use crate::settings::SettingsMenu;
                        s.settings_menu = match &s.settings_menu {
                            Some(SettingsMenu::EnvironmentMore { env_id, .. })
                                if env_id == &env_id_more =>
                            {
                                None
                            }
                            _ => Some(SettingsMenu::EnvironmentMore {
                                env_id: env_id_more.clone(),
                                anchor: more_anchor.clone(),
                            }),
                        };
                    })
                    .child(icon(&icons::ELLIPSIS_1, 14.0).color(p.icon_muted)),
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
pub(crate) fn env_more_menu(s: &AppState, p: Palette, layer: &mut Vec<El>) {
    let Some(crate::settings::SettingsMenu::EnvironmentMore { env_id, anchor }) =
        s.settings_menu.clone()
    else {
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
                rename_environment_dialog::open_from_menu(s, &env_id);
            } else if id == "remove" {
                s.env_catalog.remove_target(&env_id);
                persist_env_catalog(s);
            }
            s.settings_menu = None;
        })
        .on_close(|s: &mut AppState| s.settings_menu = None)
        .build(&crate::theme::kit(&p), layer);
}

pub(crate) fn env_action_button(
    key: impl Into<String>,
    label: &'static str,
    p: Palette,
    handler: impl Fn(&mut AppState, &mut Tx) + 'static,
) -> El {
    styled_action_button(key, label, 10.0, p.border, p, handler)
}

/// Environments 页面挂载的两个模态（`AddEnvironmentDialog` / `RenameEnvironmentDialog`）。
pub(crate) fn dialogs(s: &AppState, p: Palette, layer: &mut Vec<El>) {
    add_environment_dialog::dialog(s, p, layer);
    rename_environment_dialog::dialog(s, p, layer);
}

/// t3code `ToggleGroup variant="segmented" size="segmented"`（Map / List 切换）：
/// `gap-0.5 rounded-lg bg-input/40 p-0.5`，每个 toggle `h-6 px-2.5 text-xs`，
/// 选中态 `bg-input/72 text-foreground`。
pub(crate) fn environments_view_toggle(s: &AppState, p: Palette) -> El {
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
                crate::app::persist_ui(s);
            })
            .child(
                text(label)
                    .font(theme::ui_font(ROW_TITLE, false))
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

/// t3code `ConnectionsSettings` 的 `Environments` 区块及其下方扩展区块：
/// `SettingsSection("Environments")` + 添加/重命名 + 折叠的 Load balancing / Pull request sharing。
pub(crate) fn sections(s: &AppState, p: Palette, overlays: &mut Vec<El>) -> Vec<El> {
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
        .on_press(|s: &mut AppState, _: &mut Tx| add_environment_dialog::open(s))
        .child(icon(&icons::PLUS_1, 14.0).color(p.fg))
        .child(
            text("Add environment")
                .font(theme::ui_font(type_::LABEL, false))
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
        let subtitle = environment_subtitle(is_current, enabled, is_current && connected);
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
                subtitle: &environment_subtitle(true, true, connected),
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
    let env_section = SettingsSection::new("env-section", "Environments")
        .title_action(environments_view_toggle(s, p))
        .header_action(add_action)
        .rows(match s.env_view {
            EnvironmentsView::Map => vec![map::view(s, p)],
            EnvironmentsView::List => rows,
        })
        .build(&crate::theme::kit(&p));
    let mut sections = vec![env_section];

    // t3code `LoadBalancingSettings`：组件在 `t3_ui`，宿主只负责环境数据与持久化回调。
    let lb_environments: Vec<LoadBalancingEnvironment> = targets
        .iter()
        .map(|target| {
            let is_current = target.environment_id == current_id;
            LoadBalancingEnvironment::new(
                target.environment_id.clone(),
                target.label.clone(),
                if is_current {
                    "This machine"
                } else {
                    "Remote link"
                },
                if is_current {
                    s.server_info.machine_kind.icon()
                } else {
                    EnvironmentKind::Server.icon()
                },
                s.env_client_settings.weight_for(&target.environment_id),
            )
        })
        .collect();
    let load_balancing = LoadBalancingSettings {
        key: "env-load-balancing",
        environments: &lb_environments,
        enabled: s.env_client_settings.load_balancing_enabled,
        open: s.env_load_balancing_open,
    };
    sections.push(load_balancing.view(
        s,
        p,
        overlays,
        |s: &mut AppState, _: &mut Tx| {
            s.env_client_settings.load_balancing_enabled =
                !s.env_client_settings.load_balancing_enabled;
            persist_client_settings(s);
        },
        |s: &mut AppState, _: &mut Tx| {
            s.env_load_balancing_open = !s.env_load_balancing_open;
        },
        |s: &mut AppState, _: &mut Tx, environment_id: &str, preference: LoadPreference| {
            s.env_client_settings
                .set_weight(environment_id, preference.weight());
            persist_client_settings(s);
        },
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
                    .font(theme::ui_font(ROW_DESC, false))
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
                    format!("env-pr-cycle-{idx}"),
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
    sections.push(folded_settings_section(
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

    sections
}

pub(crate) fn env_group_heading(key: &'static str, title: &'static str, p: Palette) -> El {
    row()
        .key(key)
        .w_full()
        .px(16.0)
        .py(6.0)
        .fill(p.hover)
        .child(
            text(title.to_owned())
                .font(theme::ui_font(GROUP_HEADING, false))
                .color(p.muted)
                .selectable(true)
                .selection_color(selection_color(p)),
        )
}
