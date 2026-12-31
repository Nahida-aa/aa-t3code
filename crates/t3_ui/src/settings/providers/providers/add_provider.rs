//! t3code `AddProviderInstanceDialog` 的简化对齐：
//! 顶部 `Add provider` 打开模态，选择 provider 类型、填写名字/ID、可选 accent color，
//! 通过 `providerInstanceMutation { operation: "create" }` 创建实例并选中新条目。

use std::collections::HashSet;

use rune::tok::type_;
use rune::{El, Tx, col, el, icon, row, text, text_input};
use rune_kit::{ColorPicker, Hsv, Popover, headless};
use t3_contracts::provider::ProviderInstanceConfig;

use super::super::provider_driver_icon;
use super::appearance::normalize_accent_color;
use crate::app::AppState;
use crate::settings::primitives::selection_color;
use crate::settings::send_settings_update;
use crate::theme::{self, Palette};
use aa_ui_rune::icons;

/// t3code `NEW_PROVIDER_DEFINITIONS` 的主要选项（label 与顺序对齐 providerClients）。
pub(super) const PROVIDER_OPTIONS: &[(&str, &str)] = &[
    ("codex", "Codex"),
    ("claudeAgent", "Claude"),
    ("cursor", "Grok Build"),
    ("fx", "fx"),
    ("opencode", "OpenCode"),
    ("githubCopilot", "GitHub Copilot"),
    ("kiro", "Kiro"),
    ("muse", "Muse Code"),
    ("pi", "Pi"),
    ("antigravity", "Antigravity"),
];

fn driver_label(driver: &str) -> &'static str {
    PROVIDER_OPTIONS
        .iter()
        .find_map(|(candidate, label)| (*candidate == driver).then_some(*label))
        .unwrap_or("Provider")
}

fn taken_provider_instance_ids(s: &AppState) -> HashSet<String> {
    let mut taken = s
        .provider_snapshot
        .instances
        .keys()
        .cloned()
        .collect::<HashSet<_>>();
    taken.insert("codex".into());
    taken.insert("claudeAgent".into());
    for provider in &s.provider_snapshot.providers {
        taken.insert(provider.instance_id.clone());
    }
    taken
}

fn derive_available_instance_id(driver: &str, taken: &HashSet<String>) -> String {
    if !taken.contains(driver) {
        return driver.to_owned();
    }
    let mut suffix = 2usize;
    loop {
        let candidate = format!("{driver}_{suffix}");
        if !taken.contains(&candidate) {
            return candidate;
        }
        suffix += 1;
    }
}

fn default_new_provider_name(driver: &str, instance_id: &str) -> String {
    let label = driver_label(driver);
    let suffix = instance_id
        .strip_prefix(driver)
        .unwrap_or("")
        .replace('_', " ");
    format!("{label}{suffix}")
}

fn instance_id_problem(id: &str, taken: &HashSet<String>) -> Option<String> {
    let id = id.trim();
    if id.is_empty() {
        return Some("Enter an ID.".into());
    }
    if id.chars().count() > 64 {
        return Some("Use 64 characters or fewer for the ID.".into());
    }
    let mut chars = id.chars();
    let first_valid = chars.next().is_some_and(|ch| ch.is_ascii_alphabetic());
    let rest_valid = chars.all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_'));
    if !first_valid || !rest_valid {
        return Some(
            "Start the ID with a letter, then use only letters, digits, '-', or '_'.".into(),
        );
    }
    if taken.contains(id) {
        return Some(format!(
            "Another provider already uses the ID {id}. Choose a different one."
        ));
    }
    None
}

fn new_provider_instance(
    driver: &str,
    name: &str,
    accent_color: Option<&str>,
) -> ProviderInstanceConfig {
    let mut instance = ProviderInstanceConfig::new(driver);
    let trimmed = name.trim();
    instance.display_name = (!trimmed.is_empty()).then(|| trimmed.to_owned());
    instance.accent_color = accent_color.and_then(normalize_accent_color);
    instance.enabled = Some(true);
    if driver == "codex" {
        instance.config = Some(serde_json::json!({ "enabled": true, "setupMode": "existing" }));
    }
    instance
}

fn reset_form(s: &mut AppState, driver: &str) {
    let taken = taken_provider_instance_ids(s);
    let id = derive_available_instance_id(driver, &taken);
    let name = default_new_provider_name(driver, &id);
    let mut name_edit = rune::TextEdit::default();
    name_edit.insert(&name);
    let mut id_edit = rune::TextEdit::default();
    id_edit.insert(&id);
    s.provider_add_driver = driver.to_owned();
    s.provider_add_name = name_edit;
    s.provider_add_id = id_edit;
    s.provider_add_color = None;
    s.provider_add_color_open = false;
    s.provider_add_error.clear();
}

pub(crate) fn open(s: &mut AppState) {
    s.provider_add_open = true;
    reset_form(s, "codex");
}

fn submit(s: &mut AppState) {
    let driver = s.provider_add_driver.clone();
    let id = s.provider_add_id.text.trim().to_owned();
    let name = s.provider_add_name.text.trim().to_owned();
    let taken = taken_provider_instance_ids(s);
    if let Some(problem) = instance_id_problem(&id, &taken) {
        s.provider_add_error = problem;
        return;
    }
    if name.chars().count() > 100 {
        s.provider_add_error = "Use 100 characters or fewer for the name.".into();
        return;
    }
    let instance = new_provider_instance(&driver, &name, s.provider_add_color.as_deref());
    s.provider_snapshot
        .instances
        .insert(id.clone(), instance.clone());
    super::super::select_provider_instance(s, &id);
    s.provider_add_open = false;
    s.provider_add_color_open = false;
    s.provider_add_error.clear();
    send_settings_update(
        s,
        serde_json::json!({
            "patch": {},
            "providerInstanceMutation": {
                "operation": "create",
                "instanceId": id,
                "instance": instance,
            }
        }),
        format!("添加 provider {id}…"),
    );
}

fn option_cell(
    s: &AppState,
    driver: &'static str,
    label: &'static str,
    taken: &HashSet<String>,
    p: Palette,
) -> El {
    let selected = s.provider_add_driver == driver;
    let key = format!("provider-add-option-{driver}");
    row()
        .key(key)
        .grow(1.0)
        .min_w(0.0)
        .min_h(44.0)
        .px(10.0)
        .py(6.0)
        .gap(8.0)
        .radius(8.0)
        .items_center()
        .border(1.0, if selected { p.accent } else { p.border })
        .fill(if selected { p.selected } else { p.card })
        .hover(p.hover)
        .role("radio")
        .checked(selected)
        .label(label)
        .on_press(move |s: &mut AppState, _: &mut Tx| {
            if s.provider_add_driver != driver {
                reset_form(s, driver);
            }
        })
        .child(
            el().w(20.0)
                .shrink()
                .center()
                .child(provider_driver_icon(driver, label, 16.0, true, &p)),
        )
        .child(
            text(label.to_owned())
                .font(theme::ui_font(type_::BODY, false))
                .color(p.fg)
                .selectable(true)
                .selection_color(selection_color(p)),
        )
        .child(el().grow(1.0))
        .child(if taken.contains(driver) {
            text("Added")
                .font(theme::ui_font(type_::LABEL, false))
                .color(p.muted)
        } else {
            text("")
                .font(theme::ui_font(type_::LABEL, false))
                .color(p.muted)
        })
        .child(if selected {
            icon(&icons::CHECK_1, 14.0).color(p.accent)
        } else {
            el()
        })
}

fn field_row(key: &str, label: &str, hint: Option<&str>, control: El, p: Palette) -> El {
    let mut content = col().grow(1.0).min_w(0.0).gap(4.0);
    if let Some(hint) = hint {
        content = content.child(
            text(hint.to_owned())
                .font(theme::ui_font(type_::LABEL, false))
                .color(p.muted),
        );
    }
    content = content.child(control);
    row()
        .key(key.to_owned())
        .w_full()
        .gap(16.0)
        .items_center()
        .child(
            text(label.to_owned())
                .font(theme::ui_font(type_::LABEL, false))
                .color(p.fg)
                .w(120.0)
                .shrink(),
        )
        .child(content)
}

pub(crate) fn dialog(s: &AppState, p: Palette, layer: &mut Vec<El>) {
    if !s.provider_add_open {
        return;
    }
    let k = theme::kit(&p);
    let taken = taken_provider_instance_ids(s);
    let mut grid = col().key("provider-add-options").w_full().gap(8.0);
    for chunk in PROVIDER_OPTIONS.chunks(2) {
        let mut option_row = row().w_full().gap(8.0);
        for (driver, label) in chunk {
            option_row = option_row.child(option_cell(s, driver, label, &taken, p));
        }
        if chunk.len() == 1 {
            option_row = option_row.child(el().grow(1.0));
        }
        grid = grid.child(option_row);
    }

    let submit_driver = s.provider_add_driver.clone();
    let submit_label = driver_label(&submit_driver);
    let accent_color = s
        .provider_add_color
        .as_deref()
        .and_then(normalize_accent_color);
    let trigger = row()
        .key("provider-add-accent-trigger")
        .w(28.0)
        .h(28.0)
        .shrink()
        .radius(8.0)
        .border(1.0, p.input)
        .fill(p.card)
        .hover(p.hover)
        .center()
        .role("button")
        .label("Accent color")
        .child(if let Some(hex) = accent_color.as_deref() {
            el().w(16.0).h(16.0).radius(8.0).fill(theme::color(hex))
        } else {
            icon(&icons::PALETTE, 16.0).color(p.icon_muted)
        });
    let hsv = accent_color
        .as_deref()
        .and_then(Hsv::from_hex)
        .or_else(|| Hsv::from_hex("#2563eb"))
        .unwrap_or_else(|| Hsv::new(220.0, 0.8, 0.9));
    let picker_el = col().key("provider-add-accent-picker").child(
        ColorPicker::new(hsv)
            .label("Accent color")
            .size(240.0, 140.0)
            .on_commit(|s: &mut AppState, hsv: Hsv, _: &mut Tx| {
                s.provider_add_color = Some(hsv.hex());
            })
            .build(&k),
    );
    let mut accent_overlays = Vec::new();
    let popover = Popover::new("provider-add-accent-popover")
        .trigger(trigger)
        .label("Accent color")
        .child(picker_el)
        .open(s.provider_add_color_open)
        .width(264.0)
        .padding(12.0)
        .on_close(|s: &mut AppState| {
            s.provider_add_color_open = false;
        })
        .build(&k, &mut accent_overlays)
        .on_press(|s: &mut AppState, _: &mut Tx| {
            s.provider_add_color_open = !s.provider_add_color_open;
        });

    let name_input = text_input(&s.provider_add_name, theme::ui_font(type_::LABEL, false))
        .key("provider-add-name-input")
        .single_line()
        .grow(1.0)
        .min_w(0.0)
        .h(32.0)
        .px(8.0)
        .radius(6.0)
        .border(1.0, p.input)
        .color(p.fg)
        .placeholder(submit_label.to_owned(), p.icon_muted)
        .label("Display name")
        .on_edit(|s: &mut AppState| &mut s.provider_add_name);
    let id_input = text_input(&s.provider_add_id, theme::ui_font(type_::LABEL, false))
        .key("provider-add-id-input")
        .single_line()
        .grow(1.0)
        .min_w(0.0)
        .h(32.0)
        .px(8.0)
        .radius(6.0)
        .border(1.0, p.input)
        .color(p.fg)
        .placeholder("instance-id", p.icon_muted)
        .label("Provider ID")
        .on_edit(|s: &mut AppState| &mut s.provider_add_id)
        .on_submit(|s: &mut AppState, _: &mut Tx| submit(s));

    let header = col()
        .key("provider-add-header")
        .w_full()
        .px(24.0)
        .py(20.0)
        .gap(6.0)
        .child(
            text("Add provider".to_owned())
                .key("provider-add-title")
                .font(theme::ui_font(rune::TextStyle::new(18.0, 600.0), false))
                .color(p.fg),
        )
        .child(
            text("Connect another account or agent to this environment.".to_owned())
                .key("provider-add-description")
                .font(theme::ui_font(type_::LABEL, false))
                .color(p.muted),
        );

    let mut body = col()
        .key("provider-add-body")
        .w_full()
        .px(24.0)
        .py(16.0)
        .gap(14.0)
        .child(grid)
        .child(field_row(
            "provider-add-name-row",
            "Display name",
            None,
            name_input,
            p,
        ))
        .child(field_row(
            "provider-add-id-row",
            "ID",
            Some("Used in settings files."),
            id_input,
            p,
        ))
        .child(field_row(
            "provider-add-accent-row",
            "Accent color",
            None,
            row().w_full().child(popover),
            p,
        ));
    if !s.provider_add_error.is_empty() {
        body = body.child(
            text(s.provider_add_error.clone())
                .key("provider-add-error")
                .font(theme::ui_font(type_::LABEL, false))
                .color(p.destructive),
        );
    }

    let cancel = row()
        .key("provider-add-cancel")
        .h(32.0)
        .px(12.0)
        .radius(8.0)
        .center()
        .border(1.0, p.input)
        .fill(p.selected)
        .hover(p.hover)
        .role("button")
        .label("Cancel")
        .on_press(|s: &mut AppState, _: &mut Tx| {
            s.provider_add_open = false;
            s.provider_add_color_open = false;
            s.provider_add_error.clear();
        })
        .child(
            text("Cancel")
                .font(theme::ui_font(type_::LABEL, false))
                .color(p.fg),
        );
    let add = row()
        .key("provider-add-submit")
        .h(32.0)
        .px(12.0)
        .radius(8.0)
        .center()
        .border(1.0, p.accent)
        .fill(p.accent)
        .hover(p.action)
        .role("button")
        .label("Add provider")
        .on_press(|s: &mut AppState, _: &mut Tx| submit(s))
        .child(
            text("Add provider")
                .font(theme::ui_font(type_::LABEL, false))
                .color(p.action_fg),
        );
    let footer = row()
        .key("provider-add-footer")
        .w_full()
        .justify_end()
        .gap(8.0)
        .px(24.0)
        .py(16.0)
        .border_sides([1.0, 0.0, 0.0, 0.0], p.border)
        .fill(p.selected)
        .child(cancel)
        .child(add);

    let panel = col()
        .key("provider-add-panel")
        .w(640.0)
        .radius(16.0)
        .border_layout()
        .border(1.0, p.border)
        .clip_rounded(16.0)
        .shadow(24.0, 72.0, theme::color("#000000").alpha(0.9))
        .fill(p.bg)
        .child(header)
        .child(el().h(1.0).fill(p.border))
        .child(body)
        .child(footer);

    let scrim = el()
        .fill(p.bg.alpha(crate::settings::glass_scrim_alpha(s.glass_opacity)))
        .backdrop_blur(4.0);
    headless::Dialog::new("provider-add-dialog")
        .open(true)
        .modal(true)
        .click_outside(true)
        .label("Add provider")
        .scrim(scrim)
        .layer_box(col().padding(16.0).center())
        .content(panel)
        .content_key("provider-add-panel")
        .on_close(|s: &mut AppState| {
            s.provider_add_open = false;
            s.provider_add_color_open = false;
            s.provider_add_error.clear();
        })
        .build(layer);
    layer.extend(accent_overlays);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn derived_ids_skip_taken_defaults_and_names_follow_suffix() {
        let mut taken = HashSet::new();
        taken.insert("codex".into());
        taken.insert("claudeAgent".into());
        let id = derive_available_instance_id("codex", &taken);
        assert_eq!(id, "codex_2");
        assert_eq!(default_new_provider_name("codex", &id), "Codex 2");
        taken.insert(id.clone());
        let id = derive_available_instance_id("codex", &taken);
        assert_eq!(id, "codex_3");
        assert_eq!(
            default_new_provider_name("claudeAgent", "claudeAgent"),
            "Claude"
        );
    }

    #[test]
    fn instance_id_validation_matches_t3code_rules() {
        let mut taken = HashSet::new();
        taken.insert("codex".into());
        assert_eq!(
            instance_id_problem("", &taken).as_deref(),
            Some("Enter an ID.")
        );
        assert!(instance_id_problem("1codex", &taken).is_some());
        assert!(instance_id_problem("bad id", &taken).is_some());
        assert!(instance_id_problem("codex", &taken).is_some());
        assert!(instance_id_problem("codex-2", &taken).is_none());
        assert!(instance_id_problem(&"a".repeat(65), &taken).is_some());
    }

    #[test]
    fn new_provider_instance_matches_defaults_and_optional_fields() {
        let codex = new_provider_instance("codex", "  Work  ", Some("#ABCDEF"));
        assert_eq!(codex.driver, "codex");
        assert_eq!(codex.display_name.as_deref(), Some("Work"));
        assert_eq!(codex.accent_color.as_deref(), Some("#abcdef"));
        assert_eq!(codex.enabled, Some(true));
        let config = codex.config.unwrap();
        assert_eq!(config["enabled"], true);
        assert_eq!(config["setupMode"], "existing");

        let claude = new_provider_instance("claudeAgent", "", Some("bad"));
        assert_eq!(claude.driver, "claudeAgent");
        assert!(claude.display_name.is_none());
        assert!(claude.accent_color.is_none());
        assert!(claude.config.is_none());
    }
}
