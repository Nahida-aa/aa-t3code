//! Settings → Environments 的地图视图（t3code `FleetCanvas` 对齐）。

use super::SETTINGS_PAGE_W;
use super::environments_page::{EnvironmentKind, EnvironmentRowData, environment_row};
use super::info_label;
use rune::tok::type_;
use rune::{
    Color, El, LineCap, Shape, StrokeStyle, TextStyle, Tx, canvas, col, el, icon, row, text,
    text_input,
};

use aa_ui_rune::icons;
use t3_ui::settings::{ROW_DESC, ROW_TITLE, selection_color};
use t3_ui::theme::{self, Palette};

use crate::app::AppState;

/// 地图列/节点尺寸，对齐 t3code `FleetMetrics`（app 136×44、card 164×68、app→card 间距 310）。
pub(crate) const MAP_CLIENT_W: f32 = 136.0;

pub(crate) const MAP_CLIENT_H: f32 = 44.0;

pub(crate) const MAP_ENV_W: f32 = 164.0;

pub(crate) const MAP_ENV_H: f32 = 68.0;

pub(crate) const MAP_COLUMN_GAP: f32 = 310.0 - MAP_CLIENT_W;

pub(crate) const MAP_HEADER_H: f32 = 28.0;

pub(crate) const MAP_ENV_GAP: f32 = 28.0;

/// 路线配色对齐 `EnvironmentsMap.tsx` 的 `ROUTE_STYLES`：`in-use` 用 `text-success`
/// （深色主题 `--success: var(--color-emerald-500)` = `#10b981`，宽 1.75）；
/// 其余状态为低对比灰线。
pub(crate) fn map_route_wire(in_use: bool, p: Palette) -> (Color, f32) {
    if in_use {
        (p.success, 1.75)
    } else {
        (p.muted.alpha(0.6), 1.0)
    }
}

/// t3code `EnvironmentsMap` 的精简节点图：`FleetCanvas` + `FleetDetails` 外观，
/// 展示 This app 客户端节点、Environments 环境卡片与它们之间的路线连线。
pub(crate) fn environments_map(s: &AppState, p: Palette) -> El {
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
                                .font(theme::ui_font(TextStyle::new(12.0, 600.0), false))
                                .color(p.fg)
                                .selectable(true)
                                .selection_color(selection_color(p)),
                        )
                        .child(
                            text(node.subtitle.clone())
                                .font(theme::ui_font(TextStyle::new(11.0, 400.0), false))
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
                .font(theme::ui_font(ROW_DESC, false))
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
                        .font(theme::ui_font(type_::LABEL, false))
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
                        .font(theme::ui_font(ROW_DESC, false))
                        .max_w(184.0)
                        .wrap()
                        .color(p.muted)
                        .selectable(true)
                        .selection_color(selection_color(p)),
                )
                .child(
                    text("Shift-click or Shift-drag to select several")
                        .font(theme::ui_font(ROW_DESC, false))
                        .max_w(184.0)
                        .wrap()
                        .color(p.muted)
                        .selectable(true)
                        .selection_color(selection_color(p)),
                )
                .child(
                    text("A link reaches one machine and stops there.")
                        .font(theme::ui_font(ROW_DESC, false))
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
                .font(theme::ui_font(TextStyle::new(11.0, 500.0), false))
                .color(p.muted)
                .absolute(client_x, top)
                .selectable(true)
                .selection_color(selection_color(p)),
        )
        .child(
            text("Environments")
                .key("env-map-col-environments")
                .font(theme::ui_font(TextStyle::new(11.0, 500.0), false))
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
                    .font(theme::ui_font(ROW_TITLE, false))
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
pub(crate) fn map_legend_bar(_s: &AppState, p: Palette) -> El {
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
                        .font(theme::ui_font(TextStyle::new(10.0, 400.0), false))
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
