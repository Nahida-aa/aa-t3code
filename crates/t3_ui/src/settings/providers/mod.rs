//! Settings → Providers（对齐 t3code `/settings/providers` 首屏）。
//!
//! 展示 server snapshot 中的 provider 列表与详情，支持启用/关闭开关（通过
//! `server.updateSettings` 的 `providerInstanceMutation` 写回）。新增 provider、
//! 登录/安装、模型偏好编辑等后续接入。

mod advanced;

use rune::tok::type_;
use rune::{Color, El, Tx, col, el, icon, row, text};

use crate::app::AppState;
use crate::settings::primitives::{
    ROW_DESC, ROW_TITLE, SECTION_TITLE, selection_color, settings_group, settings_page_container,
    settings_section, switch_el_default,
};
use crate::theme::{self, Palette};
use aa_ui_rune::icons;
use t3_shared::provider::{
    ProviderRow, ProviderStatusTone, derive_provider_rows, toggle_provider_instance,
};

fn tone_color(tone: ProviderStatusTone, p: &Palette) -> Color {
    match tone {
        ProviderStatusTone::Success => p.accent,
        ProviderStatusTone::Warning => p.muted,
        ProviderStatusTone::Danger => p.destructive,
        ProviderStatusTone::Muted => p.muted.alpha(0.6),
    }
}

pub(crate) fn view(s: &AppState, p: Palette) -> El {
    let rows = derive_provider_rows(
        &s.provider_snapshot.providers,
        &s.provider_snapshot.instances,
    );
    let selected_id = s
        .selected_provider_instance
        .as_deref()
        .filter(|id| rows.iter().any(|row| row.instance_id == *id))
        .or_else(|| rows.first().map(|row| row.instance_id.as_str()));
    let list = provider_list(&rows, selected_id, p);
    let detail = match selected_id.and_then(|id| rows.iter().find(|row| row.instance_id == id)) {
        Some(row) => provider_detail(row, p),
        None => col()
            .key("provider-detail-empty")
            .grow(1.0)
            .min_w(0.0)
            .px(20.0)
            .py(24.0)
            .child(
                text("No providers yet. Add one to start working with an agent.")
                    .font(theme::ui_font(type_::BODY, false))
                    .color(p.muted),
            ),
    };
    let panes = row()
        .key("providers-panes")
        .w_full()
        .min_h(340.0)
        .child(list)
        .child(el().w(1.0).fill(p.divider))
        .child(detail);
    settings_page_container(
        "providers-page",
        col()
            .key("providers-page")
            .w(crate::settings::SETTINGS_PAGE_W)
            .gap(32.0)
            .child(settings_section(
                "providers-section",
                "Providers",
                None,
                vec![panes],
                p,
            ))
            .child(advanced::view(s, p)),
    )
}

fn provider_list(rows: &[ProviderRow], selected_id: Option<&str>, p: Palette) -> El {
    let mut list = col()
        .key("providers-list")
        .w(240.0)
        .min_w(0.0)
        .py(6.0)
        .px(6.0)
        .gap(2.0);
    if rows.is_empty() {
        list = list.child(
            text("No providers yet.")
                .font(theme::ui_font(ROW_DESC, false))
                .color(p.muted)
                .px(8.0)
                .py(8.0),
        );
    }
    for item in rows {
        let selected = selected_id == Some(item.instance_id.as_str());
        let instance_id = item.instance_id.clone();
        let label = format!("{} · {}", item.name, item.headline);
        let line = row()
            .key(format!("provider-row-{}", item.instance_id))
            .w_full()
            .min_h(44.0)
            .px(8.0)
            .py(6.0)
            .gap(10.0)
            .radius(8.0)
            .items_center()
            .fill(if selected {
                p.selected
            } else {
                Color::TRANSPARENT
            })
            .hover(p.hover)
            .role("button")
            .label(label)
            .on_press(move |s: &mut AppState, _: &mut Tx| {
                s.selected_provider_instance = Some(instance_id.clone());
            })
            .child(icon(&icons::SERVER, 18.0).color(if item.enabled {
                p.icon_muted
            } else {
                p.icon_muted.alpha(0.5)
            }))
            .child(
                col()
                    .grow(1.0)
                    .min_w(0.0)
                    .gap(2.0)
                    .child(
                        row()
                            .gap(6.0)
                            .items_center()
                            .child(
                                text(item.name.clone())
                                    .font(theme::ui_font(type_::BODY, false))
                                    .color(if item.enabled { p.fg } else { p.muted })
                                    .selectable(true)
                                    .selection_color(selection_color(p)),
                            )
                            .child(el().grow(1.0))
                            .child(
                                text(item.version_label.clone().unwrap_or_default())
                                    .font(theme::ui_font(type_::LABEL, false))
                                    .color(p.muted),
                            ),
                    )
                    .child(
                        row()
                            .gap(6.0)
                            .items_center()
                            .child(
                                el().w(6.0)
                                    .h(6.0)
                                    .radius(3.0)
                                    .fill(tone_color(item.tone, &p)),
                            )
                            .child(
                                text(item.headline.clone())
                                    .font(theme::ui_font(type_::LABEL, false))
                                    .color(p.muted)
                                    .selectable(true)
                                    .selection_color(selection_color(p)),
                            ),
                    ),
            );
        list = list.child(line);
    }
    list
}

fn provider_detail(item: &ProviderRow, p: Palette) -> El {
    let instance_id = item.instance_id.clone();
    let driver = item.driver.clone();
    let enabled = item.enabled;
    let mut header = row()
        .key(format!("provider-detail-header-{}", item.instance_id))
        .w_full()
        .gap(12.0)
        .items_center()
        .child(icon(&icons::SERVER, 22.0).color(if item.enabled { p.fg } else { p.muted }))
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(2.0)
                .child(
                    text(item.name.clone())
                        .font(theme::ui_font(SECTION_TITLE, false))
                        .color(p.fg)
                        .selectable(true)
                        .selection_color(selection_color(p)),
                )
                .child(
                    text(item.headline.clone())
                        .font(theme::ui_font(ROW_DESC, false))
                        .color(tone_color(item.tone, &p))
                        .selectable(true)
                        .selection_color(selection_color(p)),
                ),
        );
    if item.switch_locked {
        header = header.child(
            text("Retired")
                .font(theme::ui_font(type_::LABEL, false))
                .color(p.muted),
        );
    } else {
        header = header.child(switch_el_default(
            format!("provider-switch-{}", item.instance_id),
            "Enable provider",
            enabled,
            p,
            move |s: &mut AppState, _: &mut Tx| {
                toggle_provider(s, &instance_id, &driver, !enabled);
            },
        ));
    }

    let mut detail = col()
        .key(format!("provider-detail-{}", item.instance_id))
        .grow(1.0)
        .min_w(0.0)
        .px(20.0)
        .py(16.0)
        .gap(14.0)
        .child(header);
    if !item.detail.trim().is_empty() {
        detail = detail.child(
            text(item.detail.clone())
                .font(theme::ui_font(ROW_DESC, false))
                .color(p.muted)
                .selectable(true)
                .selection_color(selection_color(p)),
        );
    }

    let mut meta_rows = Vec::new();
    meta_rows.push(meta_row(
        format!("provider-meta-version-{}", item.instance_id),
        "Version",
        item.version_label.as_deref().unwrap_or(if item.installed {
            "Unknown"
        } else {
            "Not installed"
        }),
        p,
    ));
    if let Some(auth_label) = &item.auth_label {
        meta_rows.push(meta_row(
            format!("provider-meta-auth-{}", item.instance_id),
            "Authentication",
            auth_label,
            p,
        ));
    }
    meta_rows.push(meta_row(
        format!("provider-meta-models-{}", item.instance_id),
        "Models",
        &format!("{} available", item.model_count),
        p,
    ));
    detail = detail.child(settings_group(
        &format!("provider-meta-{}", item.instance_id),
        meta_rows,
        p,
    ));

    if !item.models.is_empty() {
        let mut model_rows = Vec::new();
        for (idx, model) in item.models.iter().enumerate() {
            model_rows.push(
                row()
                    .key(format!("provider-model-{}-{idx}", item.instance_id))
                    .w_full()
                    .px(16.0)
                    .py(9.0)
                    .child(
                        text(model.clone())
                            .font(theme::ui_font(ROW_TITLE, false))
                            .color(p.fg)
                            .selectable(true)
                            .selection_color(selection_color(p)),
                    ),
            );
        }
        detail = detail
            .child(
                text("Models")
                    .font(theme::ui_font(type_::LABEL, false))
                    .color(p.muted),
            )
            .child(settings_group(
                &format!("provider-models-{}", item.instance_id),
                model_rows,
                p,
            ));
    }
    detail
}

fn meta_row(key: String, label: &str, value: &str, p: Palette) -> El {
    row()
        .key(key)
        .w_full()
        .px(16.0)
        .py(9.0)
        .gap(16.0)
        .items_center()
        .child(
            text(label.to_owned())
                .font(theme::ui_font(ROW_DESC, false))
                .color(p.muted)
                .w(120.0),
        )
        .child(
            text(value.to_owned())
                .font(theme::ui_font(ROW_DESC, false))
                .color(p.fg)
                .selectable(true)
                .selection_color(selection_color(p)),
        )
}

pub(super) fn send_settings_update(s: &mut AppState, payload: serde_json::Value, status: String) {
    if let Some(handle) = &s.handle {
        handle.request_unary(t3_client::commands::UPDATE_SETTINGS, payload);
        s.status = status;
    } else {
        s.status = "未连接 server，无法保存设置".into();
    }
}

fn toggle_provider(s: &mut AppState, instance_id: &str, driver: &str, enabled: bool) {
    let existing = s.provider_snapshot.instances.get(instance_id);
    let next = toggle_provider_instance(existing, driver, enabled);
    s.provider_snapshot
        .instances
        .insert(instance_id.to_owned(), next.clone());
    send_settings_update(
        s,
        serde_json::json!({
            "patch": {},
            "providerInstanceMutation": {
                "operation": "upsert",
                "instanceId": instance_id,
                "instance": next,
            }
        }),
        format!("更新 provider {instance_id}…"),
    );
}
