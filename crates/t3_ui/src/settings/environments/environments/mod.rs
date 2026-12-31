//! Settings → Environments 的 `Environments` 区块：环境列表/地图、添加/重命名、
//! Load balancing 与 Pull request sharing。地图视图在 `map.rs`。

pub(crate) mod add_environment_dialog;
pub(crate) mod map;
pub(crate) mod rename_environment_dialog;
pub(crate) mod routes_list;
pub(crate) mod session_permissions;

use super::super::EnvironmentsView;
use crate::settings::{SETTINGS_PAGE_W, info_label};
use rune::tok::type_;
use rune::{Color, El, Tx, col, el, icon, row, text};
use rune_kit::{
    ControlSize, PopupItem, PopupList, Select, SelectAppearance, SelectOption, SelectState, Switch,
};

use crate::settings::environments::environment_entries;
use crate::settings::load_balancing::{
    LoadBalancingEnvironment, LoadBalancingSettings, LoadPreference,
};
use crate::settings::{
    GROUP_HEADING, ROW_DESC, ROW_TITLE, SettingsSection, environment_row_shell_with_extra,
    folded_settings_section, selection_color,
};
use crate::theme::{self, Palette};
use aa_ui_rune::icons;
use t3_client::connection::catalog::load_balancing_environments;
use t3_client::connection::model::ConnectionTarget;
use t3_client::connection::pull_request_routing::{
    PullRequestRoutingPermission, pull_request_routing_connection_key,
    summarize_pull_request_routing,
};
use t3_client::platform::storage_document::RemoveConnectionOptions;

use crate::app::{AppState, persist_client_settings, persist_env_catalog};
use crate::shared::environment_machine_icon::EnvironmentKind;

/// 单个目录条目的 `EnvironmentPresentation`：对齐上游
/// `createEnvironmentPresentationAtoms`，primary 由当前连接的状态派生，
/// 其余已保存环境由 `AppState.env_connection_states` 派生。
pub(crate) fn environment_presentation(
    s: &AppState,
    entry: &t3_client::connection::catalog::ConnectionCatalogEntry,
) -> t3_client::connection::registry::EnvironmentPresentation {
    use t3_client::connection::model::{SupervisorConnectionPhase, SupervisorConnectionState};
    use t3_client::connection::registry::present_environment;

    let environment_id = entry.target.environment_id();
    let state = if environment_id == s.server_info.environment_id {
        let mut current = s
            .env_connection_states
            .get(environment_id)
            .cloned()
            .unwrap_or_else(SupervisorConnectionState::available);
        current.desired = entry.enabled;
        current.phase = if s.rx.is_some() && entry.enabled {
            SupervisorConnectionPhase::Connected
        } else {
            SupervisorConnectionPhase::Available
        };
        current
    } else {
        s.env_connection_states
            .get(environment_id)
            .cloned()
            .unwrap_or_else(SupervisorConnectionState::available)
    };
    let config = s.env_server_configs.get(environment_id).cloned();
    present_environment(entry.clone(), &state, config)
}

/// t3code `connectionListStatus`：List / Map 行的唯一状态文案来源。
pub(crate) fn environment_status_text(
    s: &AppState,
    entry: &t3_client::connection::catalog::ConnectionCatalogEntry,
) -> String {
    t3_client::connection::registry::list_status_text(
        &environment_presentation(s, entry),
        entry.enabled,
    )
}

/// t3code `SavedBackendListRow` 的副标题：`<transport> · <status>`（Map 详情行与 List 行共用）。
pub(crate) fn environment_subtitle(
    s: &AppState,
    entry: &t3_client::connection::catalog::ConnectionCatalogEntry,
) -> String {
    let transport = if entry.target.is_primary() {
        "This machine"
    } else {
        "Remote link"
    };
    format!("{transport} · {}", environment_status_text(s, entry))
}

/// `SavedBackendListRow` 副标题尾部的 `Routes` / `Permissions` 交互按钮。
fn subtitle_toggles(s: &AppState, p: Palette, environment_id: &str, key: &str) -> Option<El> {
    let route_count = s
        .env_catalog
        .entry_for(environment_id)
        .map(|entry| t3_client::connection::routes::connection_routes(&entry).len())
        .unwrap_or(0);
    let routes_open = s.env_routes_open_for.as_deref() == Some(environment_id);
    let routes_label = if route_count <= 1 {
        "Routes".to_owned()
    } else {
        format!("{route_count} routes")
    };
    let env_routes = environment_id.to_owned();
    let sep = || {
        text("·".to_owned())
            .font(theme::ui_font(ROW_DESC, false))
            .color(p.muted)
    };
    Some(
        row()
            .key(format!("{key}-subtitle-actions"))
            .gap(4.0)
            .items_center()
            .child(sep())
            .child(
                row()
                    .key(format!("{key}-routes-toggle"))
                    .gap(2.0)
                    .center()
                    .hover(p.hover)
                    .role("button")
                    .label(routes_label.clone())
                    .on_press(move |s: &mut AppState, _: &mut Tx| {
                        s.env_routes_open_for = (s.env_routes_open_for.as_deref()
                            != Some(&env_routes))
                        .then(|| env_routes.clone());
                    })
                    .child(
                        text(routes_label)
                            .font(theme::ui_font(ROW_DESC, false))
                            .color(p.muted)
                            .selectable(true)
                            .selection_color(selection_color(p)),
                    )
                    .child(
                        icon(
                            if routes_open {
                                &icons::CHEVRON_DOWN_1
                            } else {
                                &icons::CHEVRON_RIGHT_1
                            },
                            10.0,
                        )
                        .color(p.icon_muted),
                    ),
            )
            .child(sep())
            .child(session_permissions::permissions_toggle(
                s,
                p,
                environment_id,
                key,
            )),
    )
}

pub(crate) struct EnvironmentRowData<'a> {
    pub(crate) key: String,
    pub(crate) environment_id: &'a str,
    pub(crate) kind: EnvironmentKind,
    pub(crate) label: &'a str,
    pub(crate) subtitle: &'a str,
    pub(crate) subtitle_extra: Option<El>,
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
        subtitle_extra,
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
    let mut r = environment_row_shell_with_extra(
        &key,
        kind.icon(),
        label,
        subtitle,
        enabled,
        subtitle_extra,
        p,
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
            .child(
                Switch::new(enabled)
                    .key(format!("{key}-switch"))
                    .label("Enable environment")
                    .hide_label()
                    .control_size(ControlSize::Mini)
                    .track_on_color(p.action)
                    .on_toggle_tx(move |s: &mut AppState, _: &mut Tx| {
                        s.env_catalog.set_enabled(&env_id, !enabled);
                        persist_env_catalog(s);
                    })
                    .build(&theme::kit(&p)),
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
    let label = environment_entries(s)
        .into_iter()
        .find(|entry| entry.target.environment_id() == env_id)
        .map(|entry| entry.target.label().to_owned())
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
            } else if id == "routes" {
                s.env_routes_open_for =
                    (s.env_routes_open_for.as_deref() != Some(&env_id)).then(|| env_id.clone());
            } else if id == "remove" {
                s.env_catalog
                    .remove_connection(&env_id, RemoveConnectionOptions::default());
                persist_env_catalog(s);
            }
            s.settings_menu = None;
        })
        .on_close(|s: &mut AppState| s.settings_menu = None)
        .build(&crate::theme::kit(&p), layer);
}

/// t3code `PULL_REQUEST_ROUTING_OPTIONS`：Off / Read PRs / Read and act。
const PR_ROUTING_OPTIONS: [PullRequestRoutingPermission; 3] = [
    PullRequestRoutingPermission::Off,
    PullRequestRoutingPermission::Read,
    PullRequestRoutingPermission::ReadWrite,
];

fn pr_routing_select(
    key: String,
    entry: &t3_client::connection::catalog::ConnectionCatalogEntry,
    permission: PullRequestRoutingPermission,
    disabled: bool,
    s: &AppState,
) -> Select {
    static CLOSED_SELECT: SelectState = SelectState::new();
    let entry = entry.clone();
    let environment_id = entry.target.environment_id().to_owned();
    let state_id = environment_id.clone();
    let label = entry.target.label().to_owned();
    let state = s
        .env_pr_selects
        .get(&environment_id)
        .unwrap_or(&CLOSED_SELECT);
    Select::options(
        key,
        PR_ROUTING_OPTIONS.iter().map(|option| {
            let text = match option {
                PullRequestRoutingPermission::Off => "Off",
                PullRequestRoutingPermission::Read => "Read PRs",
                PullRequestRoutingPermission::ReadWrite => "Read and act",
            };
            SelectOption::new(option.as_str(), text)
        }),
    )
    .current(Some(permission.as_str()))
    .label(format!("{label} pull request routing"))
    .appearance(SelectAppearance::Field)
    .width(128.0)
    .control_size(ControlSize::Regular)
    .disabled(disabled)
    .open_state(state, move |s: &mut AppState| {
        s.env_pr_selects.entry(state_id.clone()).or_default()
    })
    .on_choose(move |s: &mut AppState, option_id: &str, _: &mut Tx| {
        let Some(next) = PR_ROUTING_OPTIONS
            .iter()
            .find(|option| option.as_str() == option_id)
            .copied()
        else {
            return;
        };
        // entry 可能为 primary（不在 targets 中），写入时以 catalog 当前状态为准。
        let current_entry = s
            .env_catalog
            .entry_for(&environment_id)
            .unwrap_or_else(|| entry.clone());
        if s.env_catalog
            .set_pr_permission_for(&current_entry, next)
            .is_ok()
        {
            persist_env_catalog(s);
        }
    })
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
    // primary 由 `environment_entries` 从 server 信息派生并插在最前；已保存条目来自 catalog。
    let mut entries = environment_entries(s);
    entries.sort_by_key(|entry| std::cmp::Reverse(entry.pinned));
    let has_pinned = entries.iter().any(|entry| entry.pinned);
    // `ConnectionsSettings.tsx`：只有存在 pinned 环境时才显示 `Pinned` / `Other environments`
    // 分组标题；全未 pinned 时直接展示所有行，不显示任何分组标题。
    let mut rows: Vec<El> = Vec::new();
    if has_pinned {
        rows.push(env_group_heading("env-pinned-heading", "Pinned", p));
    }
    for (idx, entry) in entries.iter().enumerate() {
        let pinned = entry.pinned;
        let enabled = entry.enabled;
        if idx > 0 && has_pinned && pinned != entries[idx - 1].pinned && !pinned {
            rows.push(env_group_heading(
                "env-other-heading",
                "Other environments",
                p,
            ));
        }
        let environment_id = entry.target.environment_id();
        let is_current = environment_id == current_id;
        let subtitle = environment_subtitle(s, entry);
        let key = format!("env-row-{idx}");
        let extra = subtitle_toggles(s, p, environment_id, &key);
        let row = environment_row(
            EnvironmentRowData {
                key: key.clone(),
                environment_id,
                kind: if is_current {
                    s.server_info.machine_kind
                } else {
                    EnvironmentKind::Server
                },
                label: entry.target.label(),
                subtitle: &subtitle,
                subtitle_extra: extra,
                enabled,
                saved_actions: true,
                pinned,
                active: is_current && connected && enabled,
            },
            p,
        );
        let routes_panel = (s.env_routes_open_for.as_deref() == Some(environment_id))
            .then(|| routes_list::routes_list(s, p, environment_id, &key))
            .flatten();
        let permissions_panel = (s.env_permissions_open_for.as_deref() == Some(environment_id))
            .then(|| session_permissions::session_permissions(s, p, environment_id, &key, true))
            .flatten();
        if routes_panel.is_some() || permissions_panel.is_some() {
            let mut expanded = col().key(format!("{key}-expanded")).w_full().child(row);
            if let Some(panel) = routes_panel {
                expanded = expanded.child(panel);
            }
            if let Some(panel) = permissions_panel {
                expanded = expanded.child(panel);
            }
            rows.push(expanded);
        } else {
            rows.push(row);
        }
    }
    if entries.is_empty() {
        let fallback = t3_client::connection::catalog::ConnectionCatalogEntry::new(
            ConnectionTarget::primary(
                current_id.clone(),
                info_label(s),
                t3_protocol::http_base_url(&s.server_url),
                s.server_url.clone(),
            ),
            None,
            true,
        );
        let subtitle = environment_status_text(s, &fallback);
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
                subtitle: &subtitle,
                subtitle_extra: None,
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

    // t3code `loadBalancingEnvironments`：排除 disabled / unsupported，pinned 在前。
    // LB 与 PR routing 共用同一份列表。
    let filtered_entries =
        load_balancing_environments(entries.clone(), |entry| entry.unsupported_reason.is_some());

    // t3code `LoadBalancingSettings`：组件在 `t3_ui`，宿主只负责环境数据与持久化回调。
    let lb_environments: Vec<LoadBalancingEnvironment> = filtered_entries
        .iter()
        .map(|entry| {
            let environment_id = entry.target.environment_id();
            let is_current = environment_id == current_id;
            LoadBalancingEnvironment::new(
                environment_id,
                entry.target.label(),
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
                s.env_client_settings.weight_for(environment_id),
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
    let pr_summary = summarize_pull_request_routing(
        filtered_entries
            .iter()
            .map(|entry| (entry.target.label(), s.env_catalog.pr_permission_for(entry))),
    )
    .unwrap_or_else(|| "Off".to_owned());
    // 对齐上游 `if (environments.length < 2) return null`：少于两台环境时不渲染区块，
    // 也不应挂载 Select overlay。
    let pr_body = if s.env_pr_routing_open && filtered_entries.len() >= 2 {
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
        for (idx, entry) in filtered_entries.iter().enumerate() {
            let perm = s.env_catalog.pr_permission_for(entry);
            let environment_id = entry.target.environment_id();
            let subtitle = t3_client::connection::registry::environment_transport_label(
                &environment_presentation(s, entry),
                None,
            );
            let disabled = pull_request_routing_connection_key(entry).is_none();
            let select_key = format!("env-pr-select-{idx}");
            let kit = theme::kit(&p);
            pr_routing_select(select_key.clone(), entry, perm, disabled, s)
                .build_overlay(&kit, overlays);
            let trigger =
                pr_routing_select(select_key, entry, perm, disabled, s).build_trigger(&kit);
            pr_rows.push(
                environment_row(
                    EnvironmentRowData {
                        key: format!("env-pr-row-{idx}"),
                        environment_id,
                        subtitle: &subtitle,
                        kind: if environment_id == current_id {
                            s.server_info.machine_kind
                        } else {
                            EnvironmentKind::Server
                        },
                        label: entry.target.label(),
                        subtitle_extra: None,
                        enabled: true,
                        saved_actions: false,
                        pinned: false,
                        active: false,
                    },
                    p,
                )
                .child(trigger),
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
    if filtered_entries.len() >= 2 {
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
    }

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
