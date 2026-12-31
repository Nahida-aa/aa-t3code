//! t3code `SessionPermissions`：已连接环境的会话权限列表，
//! 对齐上游 `SessionPermissions.tsx` 与 `authScopeOptions.ts`。

use rune::{El, Tx, col, el, row, text};
use t3_client::connection::presentation::EnvironmentConnectionPhase;
use t3_client::connection::session_permissions::{
    AUTH_SCOPE_OPTIONS, SessionGrantInput, SessionPermissionsView,
};

use crate::app::AppState;
use crate::settings::{GROUP_HEADING, ROW_DESC, selection_color};
use crate::theme::{self, Palette};

use super::environment_presentation;

/// `SessionPermissions` 面板体；`routeContext` 对齐上游 `routeContext` 文案。
pub(crate) fn session_permissions(
    s: &AppState,
    p: Palette,
    environment_id: &str,
    key_prefix: &str,
    route_context: bool,
) -> Option<El> {
    let entry = crate::settings::environments::environment_entries(s)
        .into_iter()
        .find(|entry| entry.target.environment_id() == environment_id)?;
    let presentation = environment_presentation(s, &entry);
    let connected = presentation.connection.phase == EnvironmentConnectionPhase::Connected;
    let session = s
        .env_server_configs
        .get(environment_id)
        .and_then(|config| config.auth.as_ref())
        .and_then(|auth| serde_json::from_value::<SessionGrantInput>(auth.clone()).ok());
    // 当前客户端没有独立的 session 获取失败信号；无 auth 数据时按上游 pending 文案处理。
    let failed = false;
    let view =
        SessionPermissionsView::from_session(session.as_ref(), connected, failed, route_context);

    let mut panel = col()
        .key(format!("{key_prefix}-permissions-panel"))
        .w_full()
        .px(16.0)
        .py(12.0)
        .gap(10.0)
        .border_sides([1.0, 0.0, 0.0, 0.0], p.border.alpha(0.6));
    match view {
        SessionPermissionsView::Unavailable(message) => {
            panel = panel.child(
                text(message)
                    .font(theme::ui_font(ROW_DESC, false))
                    .color(p.muted)
                    .wrap()
                    .selectable(true)
                    .selection_color(selection_color(p)),
            );
        }
        SessionPermissionsView::Granted {
            route_context,
            rows,
        } => {
            let description = if route_context {
                "These permissions apply to your active route. Other routes may have different permissions."
            } else {
                "These permissions apply to this client’s current connection."
            };
            panel = panel.child(
                text(description.to_owned())
                    .font(theme::ui_font(ROW_DESC, false))
                    .color(p.muted)
                    .wrap()
                    .selectable(true)
                    .selection_color(selection_color(p)),
            );
            let mut grid = col()
                .key(format!("{key_prefix}-permissions-grid"))
                .w_full()
                .gap(6.0);
            for (index, (title, description)) in AUTH_SCOPE_OPTIONS
                .iter()
                .map(|(_, title, description)| (title, description))
                .enumerate()
            {
                let granted = rows
                    .iter()
                    .find(|(row_title, _)| *row_title == *title)
                    .is_some_and(|(_, granted)| *granted);
                let state = if granted { "Allowed" } else { "Not granted" };
                grid = grid.child(
                    row()
                        .key(format!("{key_prefix}-permission-{index}"))
                        .w_full()
                        .gap(8.0)
                        .items_center()
                        .child(
                            col()
                                .grow(1.0)
                                .min_w(0.0)
                                .gap(1.0)
                                .child(
                                    text((*title).to_owned())
                                        .font(theme::ui_font(GROUP_HEADING, false))
                                        .color(p.fg)
                                        .selectable(true)
                                        .selection_color(selection_color(p)),
                                )
                                .child(
                                    text((*description).to_owned())
                                        .font(theme::ui_font(ROW_DESC, false))
                                        .color(p.muted)
                                        .wrap()
                                        .selectable(true)
                                        .selection_color(selection_color(p)),
                                ),
                        )
                        .child(
                            text(state.to_owned())
                                .key(format!("{key_prefix}-permission-{index}-state"))
                                .font(theme::ui_font(ROW_DESC, false))
                                .color(if granted {
                                    p.success_foreground
                                } else {
                                    p.muted
                                })
                                .selectable(true)
                                .selection_color(selection_color(p)),
                        ),
                );
            }
            panel = panel.child(grid);
        }
    }
    Some(
        el().key(format!("{key_prefix}-permissions"))
            .w_full()
            .child(panel),
    )
}

/// List 行 `Permissions` 按钮；与 `Routes` 按钮共用 `subtitle_toggles` 构造器。
pub(crate) fn permissions_toggle(s: &AppState, p: Palette, environment_id: &str, key: &str) -> El {
    let open = s.env_permissions_open_for.as_deref() == Some(environment_id);
    let env = environment_id.to_owned();
    row()
        .key(format!("{key}-permissions-toggle"))
        .gap(2.0)
        .center()
        .hover(p.hover)
        .role("button")
        .label("Permissions")
        .on_press(move |s: &mut AppState, _: &mut Tx| {
            s.env_permissions_open_for =
                (s.env_permissions_open_for.as_deref() != Some(&env)).then(|| env.clone());
        })
        .child(
            text("Permissions".to_owned())
                .font(theme::ui_font(ROW_DESC, false))
                .color(p.muted)
                .selectable(true)
                .selection_color(selection_color(p)),
        )
        .child(
            rune::icon(
                if open {
                    &aa_ui_rune::icons::CHEVRON_DOWN_1
                } else {
                    &aa_ui_rune::icons::CHEVRON_RIGHT_1
                },
                10.0,
            )
            .color(p.icon_muted),
        )
}
