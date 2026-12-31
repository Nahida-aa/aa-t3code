//! t3code `EnvironmentRoutesList`：已保存环境的路线列表（按偏好顺序），
//! 对齐上游 `EnvironmentRoutesList.tsx` 的 `In use` / `Sign-in refused` 徽标、
//! 地址与自动发现/Connect 配对注解、重排与删除动作及 `Add route`。

use rune::{El, Tx, col, el, icon, row, text};
use t3_client::connection::routes::{
    can_remove_route, connection_route_address, connection_route_id, connection_route_label_text,
    connection_routes, is_learned, is_paired_over_connect,
};

use crate::app::{AppState, persist_env_catalog};
use crate::settings::{ROW_DESC, ROW_TITLE, selection_color, styled_action_button};
use crate::theme::{self, Palette};
use aa_ui_rune::icons;

/// 上游 `EnvironmentRoutesList` 的列表体；`key_prefix` 区分 List 行与 Map 详情。
pub(crate) fn routes_list(
    s: &AppState,
    p: Palette,
    environment_id: &str,
    key_prefix: &str,
) -> Option<El> {
    let entry = crate::settings::environments::environment_entries(s)
        .into_iter()
        .find(|entry| entry.target.environment_id() == environment_id)?;
    let routes = connection_routes(&entry);
    let active_route_id = s
        .env_catalog
        .last_connected_routes_map()
        .into_iter()
        .find(|(env, _)| env == environment_id)
        .map(|(_, route_id)| route_id)
        .or_else(|| {
            // Primary 不写入 catalog 的 lastConnectedRoute；已连接时用其派生 route id "primary"。
            let presentation = super::environment_presentation(s, &entry);
            (presentation.connection.phase
                == t3_client::connection::presentation::EnvironmentConnectionPhase::Connected
                && entry.target.is_primary())
            .then(|| "primary".to_owned())
        });
    let refused = s
        .env_connection_states
        .get(environment_id)
        .map(|state| state.refused_route_ids.as_slice())
        .unwrap_or(&[]);

    let mut body = col()
        .key(format!("{key_prefix}-routes-list"))
        .w_full()
        .px(16.0)
        .py(8.0)
        .gap(2.0);
    for (index, route) in routes.iter().enumerate() {
        let id = connection_route_id(&route.target);
        let in_use = active_route_id.as_deref() == Some(id.as_str());
        let is_refused = refused.contains(&id);
        let removable = can_remove_route(&routes, route);
        body = body.child(route_row(
            s,
            p,
            environment_id,
            &format!("{key_prefix}-route-{index}"),
            route,
            index,
            routes.len(),
            in_use,
            is_refused,
            removable,
        ));
    }
    let env_for_add = environment_id.to_owned();
    body = body.child(styled_action_button(
        format!("{key_prefix}-routes-add"),
        "Add route",
        0.0,
        rune::Color::TRANSPARENT,
        p,
        move |s: &mut AppState, _: &mut Tx| {
            crate::settings::environments::environments::add_environment_dialog::open_for_route(
                s,
                &env_for_add,
            );
        },
    ));
    Some(
        el().key(format!("{key_prefix}-routes-panel"))
            .w_full()
            .border_sides([1.0, 0.0, 0.0, 0.0], p.border.alpha(0.6))
            .child(body),
    )
}

#[allow(clippy::too_many_arguments)]
fn route_row(
    _s: &AppState,
    p: Palette,
    environment_id: &str,
    key: &str,
    route: &t3_client::connection::catalog::ConnectionRoute,
    index: usize,
    total: usize,
    in_use: bool,
    is_refused: bool,
    removable: bool,
) -> El {
    let label = connection_route_label_text(route);
    let address = connection_route_address(route);
    let route_id = connection_route_id(&route.target);
    let env_up = environment_id.to_owned();
    let env_down = environment_id.to_owned();
    let env_remove = environment_id.to_owned();
    let route_up = route_id.clone();
    let route_down = route_id.clone();
    let route_remove = route_id.clone();

    let mut title = row().key(format!("{key}-title")).w_full().gap(6.0).child(
        text(label.clone())
            .font(theme::ui_font(ROW_TITLE, false))
            .color(p.fg)
            .selectable(true)
            .selection_color(selection_color(p)),
    );
    if in_use {
        title = title.child(badge(
            format!("{key}-in-use"),
            "In use",
            p.success.alpha(0.12),
            p.success_foreground,
            p,
        ));
    }
    if is_refused {
        title = title.child(badge(
            format!("{key}-refused"),
            "Sign-in refused",
            p.destructive.alpha(0.08),
            p.error_foreground,
            p,
        ));
    }
    let mut info = title;
    let has_address = address.is_some();
    if let Some(address) = address {
        let mut suffix = String::new();
        if is_learned(route) {
            suffix.push_str(" · found automatically");
        }
        if is_paired_over_connect(route) {
            suffix.push_str(" · paired directly");
        }
        info = info.child(
            row().key(format!("{key}-address")).w_full().child(
                text(format!("{address}{suffix}"))
                    .font(theme::ui_font(ROW_DESC, false))
                    .color(p.muted)
                    .wrap()
                    .selectable(true)
                    .selection_color(selection_color(p)),
            ),
        );
    }
    if is_refused && has_address {
        info = info.child(
            text("The host refused this device's sign-in. Pair this address again with Add route.")
                .key(format!("{key}-refused-hint"))
                .font(theme::ui_font(ROW_DESC, false))
                .color(p.muted)
                .wrap()
                .selectable(true)
                .selection_color(selection_color(p)),
        );
    }

    let mut controls = row()
        .key(format!("{key}-controls"))
        .gap(2.0)
        .shrink()
        .child(icon_button(
            format!("{key}-up"),
            &icons::ARROW_UP,
            "Move route up",
            index > 0,
            p,
            move |s: &mut AppState, _: &mut Tx| {
                if s.env_catalog.reorder_routes_up(&env_up, &route_up) {
                    persist_env_catalog(s);
                }
            },
        ))
        .child(icon_button(
            format!("{key}-down"),
            &icons::ARROW_DOWN,
            "Move route down",
            index + 1 < total,
            p,
            move |s: &mut AppState, _: &mut Tx| {
                if s.env_catalog.reorder_routes_down(&env_down, &route_down) {
                    persist_env_catalog(s);
                }
            },
        ));
    if removable {
        controls = controls.child(icon_button(
            format!("{key}-remove"),
            &icons::X,
            "Remove route",
            true,
            p,
            move |s: &mut AppState, _: &mut Tx| {
                s.env_catalog.remove_route(&env_remove, &route_remove);
                persist_env_catalog(s);
            },
        ));
    }
    row()
        .key(key)
        .w_full()
        .py(8.0)
        .gap(8.0)
        .items_center()
        .child(
            col()
                .key(format!("{key}-info"))
                .grow(1.0)
                .min_w(0.0)
                .gap(3.0)
                .child(info),
        )
        .child(controls)
}

fn badge(key: String, label: &'static str, bg: rune::Color, fg: rune::Color, p: Palette) -> El {
    row().key(key).px(4.0).py(1.0).radius(4.0).fill(bg).child(
        text(label.to_owned())
            .font(theme::ui_font(ROW_DESC, false))
            .color(fg)
            .selectable(true)
            .selection_color(selection_color(p)),
    )
}

fn icon_button(
    key: String,
    glyph: &'static rune::Icon,
    label: &'static str,
    enabled: bool,
    p: Palette,
    handler: impl Fn(&mut AppState, &mut Tx) + 'static,
) -> El {
    let mut r = row()
        .key(key)
        .w(22.0)
        .h(22.0)
        .radius(5.0)
        .center()
        .role("button")
        .label(label);
    if enabled {
        r = r.hover(p.hover).on_press(handler);
    }
    r.child(icon(glyph, 12.0).color(if enabled { p.muted } else { p.icon_muted }))
}
