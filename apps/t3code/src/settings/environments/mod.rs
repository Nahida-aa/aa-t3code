//! Settings → Environments：环境列表、添加表单与本机环境开关。
//!
//! `map` 子模块承载 t3code `FleetCanvas` 地图视图。

pub(super) mod map;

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

use super::SETTINGS_PAGE_W;
use super::info_label;
use rune::tok::type_;
use rune::{Color, El, TextEdit, TextStyle, Tx, col, el, icon, row, text, text_input};
use rune_kit::{PopupItem, PopupList};

use aa_ui_rune::icons;
use t3_ui::settings::{
    GROUP_HEADING, ROW_DESC, ROW_TITLE, folded_settings_section, selection_color,
    settings_page_container, settings_row, settings_section, settings_section_with_title_action,
    styled_action_button, switch_el, switch_el_default,
};
use t3_ui::theme::{self, Palette};

use crate::app::{AppState, connect, persist_client_settings, persist_env_catalog};
use crate::environments::{self, LOAD_PREFERENCE_VALUES};
use t3_client::platform::storage_document::StoredTarget;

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
    pub(crate) fn icon(self) -> &'static rune::Icon {
        match self {
            Self::Client => &icons::APP_WINDOW,
            Self::Desktop => &icons::MONITOR,
            Self::Laptop => &icons::LAPTOP,
            Self::Server => &icons::SERVER,
            Self::Cloud => &icons::CLOUD,
        }
    }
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
                        .font(theme::ui_font(type_::BODY, false))
                        .color(p.fg)
                        .selectable(true)
                        .selection_color(selection_color(p)),
                )
                .child(
                    text(subtitle.to_owned())
                        .font(theme::ui_font(type_::LABEL, false))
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
pub(crate) fn env_more_menu(s: &AppState, layer: &mut Vec<El>) {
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
        .build(&t3_ui::theme::kit(&s.theme().palette), layer);
}

pub(crate) fn env_action_button(
    key: impl Into<String>,
    label: &'static str,
    p: Palette,
    handler: impl Fn(&mut AppState, &mut Tx) + 'static,
) -> El {
    styled_action_button(key, label, 10.0, p.border, p, handler)
}

pub(crate) fn env_text_field(
    key: &'static str,
    label: &'static str,
    placeholder: &'static str,
    field: &TextEdit,
    select: fn(&mut AppState) -> &mut TextEdit,
    p: Palette,
) -> El {
    col()
        .key(format!("{key}-field"))
        .w_full()
        .gap(6.0)
        .child(
            text(label.to_owned())
                .font(theme::ui_font(type_::LABEL, false))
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
                        .on_edit(select),
                ),
        )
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

/// t3code `LocalEnvironmentSetting` 行说明文案（按开关状态切换）。
pub(crate) fn local_env_description(enabled: bool) -> &'static str {
    if enabled {
        "Run agents on this computer. Turn off to use T3 Code only with remote environments."
    } else {
        "Turned off. Agents only run in remote environments."
    }
}

/// t3code `LocalEnvironmentSetting` 确认弹窗文案：(标题, 描述, 确认按钮)。
pub(crate) fn local_env_confirm_copy(enabled: bool) -> (&'static str, &'static str, &'static str) {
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
pub(crate) fn local_environment_section(s: &AppState, p: Palette) -> El {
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
pub(crate) fn view(s: &AppState, p: Palette) -> El {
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
            EnvironmentsView::Map => vec![map::view(s, p)],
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
                    |s: &mut AppState, _: &mut Tx| match t3_client::onboarding::pair_remote_host(
                        &s.env_host.text,
                        &s.env_pairing_code.text,
                    ) {
                        Ok(result) => {
                            let is_first = s.env_catalog.targets.is_empty();
                            s.env_catalog.upsert_target(StoredTarget {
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
                        .font(theme::ui_font(type_::LABEL, false))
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
                    .font(theme::ui_font(ROW_DESC, false))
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
                    format!("env-lb-cycle-{idx}"),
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

pub(crate) fn env_add_dialog_inputs(s: &AppState, p: Palette) -> El {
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
                    |s| &mut s.env_host,
                    p,
                )))
                .child(col().w(160.0).child(env_text_field(
                    "env-pairing-input",
                    "Pairing code",
                    "PAIRCODE",
                    &s.env_pairing_code,
                    |s| &mut s.env_pairing_code,
                    p,
                ))),
        )
        .child(
            text("Paste a full pairing URL here to fill both fields automatically.")
                .font(theme::ui_font(TextStyle::new(10.0, 400.0), false))
                .color(p.muted)
                .selectable(true)
                .selection_color(selection_color(p)),
        )
}
