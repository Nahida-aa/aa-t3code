//! Settings → Environments 的地图视图（t3code `FleetCanvas` / `FleetScene` / `FleetDetails` 对齐）。
//!
//! 当前客户端只有单连接模型（当前环境 + 已保存的远端配对），因此不渲染 peer link / T3 Connect
//! 节点与 `Link several…`；地图节点、路线状态、点阵背景、工具栏、图例、缩放与详情栏按上游细节对齐。

use super::{
    EnvironmentKind, EnvironmentRowData, environment_row, environment_status_text,
    environment_subtitle,
};
use crate::app::{AppState, reconnect};
use crate::settings::{SETTINGS_PAGE_W, info_label};
use rune::tok::type_;
use rune::{
    Color, El, LineCap, Shape, StrokeStyle, TextStyle, Tx, canvas, col, el, icon, row, text,
    text_input,
};

use crate::settings::{ROW_DESC, selection_color};
use crate::theme::{self, Palette};
use aa_ui_rune::icons;

/// 地图列/节点尺寸，对齐 t3code `FleetMetrics`（app 136×44、card 164×68、app→card 间距 310）。
pub(crate) const MAP_CLIENT_W: f32 = 136.0;

pub(crate) const MAP_CLIENT_H: f32 = 44.0;

pub(crate) const MAP_ENV_W: f32 = 164.0;

pub(crate) const MAP_ENV_H: f32 = 68.0;

pub(crate) const MAP_COLUMN_GAP: f32 = 310.0 - MAP_CLIENT_W;

pub(crate) const MAP_HEADER_H: f32 = 28.0;

pub(crate) const MAP_ENV_GAP: f32 = 28.0;

/// t3code `Inline` 点阵背景间距（`backgroundSize: 24 * scale`）。
pub(crate) const MAP_GRID_STEP: f32 = 24.0;

/// 路线状态子集：当前单路线环境只有 In use / Offline；Standby 保留给图例与后续多路线。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MapRouteState {
    InUse,
    Standby,
    Offline,
}

/// t3code `routeState(environment, routeId)` 的单路线版本：
/// 关闭/未连接环境走 idle/down（同为 Offline 虚线），当前已连接环境为 in-use。
pub(crate) fn map_route_state(is_current: bool, enabled: bool, connected: bool) -> MapRouteState {
    if !enabled {
        MapRouteState::Offline
    } else if is_current && connected {
        MapRouteState::InUse
    } else {
        MapRouteState::Offline
    }
}

/// t3code `ROUTE_STYLES` 的线宽/虚线部分（颜色由 `map_route_color` 决定）。
pub(crate) fn map_route_stroke(state: MapRouteState) -> (f32, &'static [f32]) {
    match state {
        MapRouteState::InUse => (1.75, &[]),
        MapRouteState::Standby => (1.0, &[]),
        MapRouteState::Offline => (1.0, &[4.0, 4.0]),
    }
}

/// t3code `ROUTE_STYLES` 的配色：in-use 用 success，其余 muted-foreground/60。
pub(crate) fn map_route_color(state: MapRouteState, p: Palette) -> Color {
    match state {
        MapRouteState::InUse => p.success,
        MapRouteState::Standby | MapRouteState::Offline => p.muted.alpha(0.6),
    }
}

pub(crate) fn map_search_status(query: &str, match_count: usize) -> Option<String> {
    if query.is_empty() {
        None
    } else if match_count == 0 {
        Some("No machine by that name".to_owned())
    } else {
        Some(format!(
            "{match_count} {}",
            if match_count == 1 { "match" } else { "matches" }
        ))
    }
}

pub(crate) fn map_summary(count: usize) -> String {
    format!(
        "{count} {}, no links",
        if count == 1 { "machine" } else { "machines" }
    )
}

pub(crate) fn map_client_detail(connected: usize, total: usize) -> String {
    format!("{connected} of {total} connected")
}

#[derive(Clone)]
struct MapNode {
    id: String,
    label: String,
    subtitle: String,
    kind: EnvironmentKind,
    client: bool,
    enabled: bool,
    pinned: bool,
    saved: bool,
    is_current: bool,
}

/// t3code `EnvironmentsMap` 的节点图：`FleetCanvas` + `FleetDetails` 外观。
pub(crate) fn view(s: &AppState, p: Palette) -> El {
    let query = s.env_map_query.text.trim().to_lowercase();
    let current_id = s.server_info.environment_id.clone();
    let connected = s.rx.is_some();

    // `EnvironmentsMap.tsx:343`：`clientLabel: isElectron ? "This device" : "This browser"`，
    // 客户端节点图标是 `AppWindowIcon`（EnvironmentsMap.tsx:2026），不是机器图标。
    let client_node = MapNode {
        id: "client".to_owned(),
        label: "This device".to_owned(),
        subtitle: String::new(),
        kind: EnvironmentKind::Client,
        client: true,
        enabled: true,
        pinned: false,
        saved: false,
        is_current: false,
    };

    // 对齐 `buildFleetGraph`：本机环境始终是 `Environments` 列中的一张卡片，
    // 与 `This app` 客户端节点分列显示，而不是把本机当成客户端节点。
    let mut entries = crate::settings::environments::environment_entries(s);
    entries.sort_by_key(|entry| std::cmp::Reverse(entry.pinned));
    let local_entry = entries
        .iter()
        .find(|entry| entry.target.environment_id() == current_id);
    let local_label = local_entry
        .map(|entry| entry.target.label().to_owned())
        .unwrap_or_else(|| info_label(s));
    let local_enabled = local_entry.map(|entry| entry.enabled).unwrap_or(true);
    let local_catalog_entry = local_entry.cloned().unwrap_or_else(|| {
        t3_client::connection::catalog::ConnectionCatalogEntry::new(
            t3_client::connection::model::ConnectionTarget::primary(
                current_id.clone(),
                info_label(s),
                t3_protocol::http_base_url(&s.server_url),
                s.server_url.clone(),
            ),
            None,
            local_enabled,
        )
    });
    // 当前环境始终作为派生 entry 存在（`environment_entries`），详情行需要完整操作。
    let local_saved = true;
    let mut env_nodes: Vec<MapNode> = vec![MapNode {
        id: current_id.clone(),
        label: local_label,
        subtitle: environment_status_text(s, &local_catalog_entry),
        kind: s.server_info.machine_kind,
        client: false,
        enabled: local_enabled,
        pinned: s.env_catalog.is_pinned(&current_id),
        saved: local_saved,
        is_current: true,
    }];
    for entry in &entries {
        let environment_id = entry.target.environment_id();
        if environment_id == current_id || entry.target.is_primary() {
            continue;
        }
        env_nodes.push(MapNode {
            id: environment_id.to_owned(),
            label: entry.target.label().to_owned(),
            subtitle: environment_status_text(s, entry),
            kind: EnvironmentKind::Server,
            client: false,
            enabled: entry.enabled,
            pinned: entry.pinned,
            saved: true,
            is_current: false,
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
    let search_status = map_search_status(&query, match_count);
    let summary = map_summary(count);
    let first_match_id = if query.is_empty() {
        None
    } else {
        env_nodes
            .iter()
            .zip(&matches)
            .find(|(_, hit)| **hit)
            .map(|(node, _)| node.id.clone())
    };

    // t3code `FleetCanvas` 的缩放：未手动缩放 = 自动 fit（`held === null`）；按钮以
    // 0.8 / 1.25 步进改变 z，Fit 复位自动适配并禁用自身。
    let z = s.env_map_zoom.unwrap_or(1.0).clamp(0.5, 2.0);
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

    // 画布点阵：`radial-gradient(circle, var(--border) 1px, transparent 1.5px)` + 24*scale。
    let mut grid = Shape::new();
    let grid_step = MAP_GRID_STEP * z;
    let grid_cols = (canvas_w / grid_step).ceil() as i32 + 1;
    let grid_rows = (canvas_h / grid_step).ceil() as i32 + 1;
    for row_idx in 0..grid_rows {
        for col_idx in 0..grid_cols {
            let x = col_idx as f32 * grid_step + grid_step / 2.0;
            let y = row_idx as f32 * grid_step + grid_step / 2.0;
            grid = grid.rounded_rect([x - 1.0, y - 1.0, 2.0, 2.0], 1.0, p.border);
        }
    }

    // 路线从客户端节点右缘出发，以 S 曲线接到每张环境卡片左缘；线型按路线状态。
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
        let state = map_route_state(node.is_current, node.enabled, connected);
        let (width, dash) = map_route_stroke(state);
        let scaled_dash: Vec<f32> = dash.iter().map(|value| value * z).collect();
        let style = StrokeStyle::new()
            .with_cap(LineCap::Round)
            .with_dash_array(&scaled_dash);
        wires = wires.stroke_svg_styled(&d, width * z, &style, map_route_color(state, p));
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
            if client_selected { 2.0 } else { 1.0 },
            if client_selected {
                p.accent
            } else {
                p.fg.alpha(0.25)
            },
        )
        .fill(p.card)
        .role("button")
        .label(client_node.label.clone())
        .on_press(|s: &mut AppState, _: &mut Tx| {
            s.env_map_selected = if s.env_map_selected.as_deref() == Some("client") {
                None
            } else {
                Some("client".to_owned())
            };
        })
        .child(icon(&icons::APP_WINDOW, 16.0).color(p.muted))
        .child(
            text(client_node.label.clone())
                .font(theme::ui_font(TextStyle::new(12.0, 600.0), false))
                .color(p.fg)
                .selectable(true)
                .selection_color(selection_color(p)),
        );

    let mut cards = Vec::new();
    for (idx, node) in env_nodes.iter().enumerate() {
        let y = env_top + idx as f32 * (env_h + env_gap);
        let id = node.id.clone();
        let is_selected = selected_id == Some(node.id.as_str());
        let status_color = if node.enabled && node.is_current && connected {
            p.success
        } else {
            p.muted.alpha(0.4)
        };
        let content_opacity = if node.enabled { 1.0 } else { 0.7 };
        let card_opacity = if matches[idx] { 1.0 } else { 0.4 };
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
                    if is_selected { 2.0 } else { 1.0 },
                    if is_selected {
                        p.accent
                    } else if node.enabled {
                        p.fg.alpha(0.2)
                    } else {
                        p.muted.alpha(0.25)
                    },
                )
                .fill(p.card)
                .opacity(card_opacity)
                .role("button")
                .label(node.label.clone())
                .on_press(move |s: &mut AppState, _: &mut Tx| {
                    s.env_map_selected = if s.env_map_selected.as_deref() == Some(id.as_str()) {
                        None
                    } else {
                        Some(id.clone())
                    };
                })
                .child(
                    el().w(24.0)
                        .h(24.0)
                        .radius(6.0)
                        .fill(p.input)
                        .center()
                        .opacity(content_opacity)
                        .child(icon(node.kind.icon(), 14.0).color(p.icon_muted))
                        .child(
                            el().key(format!("env-map-node-{}-status", idx + 1))
                                .absolute(18.0, 18.0)
                                .w(10.0)
                                .h(10.0)
                                .radius(5.0)
                                .border(2.0, p.card)
                                .fill(status_color),
                        ),
                )
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .gap(2.0)
                        .opacity(content_opacity)
                        .child(
                            text(node.label.clone())
                                .font(theme::ui_font(TextStyle::new(12.0, 600.0), false))
                                .color(p.fg)
                                .wrap()
                                .max_lines(2)
                                .selectable(true)
                                .selection_color(selection_color(p)),
                        )
                        .child(
                            text(node.subtitle.clone())
                                .font(theme::ui_font(TextStyle::new(10.0, 400.0), false))
                                .color(p.muted)
                                .max_lines(1)
                                .selectable(true)
                                .selection_color(selection_color(p)),
                        ),
                ),
        );
    }

    let mut search_box = row()
        .key("env-map-search-row")
        .w(192.0)
        .h(26.0)
        .px(8.0)
        .gap(6.0)
        .radius(6.0)
        .center()
        .border(1.0, p.input)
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
                .on_edit(|s: &mut AppState| &mut s.env_map_query)
                .on_submit(move |s: &mut AppState, _: &mut Tx| {
                    if let Some(id) = first_match_id.clone() {
                        s.env_map_selected = Some(id);
                    }
                }),
        );
    if let Some(status) = search_status {
        search_box = search_box.child(
            text(status)
                .key("env-map-search-status")
                .font(theme::ui_font(TextStyle::new(10.0, 400.0), false))
                .color(p.muted)
                .role("status")
                .selectable(true)
                .selection_color(selection_color(p)),
        );
    }
    let toolbar = row()
        .key("env-map-toolbar")
        .w_full()
        .min_h(32.0)
        .px(12.0)
        .py(6.0)
        .gap(12.0)
        .items_center()
        .border_sides([0.0, 0.0, 1.0, 0.0], p.border.alpha(0.6))
        .fill(p.bg.alpha(0.5))
        .child(search_box)
        .child(el().grow(1.0))
        // 上游 `Link several…` 仅在有 `linking === "ready"` 的环境时显示；当前客户端没有
        // peer link 能力，因此不渲染该按钮，避免出现无行为的占位。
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
                .child(icon(&icons::CIRCLE_HELP_1, 14.0).color(p.icon_muted)),
        );
    let help_popover = if s.env_map_help_open {
        let help_line = |key: &'static str, copy: &'static str| {
            row()
                .key(key)
                .gap(6.0)
                .items_start()
                .child(
                    text("•".to_owned())
                        .font(theme::ui_font(ROW_DESC, false))
                        .color(p.muted),
                )
                .child(
                    text(copy.to_owned())
                        .font(theme::ui_font(ROW_DESC, false))
                        .max_w(178.0)
                        .wrap()
                        .color(p.muted)
                        .selectable(true)
                        .selection_color(selection_color(p)),
                )
        };
        Some(
            col()
                .key("env-map-help-popover")
                .absolute(SETTINGS_PAGE_W - 220.0, 38.0)
                .w(208.0)
                .px(12.0)
                .py(10.0)
                .gap(6.0)
                .radius(8.0)
                .border(1.0, p.input)
                .fill(p.surface_overlay)
                .child(help_line(
                    "env-map-help-select",
                    "Select a machine to manage it.",
                ))
                .child(help_line(
                    "env-map-help-link",
                    "A link reaches one machine and stops there.",
                )),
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
                .font(theme::ui_font(TextStyle::new(10.0, 500.0), false))
                .color(p.muted)
                .absolute(client_x, top)
                .selectable(true)
                .selection_color(selection_color(p)),
        )
        .child(
            text("Environments")
                .key("env-map-col-environments")
                .font(theme::ui_font(TextStyle::new(10.0, 500.0), false))
                .color(p.muted)
                .absolute(env_x, top)
                .selectable(true)
                .selection_color(selection_color(p)),
        );

    let map_canvas = el()
        .key("env-map-canvas")
        .w_full()
        .h(canvas_h)
        .fill(p.bg.alpha(0.5))
        .child(
            canvas(grid)
                .key("env-map-grid")
                .absolute(0.0, 0.0)
                .w(canvas_w)
                .h(canvas_h),
        )
        .child(
            canvas(wires)
                .key("env-map-wires")
                .absolute(0.0, 0.0)
                .w(canvas_w)
                .h(canvas_h),
        )
        .child(column_titles)
        .child(client_card)
        .children(cards);

    // `FleetDetails`：未选中节点时显示 `FleetSummary`；选中客户端时是 ClientDetails；
    // 选中环境时复用统一的 `EnvironmentRow`（带 Pin/Switch/More 操作）与 Reconnect 行。
    let details_body = if let Some(selected_node) = selected_entry.as_ref() {
        if selected_node.client {
            let connected_hosts = env_nodes
                .iter()
                .filter(|node| node.enabled && node.is_current && connected)
                .count();
            col()
                .key("env-map-client-details")
                .w_full()
                .px(16.0)
                .py(12.0)
                .gap(8.0)
                .child(
                    row()
                        .key("env-map-client-heading")
                        .gap(8.0)
                        .items_center()
                        .child(
                            text(selected_node.label.clone())
                                .key("env-map-client-title")
                                .font(theme::ui_font(TextStyle::new(14.0, 500.0), false))
                                .color(p.fg)
                                .selectable(true)
                                .selection_color(selection_color(p)),
                        )
                        .child(
                            text(map_client_detail(connected_hosts, count))
                                .key("env-map-client-detail")
                                .font(theme::ui_font(type_::LABEL, false))
                                .color(p.muted)
                                .selectable(true)
                                .selection_color(selection_color(p)),
                        ),
                )
                .child(
                    text("Each line from here is a saved route to an environment.".to_owned())
                        .key("env-map-client-description")
                        .font(theme::ui_font(type_::LABEL, false))
                        .color(p.muted)
                        .wrap()
                        .selectable(true)
                        .selection_color(selection_color(p)),
                )
        } else {
            let selected_entry = entries
                .iter()
                .find(|entry| entry.target.environment_id() == selected_node.id)
                .cloned()
                .unwrap_or_else(|| local_catalog_entry.clone());
            let subtitle = environment_subtitle(s, &selected_entry);
            let mut details = col()
                .key("env-map-details-body")
                .w_full()
                .child(environment_row(
                    EnvironmentRowData {
                        key: "env-map-details-row".to_owned(),
                        environment_id: &selected_node.id,
                        kind: selected_node.kind,
                        label: &selected_node.label,
                        subtitle: &subtitle,
                        subtitle_extra: None,
                        enabled: selected_node.enabled,
                        saved_actions: selected_node.saved,
                        pinned: selected_node.pinned,
                        active: selected_node.is_current && selected_node.enabled && connected,
                    },
                    p,
                ));
            if selected_node.saved
                && let Some(panel) =
                    super::routes_list::routes_list(s, p, &selected_node.id, "env-map-details")
            {
                details = details.child(panel);
            }
            if selected_node.saved
                && selected_node.is_current
                && selected_node.enabled
                && !connected
                && s.launch.is_some()
            {
                details = details.child(
                    row()
                        .key("env-map-reconnect")
                        .w_full()
                        .px(16.0)
                        .py(10.0)
                        .gap(8.0)
                        .items_center()
                        .border_sides([1.0, 0.0, 0.0, 0.0], p.border.alpha(0.6))
                        .child(
                            text("Not connected".to_owned())
                                .font(theme::ui_font(type_::LABEL, false))
                                .color(p.muted)
                                .selectable(true)
                                .selection_color(selection_color(p)),
                        )
                        .child(
                            row()
                                .key("env-map-reconnect-action")
                                .h(24.0)
                                .px(8.0)
                                .radius(6.0)
                                .center()
                                .border(1.0, p.input)
                                .hover(p.hover)
                                .role("button")
                                .label("Reconnect")
                                .on_press(|s: &mut AppState, _: &mut Tx| reconnect(s))
                                .child(
                                    text("Reconnect".to_owned())
                                        .font(theme::ui_font(TextStyle::new(12.0, 500.0), false))
                                        .color(p.fg)
                                        .selectable(true)
                                        .selection_color(selection_color(p)),
                                ),
                        ),
                );
            }
            details
        }
    } else {
        col()
            .key("env-map-summary")
            .w_full()
            .px(16.0)
            .py(12.0)
            .child(
                text(summary)
                    .key("env-map-summary-title")
                    .font(theme::ui_font(TextStyle::new(14.0, 500.0), false))
                    .color(p.fg)
                    .selectable(true)
                    .selection_color(selection_color(p)),
            )
    };
    let details = col()
        .key("env-map-details")
        .w_full()
        .min_h(80.0)
        .border_sides([1.0, 0.0, 0.0, 0.0], p.border.alpha(0.6))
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
pub(crate) fn map_legend_bar(s: &AppState, p: Palette) -> El {
    let legend_item = |key: &str, label: &str, state: MapRouteState| {
        let (width, dash) = map_route_stroke(state);
        let style = StrokeStyle::new()
            .with_cap(LineCap::Round)
            .with_dash_array(dash);
        row()
            .key(key)
            .gap(6.0)
            .items_center()
            .child(
                canvas(Shape::new().stroke_svg_styled(
                    "M0 2H18",
                    width + 0.25,
                    &style,
                    map_route_color(state, p),
                ))
                .w(18.0)
                .h(4.0),
            )
            .child(
                text(label.to_owned())
                    .font(theme::ui_font(TextStyle::new(10.0, 400.0), false))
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
            MapRouteState::InUse,
        ))
        .child(legend_item(
            "env-map-legend-standby",
            "Standby",
            MapRouteState::Standby,
        ))
        .child(legend_item(
            "env-map-legend-offline",
            "Offline",
            MapRouteState::Offline,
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
                        .font(theme::ui_font(TextStyle::new(10.0, 400.0), false))
                        .color(p.muted)
                        .selectable(true)
                        .selection_color(selection_color(p)),
                ),
        );

    let is_fit = s.env_map_zoom.is_none();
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
        .border(1.0, p.input.alpha(0.6))
        .fill(p.surface_overlay.alpha(0.9))
        .child(zoom_btn(
            "env-map-zoom-out",
            "Zoom out",
            &icons::MINUS,
            |s| {
                let z = s.env_map_zoom.unwrap_or(1.0);
                s.env_map_zoom = Some((z * 0.8).clamp(0.5, 2.0));
            },
        ))
        .child(zoom_btn(
            "env-map-zoom-in",
            "Zoom in",
            &icons::PLUS_1,
            |s| {
                let z = s.env_map_zoom.unwrap_or(1.0);
                s.env_map_zoom = Some((z * 1.25).clamp(0.5, 2.0));
            },
        ))
        .child(
            zoom_btn(
                "env-map-zoom-fit",
                "Fit the map to view",
                &icons::MAXIMIZE_1,
                |s| s.env_map_zoom = None,
            )
            .disabled(is_fit)
            .opacity(if is_fit { 0.4 } else { 1.0 }),
        );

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn route_state_marks_connected_current_in_use_and_rest_offline() {
        assert_eq!(map_route_state(true, true, true), MapRouteState::InUse);
        assert_eq!(map_route_state(true, false, true), MapRouteState::Offline);
        assert_eq!(map_route_state(true, true, false), MapRouteState::Offline);
        assert_eq!(map_route_state(false, true, true), MapRouteState::Offline);
    }

    #[test]
    fn route_strokes_match_upstream_widths_and_dash() {
        assert_eq!(map_route_stroke(MapRouteState::InUse), (1.75, &[][..]));
        assert_eq!(map_route_stroke(MapRouteState::Standby), (1.0, &[][..]));
        assert_eq!(
            map_route_stroke(MapRouteState::Offline),
            (1.0, &[4.0, 4.0][..])
        );
    }

    #[test]
    fn search_status_and_summary_copy_match_upstream() {
        assert_eq!(map_search_status("", 0), None);
        assert_eq!(
            map_search_status("dev", 0),
            Some("No machine by that name".to_owned())
        );
        assert_eq!(map_search_status("dev", 1), Some("1 match".to_owned()));
        assert_eq!(map_search_status("dev", 3), Some("3 matches".to_owned()));
        assert_eq!(map_summary(1), "1 machine, no links");
        assert_eq!(map_summary(2), "2 machines, no links");
        assert_eq!(map_client_detail(1, 2), "1 of 2 connected");
    }
}
