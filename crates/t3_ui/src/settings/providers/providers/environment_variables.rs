//! t3code `ProviderEnvironmentSection`（Launch settings 下的环境变量编辑）：
//! 读取/编辑 instance.environment（name/value/sensitive/secret 引用保留），
//! 通过 `providerInstanceMutation` upsert 写回。

use rune::tok::type_;
use rune::{El, TextEdit, Tx, col, row, text, text_input};
use rune_kit::IconButton;
use serde_json::Value;
use t3_contracts::provider::ProviderInstanceConfig;

use super::appearance::persist_instance;
use crate::app::AppState;
use crate::settings::primitives::{
    ROW_DESC, ROW_TITLE, action_button, selection_color, settings_group,
};
use crate::theme::{self, Palette};
use aa_ui_rune::icons;

#[derive(Clone, Debug)]
pub struct EnvironmentDraftRow {
    pub name: TextEdit,
    pub value: TextEdit,
    pub sensitive: bool,
    pub redacted: bool,
    pub original: Value,
}

pub(super) fn environment_entries(instance: Option<&ProviderInstanceConfig>) -> Vec<Value> {
    instance
        .and_then(|instance| instance.extra.get("environment"))
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
}

fn draft_from_entry(entry: &Value) -> Option<EnvironmentDraftRow> {
    let name = entry.get("name")?.as_str()?.to_owned();
    let redacted = entry
        .get("valueRedacted")
        .and_then(Value::as_bool)
        .unwrap_or(false)
        || entry.get("secret").is_some();
    let value = if redacted {
        String::new()
    } else {
        entry
            .get("value")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned()
    };
    let mut name_edit = TextEdit::default();
    name_edit.insert(&name);
    let mut value_edit = TextEdit::default();
    value_edit.insert(&value);
    Some(EnvironmentDraftRow {
        name: name_edit,
        value: value_edit,
        sensitive: entry
            .get("sensitive")
            .and_then(Value::as_bool)
            .unwrap_or(redacted),
        redacted,
        original: entry.clone(),
    })
}

pub(super) fn drafts_from_instance(
    instance: Option<&ProviderInstanceConfig>,
) -> Vec<EnvironmentDraftRow> {
    environment_entries(instance)
        .iter()
        .filter_map(draft_from_entry)
        .collect()
}

fn instance_with_environment(
    existing: Option<&ProviderInstanceConfig>,
    driver: &str,
    entries: Vec<Value>,
) -> ProviderInstanceConfig {
    let mut next = existing
        .cloned()
        .unwrap_or_else(|| ProviderInstanceConfig::new(driver));
    if entries.is_empty() {
        next.extra.remove("environment");
    } else {
        next.extra
            .insert("environment".into(), Value::Array(entries));
    }
    next
}

fn valid_env_name(name: &str) -> bool {
    let mut chars = name.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    (first.is_ascii_alphabetic() || first == '_')
        && chars.all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
}

fn publish_environment(rows: &[EnvironmentDraftRow]) -> Result<Vec<Value>, String> {
    let mut entries = Vec::with_capacity(rows.len());
    for row in rows {
        let name = row.name.text.trim();
        if !valid_env_name(name) {
            return Err("Enter a valid environment variable name (letters, digits, and _).".into());
        }
        let value = row.value.text.as_str();
        let mut entry = if row.redacted && value.is_empty() {
            let mut preserved = row.original.clone();
            if let Some(object) = preserved.as_object_mut() {
                object.insert("name".into(), Value::String(name.to_owned()));
            }
            preserved
        } else {
            serde_json::json!({
                "name": name,
                "value": value,
                "sensitive": row.sensitive,
            })
        };
        if let Some(object) = entry.as_object_mut() {
            object.insert("sensitive".into(), Value::Bool(row.sensitive));
        }
        entries.push(entry);
    }
    Ok(entries)
}

pub(crate) fn sync_drafts(s: &mut AppState) {
    let Some(selected) = super::super::resolved_selected_provider(s) else {
        s.provider_env_for = None;
        s.provider_env_rows.clear();
        s.provider_env_dirty = false;
        s.provider_env_error.clear();
        return;
    };
    if s.provider_env_for.as_deref() == Some(selected.as_str()) {
        return;
    }
    s.provider_env_rows = drafts_from_instance(s.provider_snapshot.instances.get(&selected));
    s.provider_env_for = Some(selected);
    s.provider_env_dirty = false;
    s.provider_env_error.clear();
}

fn save_environment(s: &mut AppState, instance_id: &str, driver: &str) {
    let entries = match publish_environment(&s.provider_env_rows) {
        Ok(entries) => entries,
        Err(problem) => {
            s.provider_env_error = problem;
            return;
        }
    };
    let next = instance_with_environment(
        s.provider_snapshot.instances.get(instance_id),
        driver,
        entries,
    );
    persist_instance(
        s,
        instance_id,
        next,
        format!("更新 provider {instance_id} 环境变量…"),
    );
    s.provider_env_rows = drafts_from_instance(s.provider_snapshot.instances.get(instance_id));
    s.provider_env_dirty = false;
    s.provider_env_error.clear();
}

fn env_row(s: &AppState, index: usize, p: Palette, k: &rune_kit::Kit) -> El {
    let row_draft = &s.provider_env_rows[index];
    let name_input = text_input(&row_draft.name, theme::ui_font(type_::LABEL, false))
        .key(format!("provider-env-name-{index}"))
        .single_line()
        .w(160.0)
        .h(28.0)
        .px(8.0)
        .radius(6.0)
        .border(1.0, p.input)
        .color(p.fg)
        .placeholder("VARIABLE_NAME", p.icon_muted)
        .label(format!("Environment variable name {}", index + 1))
        .on_edit(move |s: &mut AppState| &mut s.provider_env_rows[index].name);
    let value_input = text_input(&row_draft.value, theme::ui_font(type_::LABEL, false))
        .key(format!("provider-env-value-{index}"))
        .single_line()
        .grow(1.0)
        .min_w(0.0)
        .h(28.0)
        .px(8.0)
        .radius(6.0)
        .border(1.0, p.input)
        .color(p.fg)
        .placeholder(
            if row_draft.redacted {
                "Stored secret — enter a new value to replace"
            } else {
                "value"
            },
            p.icon_muted,
        )
        .label(format!("Environment variable value {}", index + 1))
        .on_edit(move |s: &mut AppState| &mut s.provider_env_rows[index].value);

    let sensitive_index = index;
    let sensitive = row_draft.sensitive;
    let lock = IconButton::new(if sensitive {
        &icons::LOCK
    } else {
        &icons::LOCK_OFF
    })
    .variant(rune_kit::IconButtonVariant::GhostMuted)
    .control_size(rune_kit::ControlSize::Regular)
    .label(if sensitive {
        "Mark as plain text"
    } else {
        "Mark as secret"
    })
    .help(if sensitive {
        "Secret. Click to make it plain text."
    } else {
        "Plain text. Click to make it a secret."
    })
    .on_press(move |s: &mut AppState, _: &mut Tx| {
        if let Some(draft) = s.provider_env_rows.get_mut(sensitive_index) {
            draft.sensitive = !draft.sensitive;
            if !draft.sensitive && draft.redacted {
                draft.redacted = false;
            }
            s.provider_env_dirty = true;
        }
    })
    .build(k)
    .key(format!("provider-env-sensitive-{index}"));

    row()
        .key(format!("provider-env-row-{index}"))
        .w_full()
        .gap(6.0)
        .items_center()
        .child(name_input)
        .child(value_input)
        .child(lock)
        .child(
            IconButton::new(&icons::X)
                .variant(rune_kit::IconButtonVariant::GhostMuted)
                .control_size(rune_kit::ControlSize::Regular)
                .label(format!("Remove environment variable {}", index + 1))
                .help("Remove")
                .on_press(move |s: &mut AppState, _: &mut Tx| {
                    if index < s.provider_env_rows.len() {
                        s.provider_env_rows.remove(index);
                        s.provider_env_dirty = true;
                        s.provider_env_error.clear();
                    }
                })
                .build(k)
                .key(format!("provider-env-remove-{index}")),
        )
}

pub(crate) fn view(s: &AppState, item: &crate::settings::providers::ProviderRow, p: Palette) -> El {
    let k = theme::kit(&p);
    let save_id = item.instance_id.clone();
    let save_driver = item.driver.clone();
    let add_button = action_button(
        "provider-env-add",
        "Add variable",
        p,
        |s: &mut AppState, _: &mut Tx| {
            s.provider_env_rows.push(EnvironmentDraftRow {
                name: TextEdit::default(),
                value: TextEdit::default(),
                sensitive: false,
                redacted: false,
                original: Value::Null,
            });
            s.provider_env_dirty = true;
            s.provider_env_error.clear();
        },
    );
    let mut controls = row().gap(8.0).items_center().child(add_button);
    if s.provider_env_dirty {
        controls = controls.child(action_button(
            "provider-env-save",
            "Save changes",
            p,
            move |s: &mut AppState, _: &mut Tx| {
                save_environment(s, &save_id, &save_driver);
            },
        ));
    }
    let header = row()
        .key("provider-env-header")
        .w_full()
        .gap(16.0)
        .items_center()
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(2.0)
                .child(
                    text("Environment variables")
                        .font(theme::ui_font(ROW_TITLE, false))
                        .color(p.fg)
                        .selectable(true)
                        .selection_color(selection_color(p)),
                )
                .child(
                    text(
                        "Set each time this provider starts, for example an API key or a base URL.",
                    )
                    .font(theme::ui_font(ROW_DESC, false))
                    .color(p.muted)
                    .wrap()
                    .selectable(true)
                    .selection_color(selection_color(p)),
                ),
        )
        .child(controls);
    let mut body = col()
        .key("provider-env-body")
        .w_full()
        .px(16.0)
        .py(10.0)
        .gap(8.0)
        .child(header);
    if s.provider_env_rows.is_empty() {
        body = body.child(
            text("No environment variables.")
                .key("provider-env-empty")
                .font(theme::ui_font(ROW_DESC, false))
                .color(p.muted),
        );
    } else {
        for index in 0..s.provider_env_rows.len() {
            body = body.child(env_row(s, index, p, &k));
        }
        if s.provider_env_rows.iter().any(|row| row.redacted) {
            body = body.child(
                text("To rename a saved secret or make it plain text, enter its value again.")
                    .font(theme::ui_font(ROW_DESC, false))
                    .color(p.muted)
                    .wrap(),
            );
        }
    }
    if !s.provider_env_error.is_empty() {
        body = body.child(
            text(s.provider_env_error.clone())
                .key("provider-env-error")
                .font(theme::ui_font(ROW_DESC, false))
                .color(p.destructive)
                .wrap(),
        );
    }
    let title = row()
        .key("provider-launch-settings-header")
        .w_full()
        .px(16.0)
        .gap(8.0)
        .items_center()
        .child(
            text("Launch settings")
                .font(theme::ui_font(
                    crate::settings::primitives::SECTION_TITLE,
                    false,
                ))
                .color(p.fg)
                .selectable(true)
                .selection_color(selection_color(p)),
        );
    col()
        .key("provider-launch-settings-section")
        .w_full()
        .gap(10.0)
        .child(title)
        .child(settings_group(
            "provider-environment-group",
            vec![body],
            &crate::theme::kit(&p),
        ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn draft(name: &str, value: &str, sensitive: bool) -> EnvironmentDraftRow {
        let mut name_edit = TextEdit::default();
        name_edit.insert(name);
        let mut value_edit = TextEdit::default();
        value_edit.insert(value);
        EnvironmentDraftRow {
            name: name_edit,
            value: value_edit,
            sensitive,
            redacted: false,
            original: Value::Null,
        }
    }

    #[test]
    fn parses_and_preserves_redacted_secret_entries() {
        let instance: ProviderInstanceConfig = serde_json::from_value(serde_json::json!({
            "driver": "codex",
            "environment": [
                { "name": "CODEX_HOME", "value": "/tmp/codex", "sensitive": false },
                { "name": "OPENAI_API_KEY", "value": "", "sensitive": true, "valueRedacted": true, "secret": { "ref": "vault://key" } }
            ]
        }))
        .unwrap();
        let mut drafts = drafts_from_instance(Some(&instance));
        assert_eq!(drafts.len(), 2);
        assert!(drafts[1].redacted);
        assert!(drafts[1].value.text.is_empty());

        drafts[0].value = TextEdit::default();
        drafts[0].value.insert("/tmp/codex-2");
        drafts[1].name.text.clear();
        drafts[1].name.insert("OPENAI_API_KEY_2");
        let published = publish_environment(&drafts).unwrap();
        assert_eq!(published[0]["value"], "/tmp/codex-2");
        assert_eq!(published[1]["name"], "OPENAI_API_KEY_2");
        assert_eq!(published[1]["secret"]["ref"], "vault://key");
        assert_eq!(published[1]["sensitive"], true);
    }

    #[test]
    fn rejects_invalid_names_and_round_trips_config_extra() {
        assert!(publish_environment(&[draft("", "x", false)]).is_err());
        assert!(publish_environment(&[draft("1BAD", "x", false)]).is_err());
        assert!(publish_environment(&[draft("GOOD_NAME", "x", false)]).is_ok());

        let instance: ProviderInstanceConfig = serde_json::from_value(serde_json::json!({
            "driver": "codex",
            "enabled": true,
            "environment": [{ "name": "A", "value": "1", "sensitive": false }]
        }))
        .unwrap();
        let next = instance_with_environment(
            Some(&instance),
            "codex",
            publish_environment(&[draft("B", "2", true)]).unwrap(),
        );
        assert_eq!(next.enabled, Some(true));
        assert_eq!(next.extra["environment"][0]["name"], "B");
        let cleared = instance_with_environment(Some(&next), "codex", Vec::new());
        assert!(cleared.extra.get("environment").is_none());
    }
}
