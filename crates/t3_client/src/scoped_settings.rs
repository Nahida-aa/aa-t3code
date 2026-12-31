//! 作用域设置的 patch 构造 —— 对应 t3code `packages/client-runtime/src/scopedSettings.ts`。
//!
//! 无 GUI / 无 Rune 依赖；纯逻辑来源解析在 `t3_shared::project_settings`，
//! 多目标聚合与视图在 `t3_ui::settings`。

use std::collections::BTreeMap;

use serde_json::{Map, Value};
use t3_contracts::server_settings::{
    ProjectSettingsOverrides, ServerSettingsPatch, ServerSettingsSnapshot,
};
use t3_shared::project_settings::{
    clear_project_settings_overrides, is_project_scoped_setting_key,
};

/// 对齐上游 `patchProjectOverrides`：把 `patch` 逐 key 合并到该项目的覆盖条目。
/// `Value::Null` 表示继承，删除不可为 null 的覆盖键。
pub fn patch_project_overrides(
    settings: &ServerSettingsSnapshot,
    project_id: &str,
    patch: &Map<String, Value>,
) -> ProjectSettingsOverrides {
    let mut next = settings
        .project_settings_overrides
        .get(project_id)
        .cloned()
        .unwrap_or_default();
    for (key, value) in patch {
        if !is_project_scoped_setting_key(key) {
            continue;
        }
        if value.is_null() {
            if key == "providerInstances" {
                next.provider_instances = None;
            } else {
                next.extra.remove(key);
            }
            continue;
        }
        if key == "providerInstances" {
            if let Some(map) = value.as_object() {
                let mut instances = next.provider_instances.take().unwrap_or_default();
                for (instance_id, config) in map {
                    let mut entry = instances.remove(instance_id).unwrap_or_default();
                    if let Some(enabled) = config.get("enabled").and_then(Value::as_bool) {
                        entry.enabled = Some(enabled);
                    }
                    if let Some(extra) = config.as_object() {
                        for (extra_key, extra_value) in extra {
                            if extra_key != "enabled" {
                                entry.extra.insert(extra_key.clone(), extra_value.clone());
                            }
                        }
                    }
                    instances.insert(instance_id.clone(), entry);
                }
                next.provider_instances = Some(instances);
            }
            continue;
        }
        next.extra.insert(key.clone(), value.clone());
    }
    next
}

/// 生成「清除项目覆盖、回到继承值」的 `server.updateSettings` patch。
/// 对齐上游 `scopedSettings.ts` 的 `clearOverrides` 分支：条目清空时写 `null` 让服务端删除。
pub fn clear_override_patch(
    settings: &ServerSettingsSnapshot,
    project_ids: &[String],
    keys: &[String],
) -> ServerSettingsPatch {
    let mut overrides = BTreeMap::new();
    for project_id in project_ids {
        overrides.insert(
            project_id.clone(),
            clear_project_settings_overrides(settings, project_id, keys),
        );
    }
    ServerSettingsPatch {
        project_settings_overrides: Some(overrides),
        ..ServerSettingsPatch::default()
    }
}

/// 生成「写入项目覆盖」的 `server.updateSettings` patch。
pub fn write_override_patch(
    settings: &ServerSettingsSnapshot,
    project_ids: &[String],
    patch: &Map<String, Value>,
) -> ServerSettingsPatch {
    let mut overrides = BTreeMap::new();
    for project_id in project_ids {
        let next = patch_project_overrides(settings, project_id, patch);
        overrides.insert(project_id.clone(), (!next.is_empty()).then_some(next));
    }
    ServerSettingsPatch {
        project_settings_overrides: Some(overrides),
        ..ServerSettingsPatch::default()
    }
}

/// 对齐上游 `scopedSettingsAreMixed`。
pub fn scoped_settings_are_mixed(values: &[Option<&Value>]) -> bool {
    let Some(first) = values.first() else {
        return false;
    };
    values.iter().any(|candidate| candidate != first)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn json_map(entries: Vec<(&str, Value)>) -> Map<String, Value> {
        entries
            .into_iter()
            .map(|(key, value)| (key.to_owned(), value))
            .collect()
    }

    fn snapshot_with_override() -> ServerSettingsSnapshot {
        let mut settings = ServerSettingsSnapshot::default();
        let mut entry = ProjectSettingsOverrides::default();
        entry
            .extra
            .insert("continueThreadsAfterServerUpdate".to_owned(), json!(false));
        settings
            .project_settings_overrides
            .insert("p1".to_owned(), entry);
        settings
    }

    #[test]
    fn patch_project_overrides_merges_and_clears_on_null() {
        let settings = snapshot_with_override();
        let next = patch_project_overrides(
            &settings,
            "p1",
            &json_map(vec![("responseStreamingMode", json!("smooth"))]),
        );
        assert_eq!(
            next.extra.get("continueThreadsAfterServerUpdate"),
            Some(&json!(false))
        );
        assert_eq!(
            next.extra.get("responseStreamingMode"),
            Some(&json!("smooth"))
        );
        let cleared = patch_project_overrides(
            &settings,
            "p1",
            &json_map(vec![("continueThreadsAfterServerUpdate", Value::Null)]),
        );
        assert!(cleared.is_empty());
    }

    #[test]
    fn clear_override_patch_writes_null_when_entry_becomes_empty() {
        let settings = snapshot_with_override();
        let patch = clear_override_patch(
            &settings,
            &["p1".to_owned(), "p2".to_owned()],
            &["continueThreadsAfterServerUpdate".to_owned()],
        );
        let overrides = patch.project_settings_overrides.expect("overrides");
        assert_eq!(overrides.get("p1"), Some(&None));
        assert_eq!(overrides.get("p2"), Some(&None));
    }

    #[test]
    fn detects_mixed_scoped_values() {
        assert!(!scoped_settings_are_mixed(&[
            Some(&json!(true)),
            Some(&json!(true))
        ]));
        assert!(scoped_settings_are_mixed(&[
            Some(&json!(true)),
            Some(&json!(false))
        ]));
    }
}
