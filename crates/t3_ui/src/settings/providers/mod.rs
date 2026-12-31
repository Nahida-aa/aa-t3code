//! Settings → Providers（对齐 t3code `/settings/providers` 首屏）。
//!
//! 展示 server snapshot 中的 provider 列表与详情，支持刷新状态（`server.refreshProviders`）
//! 与启用/关闭开关（通过 `server.updateSettings` 的 `providerInstanceMutation` 写回）。
//! 新增 provider、登录/安装、模型偏好编辑等后续接入。

mod advanced;
#[allow(clippy::module_inception)] // 按约定保留 providers/providers 子模块布局
mod providers;

use self::providers::{add_provider, appearance, authentication, environment_variables, models};

pub(crate) use self::providers::environment_variables::EnvironmentDraftRow;

use rune::tok::type_;
use rune::{Color, El, TextEdit, Tx, col, el, icon, row, text};

use crate::app::AppState;
use crate::settings::primitives::{
    ROW_DESC, SECTION_TITLE, SettingsSection, selection_color, settings_group,
    settings_page_container,
};
use crate::settings::send_settings_update;
use crate::theme::{self, Palette};
use aa_ui_rune::icons;
use rune_kit::{ControlSize, Switch};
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

/// 对齐 t3code `ProviderInstanceIcon` 的 driver → 品牌图标映射；未知 driver 回退 initials。
fn provider_glyph(driver: &str) -> Option<&'static rune::Icon> {
    match driver {
        "codex" | "openai" => Some(&icons::AI_OPEN_AI),
        "claudeAgent" => Some(&icons::AI_CLAUDE),
        "anthropic" => Some(&icons::AI_ANTHROPIC),
        "openrouter" => Some(&icons::AI_OPEN_ROUTER),
        "ollama" => Some(&icons::AI_OLLAMA),
        "githubCopilot" => Some(&icons::COPILOT),
        "gemini" => Some(&icons::AI_GEMINI),
        "google" => Some(&icons::AI_GOOGLE),
        "xai" | "grok" => Some(&icons::AI_X_AI),
        "mistral" => Some(&icons::AI_MISTRAL),
        "deepseek" => Some(&icons::AI_DEEP_SEEK),
        "opencode" => Some(&icons::AI_OPEN_CODE),
        "zed" => Some(&icons::AI_ZED),
        "llamaCpp" => Some(&icons::AI_LLAMA_CPP),
        "lmStudio" => Some(&icons::AI_LM_STUDIO),
        "bedrock" => Some(&icons::AI_BEDROCK),
        "openaiCompatible" => Some(&icons::AI_OPEN_AI_COMPAT),
        _ => None,
    }
}

pub(super) fn provider_driver_icon(
    driver: &str,
    name: &str,
    size: f32,
    enabled: bool,
    p: &Palette,
) -> El {
    let ink = if enabled {
        p.icon_muted
    } else {
        p.icon_muted.alpha(0.5)
    };
    if let Some(glyph) = provider_glyph(driver) {
        return icon(glyph, size).color(ink);
    }
    let initial = name
        .chars()
        .find(|ch| ch.is_alphanumeric())
        .map(|ch| ch.to_uppercase().to_string())
        .unwrap_or_else(|| "?".into());
    el().w(size).h(size).center().child(
        text(initial)
            .font(theme::ui_font(type_::LABEL, false))
            .color(ink),
    )
}

fn provider_title_icon(item: &ProviderRow, size: f32, p: &Palette) -> El {
    provider_driver_icon(&item.driver, &item.name, size, item.enabled, p)
}

pub(crate) fn view(s: &AppState, p: Palette, overlays: &mut Vec<El>) -> El {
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
        Some(row) => provider_detail(s, row, p, overlays),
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
    add_provider::dialog(s, p, overlays);
    settings_page_container(
        "providers-page",
        col()
            .key("providers-page")
            .w(crate::settings::SETTINGS_PAGE_W)
            .gap(32.0)
            .child(
                SettingsSection::new("providers-section", "Providers")
                    .header_action(provider_refresh_action(s, p))
                    .rows(vec![panes])
                    .build(&crate::theme::kit(&p)),
            )
            .child(advanced::view(s, p)),
    )
}

fn provider_refresh_action(s: &AppState, p: Palette) -> El {
    let k = theme::kit(&p);
    row()
        .key("providers-header-actions")
        .gap(8.0)
        .items_center()
        .child(
            rune_kit::IconButton::new(&icons::REFRESH_CW)
                .variant(rune_kit::IconButtonVariant::GhostMuted)
                .control_size(rune_kit::ControlSize::Regular)
                .label("Refresh provider status")
                .help("Refresh provider status")
                .disabled(s.providers_refreshing)
                .on_press(|s: &mut AppState, _: &mut Tx| refresh_provider_status(s))
                .build(&k)
                .key("providers-refresh"),
        )
        .child(
            row()
                .key("providers-add")
                .h(30.0)
                .px(10.0)
                .radius(8.0)
                .border(1.0, p.input)
                .fill(p.card)
                .hover(p.hover)
                .gap(6.0)
                .items_center()
                .role("button")
                .label("Add provider")
                .on_press(|s: &mut AppState, _: &mut Tx| add_provider::open(s))
                .child(icon(&icons::PLUS_1, 14.0).color(p.fg))
                .child(
                    text("Add provider")
                        .font(theme::ui_font(type_::LABEL, false))
                        .color(p.fg),
                ),
        )
}

fn refresh_provider_status(s: &mut AppState) {
    if s.providers_refreshing {
        return;
    }
    let Some(handle) = &s.handle else {
        s.status = "未连接 server，无法刷新 provider 状态".into();
        return;
    };
    s.providers_refreshing = true;
    s.status = "正在刷新 provider 状态…".into();
    handle.request_unary(
        t3_client::commands::REFRESH_PROVIDERS,
        serde_json::json!({ "refreshModels": true, "reloadSecrets": true }),
    );
}

fn resolved_selected_provider(s: &AppState) -> Option<String> {
    let rows = derive_provider_rows(
        &s.provider_snapshot.providers,
        &s.provider_snapshot.instances,
    );
    s.selected_provider_instance
        .as_deref()
        .filter(|id| rows.iter().any(|row| row.instance_id == *id))
        .or_else(|| rows.first().map(|row| row.instance_id.as_str()))
        .map(str::to_owned)
}

pub(crate) fn select_provider_instance(s: &mut AppState, instance_id: &str) {
    if s.selected_provider_instance.as_deref() != Some(instance_id) {
        s.provider_accent_picker_open = false;
        s.provider_model_filter.text.clear();
        s.provider_model_filter.set_caret(0);
        s.provider_model_add_open = false;
        s.provider_model_add_slug.text.clear();
        s.provider_model_add_slug.set_caret(0);
        s.provider_model_add_error.clear();
    }
    s.selected_provider_instance = Some(instance_id.to_owned());
    sync_provider_display_name(s);
    sync_provider_auth_subscription(s);
    environment_variables::sync_drafts(s);
}

pub(crate) fn sync_provider_environment(s: &mut AppState) {
    environment_variables::sync_drafts(s);
}

/// 当前 Providers 详情选中项变化时切换 `provider.auth.subscribe` 流。
pub(crate) fn sync_provider_auth_subscription(s: &mut AppState) {
    let desired = if s.settings_open
        && s.settings_section == crate::settings::SettingsNavSection::Providers
    {
        resolved_selected_provider(s)
    } else {
        None
    };
    if s.provider_auth_subscribed == desired {
        return;
    }
    if let Some(handle) = &s.handle {
        handle.subscribe_provider_auth(desired.clone());
    }
    s.provider_auth_subscribed = desired;
}

/// 选中 provider 或切换详情时同步 Display name 输入框；返回是否改写了输入内容。
pub(crate) fn sync_provider_display_name(s: &mut AppState) -> bool {
    let Some(selected_id) = resolved_selected_provider(s) else {
        s.provider_display_name_for = None;
        return false;
    };
    if s.provider_display_name_for.as_deref() == Some(selected_id.as_str()) {
        return false;
    }
    let text = s
        .provider_snapshot
        .instances
        .get(&selected_id)
        .and_then(|instance| instance.display_name.as_deref())
        .unwrap_or_default();
    let mut edit = TextEdit::default();
    edit.insert(text);
    s.provider_display_name = edit;
    s.provider_display_name_for = Some(selected_id);
    true
}

/// 解析 `server.refreshProviders` 的 `{ providers: [...] }` 响应；失败时返回可展示的错误。
pub(crate) fn parse_refreshed_providers(
    result: Result<serde_json::Value, String>,
) -> Result<Vec<t3_contracts::provider::ServerProvider>, String> {
    let value = result?;
    let providers = value
        .get("providers")
        .cloned()
        .ok_or_else(|| "响应缺少 providers".to_owned())?;
    serde_json::from_value(providers).map_err(|error| error.to_string())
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
                select_provider_instance(s, &instance_id);
            })
            .child(
                el().w(32.0)
                    .shrink()
                    .center()
                    .child(provider_title_icon(item, 16.0, &p)),
            )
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

fn provider_detail(s: &AppState, item: &ProviderRow, p: Palette, overlays: &mut Vec<El>) -> El {
    let instance_id = item.instance_id.clone();
    let driver = item.driver.clone();
    let enabled = item.enabled;
    let mut header = row()
        .key(format!("provider-detail-header-{}", item.instance_id))
        .w_full()
        .gap(12.0)
        .items_center()
        .child(
            el().w(24.0)
                .shrink()
                .center()
                .child(provider_title_icon(item, 20.0, &p)),
        )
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
        header = header.child(
            Switch::new(enabled)
                .key(format!("provider-switch-{}", item.instance_id))
                .label("Enable provider")
                .hide_label()
                .control_size(ControlSize::Small)
                .track_on_color(p.action)
                .on_toggle_tx(move |s: &mut AppState, _: &mut Tx| {
                    toggle_provider(s, &instance_id, &driver, !enabled);
                })
                .build(&theme::kit(&p)),
        );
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
    if let Some(email) = &item.auth_email {
        meta_rows.push(meta_row(
            format!("provider-meta-email-{}", item.instance_id),
            "Email",
            email,
            p,
        ));
    }
    if let Some(endpoint) = &item.auth_endpoint {
        meta_rows.push(meta_row(
            format!("provider-meta-endpoint-{}", item.instance_id),
            "Endpoint",
            endpoint,
            p,
        ));
    }
    meta_rows.push(meta_row(
        format!("provider-meta-models-{}", item.instance_id),
        "Models",
        &format!("{} available", item.model_count),
        p,
    ));
    let provider = s
        .provider_snapshot
        .providers
        .iter()
        .find(|provider| provider.instance_id == item.instance_id);
    detail = detail
        .child(settings_group(
            &format!("provider-meta-{}", item.instance_id),
            meta_rows,
            &crate::theme::kit(&p),
        ))
        .child(authentication::view(s, item, provider, p))
        .child(environment_variables::view(s, item, p))
        .child(appearance::view(s, item, p, overlays))
        .child(models::view(s, item, p));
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn provider_glyph_maps_known_drivers_and_falls_back_for_unknown() {
        assert_eq!(
            provider_glyph("codex").map(|icon| icon.name),
            Some("ai_open_ai")
        );
        assert_eq!(
            provider_glyph("claudeAgent").map(|icon| icon.name),
            Some("ai_claude")
        );
        assert_eq!(
            provider_glyph("openrouter").map(|icon| icon.name),
            Some("ai_open_router")
        );
        assert_eq!(
            provider_glyph("ollama").map(|icon| icon.name),
            Some("ai_ollama")
        );
        assert_eq!(
            provider_glyph("githubCopilot").map(|icon| icon.name),
            Some("copilot")
        );
        assert!(provider_glyph("unknown-driver").is_none());
    }

    #[test]
    fn parses_refreshed_providers_payload_and_errors() {
        let providers = parse_refreshed_providers(Ok(serde_json::json!({
            "providers": [
                {
                    "instanceId": "codex",
                    "driver": "codex",
                    "enabled": true,
                    "installed": true,
                    "status": "ready",
                    "auth": { "status": "authenticated" }
                }
            ]
        })))
        .expect("valid refresh payload");
        assert_eq!(providers.len(), 1);
        assert_eq!(providers[0].instance_id, "codex");

        assert!(parse_refreshed_providers(Ok(serde_json::json!({}))).is_err());
        assert_eq!(
            parse_refreshed_providers(Err("boom".into())).unwrap_err(),
            "boom"
        );
    }
}
