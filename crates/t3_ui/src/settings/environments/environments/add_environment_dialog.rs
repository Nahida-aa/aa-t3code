//! t3code `AddEnvironmentDialog`：Environments 标题行的 `Add environment` 打开的模态。
//!
//! 当前客户端只有 Remote link 配对能力（无 SSH 桌面桥），因此只渲染 Remote link
//! 模式卡片与 host/pairing code 字段；提交复用 `t3_client::onboarding` 的配对逻辑。

use rune::tok::type_;
use rune::{El, TextEdit, TextStyle, Tx, col, el, icon, row, text, text_input};
use rune_kit::headless;

use crate::app::{AppState, persist_env_catalog};
use crate::settings::{glass_scrim_alpha, selection_color};
use crate::theme::{self, Palette, color};
use aa_ui_rune::icons;

/// 打开 `AddEnvironmentDialog`：每次打开都是干净的表单。
pub(crate) fn open(s: &mut AppState) {
    reset_form(s);
    s.env_add_route_for = None;
    s.env_add_open = true;
}

/// 以 `Add route` 模式打开，配对成功后把新路线插入目标环境。
pub(crate) fn open_for_route(s: &mut AppState, environment_id: &str) {
    reset_form(s);
    s.env_add_route_for = Some(environment_id.to_owned());
    s.env_add_open = true;
}

/// 关闭并重置表单（对齐上游 `handleOpenChange(false)` 清空字段与错误）。
pub(crate) fn close(s: &mut AppState) {
    s.env_add_open = false;
    s.env_add_route_for = None;
    reset_form(s);
}

fn reset_form(s: &mut AppState) {
    s.env_error.clear();
    s.env_host.text.clear();
    s.env_host.set_caret(0);
    s.env_pairing_code.text.clear();
    s.env_pairing_code.set_caret(0);
}

fn submit(s: &mut AppState) {
    let (host, pairing_code) = match t3_client::onboarding::parse_remote_pairing_fields(
        &s.env_host.text,
        &s.env_pairing_code.text,
    ) {
        Ok(fields) => fields,
        Err(error) => {
            s.env_error = error;
            return;
        }
    };
    match t3_client::onboarding::pair_remote_host(&host, &pairing_code) {
        Ok(result) => {
            let registration = result.registration();
            if let Some(environment_id) = s.env_add_route_for.clone() {
                add_route_to_environment(s, &environment_id, &registration);
            } else {
                s.env_catalog.register_connection(&registration);
            }
            persist_env_catalog(s);
            close(s);
        }
        Err(error) => s.env_error = error,
    }
}

fn add_route_to_environment(
    s: &mut AppState,
    environment_id: &str,
    registration: &t3_client::connection::catalog::ConnectionRegistration,
) {
    if !s
        .env_catalog
        .add_route_from_registration(environment_id, registration)
    {
        s.env_error = "This route is already saved.".to_owned();
    }
}

fn field_label(label: &'static str, p: Palette) -> El {
    text(label.to_owned())
        .font(theme::ui_font(TextStyle::new(12.0, 500.0), false))
        .color(p.fg)
        .selectable(true)
        .selection_color(selection_color(p))
}

fn field_input(
    key: &'static str,
    placeholder: &'static str,
    field: &TextEdit,
    select: fn(&mut AppState) -> &mut TextEdit,
    p: Palette,
) -> El {
    row()
        .w_full()
        .h(32.0)
        .px(10.0)
        .radius(6.0)
        .border(1.0, p.input)
        .items_center()
        .child(
            text_input(field, TextStyle::new(13.0, 400.0))
                .key(key)
                .single_line()
                .grow(1.0)
                .min_w(0.0)
                .color(p.fg)
                .placeholder(placeholder, p.muted)
                .label(placeholder)
                .on_edit(select),
        )
}

fn close_button(key: &'static str, p: Palette, on_press: fn(&mut AppState)) -> El {
    row()
        .key(key)
        .w(28.0)
        .h(28.0)
        .shrink()
        .radius(6.0)
        .center()
        .hover(p.hover)
        .role("button")
        .label("Close")
        .on_press(move |s: &mut AppState, _: &mut Tx| on_press(s))
        .child(icon(&icons::X, 16.0).color(p.muted))
}

fn connection_mode_card(p: Palette) -> El {
    row()
        .key("env-add-mode-remote")
        .w_full()
        .min_h(96.0)
        .px(16.0)
        .py(16.0)
        .gap(12.0)
        .items_start()
        .radius(8.0)
        .border(1.0, p.accent.alpha(0.5))
        .fill(p.selected)
        .role("radio")
        .checked(true)
        .label("Remote link")
        .child(
            el().w(32.0)
                .h(32.0)
                .shrink()
                .radius(6.0)
                .border(1.0, p.accent.alpha(0.3))
                .fill(p.accent.alpha(0.1))
                .center()
                .child(icon(&icons::CHEVRONS_LEFT_RIGHT_ELLIPSIS, 16.0).color(p.accent)),
        )
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(4.0)
                .child(
                    text("Remote link".to_owned())
                        .font(theme::ui_font(TextStyle::new(14.0, 500.0), false))
                        .color(p.fg)
                        .selectable(true)
                        .selection_color(selection_color(p)),
                )
                .child(
                    text("Enter a backend host and pairing code.".to_owned())
                        .font(theme::ui_font(TextStyle::new(12.0, 400.0), false))
                        .color(p.muted)
                        .wrap()
                        .selectable(true)
                        .selection_color(selection_color(p)),
                ),
        )
}

pub(crate) fn dialog(s: &AppState, p: Palette, layer: &mut Vec<El>) {
    if !s.env_add_open {
        return;
    }

    let route_mode = s.env_add_route_for.is_some();
    let title = if route_mode {
        "Add route"
    } else {
        "Add Environment"
    };
    let description = if route_mode {
        "Pair another route to this environment."
    } else {
        "Pair another environment to this client."
    };
    let submit_label = if route_mode {
        "Add route"
    } else {
        "Add environment"
    };

    let header = row()
        .key("env-add-header")
        .w_full()
        .px(24.0)
        .py(20.0)
        .gap(12.0)
        .items_start()
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(6.0)
                .child(
                    text(title.to_owned())
                        .key("env-add-title")
                        .font(theme::ui_font(TextStyle::new(18.0, 600.0), false))
                        .color(p.fg)
                        .selectable(true)
                        .selection_color(selection_color(p)),
                )
                .child(
                    text(description.to_owned())
                        .key("env-add-description")
                        .font(theme::ui_font(type_::LABEL, false))
                        .color(p.muted)
                        .wrap()
                        .selectable(true)
                        .selection_color(selection_color(p)),
                ),
        )
        .child(close_button("env-add-close", p, close));

    let fields = row()
        .key("env-add-fields")
        .w_full()
        .gap(12.0)
        .items_end()
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(6.0)
                .child(field_label("Host", p))
                .child(field_input(
                    "env-host-input",
                    "backend.example.com",
                    &s.env_host,
                    |s| &mut s.env_host,
                    p,
                )),
        )
        .child(
            col()
                .w(160.0)
                .shrink()
                .gap(6.0)
                .child(field_label("Pairing code", p))
                .child(field_input(
                    "env-pairing-input",
                    "PAIRCODE",
                    &s.env_pairing_code,
                    |s| &mut s.env_pairing_code,
                    p,
                )),
        );

    let submit_button = row()
        .key("env-add-submit")
        .w_full()
        .h(32.0)
        .gap(6.0)
        .radius(8.0)
        .center()
        .border(1.0, p.input)
        .hover(p.hover)
        .role("button")
        .label(submit_label)
        .on_press(|s: &mut AppState, _: &mut Tx| submit(s))
        .child(icon(&icons::PLUS_1, 14.0).color(p.fg))
        .child(
            text(submit_label.to_owned())
                .font(theme::ui_font(TextStyle::new(13.0, 500.0), false))
                .color(p.fg)
                .selectable(true)
                .selection_color(selection_color(p)),
        );

    let mut body = col()
        .key("env-add-body")
        .w_full()
        .px(24.0)
        .pb(20.0)
        .gap(16.0)
        .child(
            row()
                .key("env-add-modes")
                .w_full()
                .gap(12.0)
                .child(connection_mode_card(p)),
        )
        .child(fields)
        .child(
            text("Paste a full pairing URL here to fill both fields automatically.".to_owned())
                .key("env-add-hint")
                .font(theme::ui_font(TextStyle::new(10.0, 400.0), false))
                .color(p.muted)
                .wrap()
                .selectable(true)
                .selection_color(selection_color(p)),
        );
    if !s.env_error.is_empty() {
        body = body.child(
            text(s.env_error.clone())
                .key("env-add-error")
                .font(theme::ui_font(type_::LABEL, false))
                .color(p.destructive)
                .wrap()
                .selectable(true)
                .selection_color(selection_color(p)),
        );
    }
    body = body.child(submit_button);

    let panel = col()
        .key("env-add-panel")
        .w(768.0)
        .radius(16.0)
        .border_layout()
        .border(1.0, p.border)
        .clip_rounded(16.0)
        .shadow(24.0, 72.0, color("#000000").alpha(0.9))
        .fill(p.bg)
        .child(header)
        .child(body);

    let scrim = el()
        .fill(p.bg.alpha(glass_scrim_alpha(s.glass_opacity)))
        .backdrop_blur(4.0);
    headless::Dialog::new("env-add-dialog")
        .open(true)
        .modal(true)
        .click_outside(true)
        .label("Add Environment")
        .scrim(scrim)
        .layer_box(col().padding(16.0).center())
        .content(panel)
        .content_key("env-add-panel")
        .on_close(|s: &mut AppState| close(s))
        .build(layer);
}
