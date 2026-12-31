//! t3code `ProviderAppearanceSection` / `ProviderAccentColorPicker`：
//! - Display name 输入（提交后写回 `providerInstanceMutation`）；
//! - Accent color 按钮弹出 `rune_kit::ColorPicker`，支持改色与清除颜色。

use rune::tok::type_;
use rune::{El, Tx, col, el, icon, row, text, text_input};
use rune_kit::{ColorPicker, Hsv, Popover};
use t3_contracts::provider::ProviderInstanceConfig;
use t3_shared::provider::ProviderRow;

use crate::app::AppState;
use crate::settings::primitives::{SettingsSection, settings_row};
use crate::settings::send_settings_update;
use crate::theme::{self, Palette};
use aa_ui_rune::icons;

const FALLBACK_ACCENT: &str = "#2563eb";

pub(crate) fn normalize_accent_color(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.len() == 7
        && trimmed.starts_with('#')
        && trimmed[1..].chars().all(|ch| ch.is_ascii_hexdigit())
    {
        Some(trimmed.to_ascii_lowercase())
    } else {
        None
    }
}

fn instance_with_display_name(
    existing: Option<&ProviderInstanceConfig>,
    driver: &str,
    raw: &str,
) -> ProviderInstanceConfig {
    let mut next = existing
        .cloned()
        .unwrap_or_else(|| ProviderInstanceConfig::new(driver));
    let trimmed = raw.trim();
    next.display_name = (!trimmed.is_empty()).then(|| trimmed.to_owned());
    next
}

fn instance_with_accent_color(
    existing: Option<&ProviderInstanceConfig>,
    driver: &str,
    raw: Option<&str>,
) -> ProviderInstanceConfig {
    let mut next = existing
        .cloned()
        .unwrap_or_else(|| ProviderInstanceConfig::new(driver));
    next.accent_color = raw.and_then(normalize_accent_color);
    next
}

pub(crate) fn persist_instance(
    s: &mut AppState,
    instance_id: &str,
    next: ProviderInstanceConfig,
    status: String,
) {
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
        status,
    );
}

fn save_display_name(s: &mut AppState, instance_id: &str, driver: &str) {
    let next = instance_with_display_name(
        s.provider_snapshot.instances.get(instance_id),
        driver,
        &s.provider_display_name.text,
    );
    persist_instance(
        s,
        instance_id,
        next,
        format!("更新 provider {instance_id} 名称…"),
    );
}

fn save_accent_color(s: &mut AppState, instance_id: &str, driver: &str, raw: Option<&str>) {
    let next =
        instance_with_accent_color(s.provider_snapshot.instances.get(instance_id), driver, raw);
    persist_instance(
        s,
        instance_id,
        next,
        format!("更新 provider {instance_id} 颜色…"),
    );
}

pub(crate) fn view(s: &AppState, item: &ProviderRow, p: Palette, overlays: &mut Vec<El>) -> El {
    let k = theme::kit(&p);
    let instance = s.provider_snapshot.instances.get(&item.instance_id);
    let accent = instance
        .and_then(|instance| instance.accent_color.as_deref())
        .and_then(normalize_accent_color);

    let trigger = row()
        .key(format!("provider-accent-trigger-{}", item.instance_id))
        .w(28.0)
        .h(28.0)
        .shrink()
        .radius(8.0)
        .border(1.0, p.input)
        .fill(p.card)
        .hover(p.hover)
        .center()
        .role("button")
        .label(format!("Change accent color for {}", item.name))
        .child(if let Some(hex) = accent.as_deref() {
            el().w(16.0).h(16.0).radius(8.0).fill(theme::color(hex))
        } else {
            icon(&icons::PALETTE, 16.0).color(p.icon_muted)
        });

    let hsv = accent
        .as_deref()
        .and_then(Hsv::from_hex)
        .or_else(|| Hsv::from_hex(FALLBACK_ACCENT))
        .unwrap_or_else(|| Hsv::new(220.0, 0.8, 0.9));
    let commit_id = item.instance_id.clone();
    let commit_driver = item.driver.clone();
    let mut picker = ColorPicker::new(hsv)
        .label("Accent color")
        .size(240.0, 140.0)
        .on_commit(move |s: &mut AppState, hsv: Hsv, _: &mut Tx| {
            let hex = hsv.hex();
            save_accent_color(s, &commit_id, &commit_driver, Some(&hex));
        });
    if accent.is_some() {
        let clear_id = item.instance_id.clone();
        let clear_driver = item.driver.clone();
        picker = picker.footer(
            row()
                .key("provider-accent-clear")
                .w_full()
                .h(28.0)
                .px(8.0)
                .gap(6.0)
                .items_center()
                .radius(6.0)
                .hover(p.hover)
                .role("button")
                .label("Clear color")
                .on_press(move |s: &mut AppState, _: &mut Tx| {
                    save_accent_color(s, &clear_id, &clear_driver, None);
                    s.provider_accent_picker_open = false;
                })
                .child(icon(&icons::X, 14.0).color(p.icon_muted))
                .child(
                    text("Clear color")
                        .font(theme::ui_font(type_::LABEL, false))
                        .color(p.fg),
                ),
        );
    }
    let picker_el = col()
        .key(format!("provider-accent-picker-{}", item.instance_id))
        .child(picker.build(&k));
    let popover = Popover::new(format!("provider-accent-popover-{}", item.instance_id))
        .trigger(trigger)
        .label("Accent color")
        .child(picker_el)
        .open(s.provider_accent_picker_open)
        .width(264.0)
        .padding(12.0)
        .on_close(|s: &mut AppState| {
            s.provider_accent_picker_open = false;
        })
        .build(&k, overlays)
        .on_press(|s: &mut AppState, _: &mut Tx| {
            s.provider_accent_picker_open = !s.provider_accent_picker_open;
        });

    let name_id = item.instance_id.clone();
    let name_driver = item.driver.clone();
    let save_id = item.instance_id.clone();
    let save_driver = item.driver.clone();
    let name_control = row()
        .gap(8.0)
        .items_center()
        .child(popover)
        .child(
            text_input(
                &s.provider_display_name,
                theme::ui_font(type_::LABEL, false),
            )
            .key(format!("provider-display-name-input-{}", item.instance_id))
            .single_line()
            .w(224.0)
            .h(28.0)
            .px(8.0)
            .radius(6.0)
            .border(1.0, p.input)
            .color(p.fg)
            .placeholder(item.name.clone(), p.icon_muted)
            .label("Display name")
            .on_edit(|s: &mut AppState| &mut s.provider_display_name)
            .on_submit(move |s: &mut AppState, _: &mut Tx| {
                save_display_name(s, &name_id, &name_driver);
            }),
        )
        .child(
            rune_kit::IconButton::new(&icons::CHECK)
                .variant(rune_kit::IconButtonVariant::GhostMuted)
                .control_size(rune_kit::ControlSize::Regular)
                .label("Save display name")
                .help("Save display name")
                .on_press(move |s: &mut AppState, _: &mut Tx| {
                    save_display_name(s, &save_id, &save_driver);
                })
                .build(&k)
                .key(format!("provider-display-name-save-{}", item.instance_id)),
        );

    SettingsSection::new("provider-appearance-section", "Appearance")
        .rows(vec![settings_row(
            "provider-display-name-row",
            "Display name",
            "Shown in the model picker and in threads.",
            None,
            Some(name_control),
            p,
        )])
        .build(&crate::theme::kit(&p))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_hex_accent_color() {
        assert_eq!(normalize_accent_color("  #2F80ED "), Some("#2f80ed".into()));
        assert_eq!(normalize_accent_color("#abc"), None);
        assert_eq!(normalize_accent_color("blue"), None);
        assert_eq!(normalize_accent_color("#12345g"), None);
    }

    #[test]
    fn display_name_and_accent_updates_preserve_unknown_fields() {
        let existing = ProviderInstanceConfig {
            driver: "codex".into(),
            display_name: Some("Old".into()),
            accent_color: Some("#112233".into()),
            enabled: Some(true),
            usage_access: Some(t3_contracts::provider::ProviderUsageAccess::Allowed),
            extra: serde_json::json!({ "futureField": "keep" })
                .as_object()
                .cloned()
                .unwrap(),
            ..Default::default()
        };

        let renamed = instance_with_display_name(Some(&existing), "codex", "  Work Codex  ");
        assert_eq!(renamed.display_name.as_deref(), Some("Work Codex"));
        assert_eq!(renamed.accent_color.as_deref(), Some("#112233"));
        assert_eq!(
            renamed.usage_access,
            Some(t3_contracts::provider::ProviderUsageAccess::Allowed)
        );
        assert_eq!(
            renamed.extra.get("futureField").and_then(|v| v.as_str()),
            Some("keep")
        );

        let cleared_name = instance_with_display_name(Some(&existing), "codex", "   ");
        assert_eq!(cleared_name.display_name, None);

        let accented = instance_with_accent_color(Some(&existing), "codex", Some("#AABBCC"));
        assert_eq!(accented.accent_color.as_deref(), Some("#aabbcc"));
        assert_eq!(accented.display_name.as_deref(), Some("Old"));
        assert_eq!(
            accented.extra.get("futureField").and_then(|v| v.as_str()),
            Some("keep")
        );

        let cleared_accent = instance_with_accent_color(Some(&existing), "codex", None);
        assert_eq!(cleared_accent.accent_color, None);
    }
}
