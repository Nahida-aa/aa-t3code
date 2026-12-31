//! 项目作用域设置的来源解析与覆盖清除 —— 对应 t3code
//! `packages/shared/src/projectSettings.ts`、`packages/contracts/src/settings.ts`
//! 的 `PROJECT_SCOPED_SERVER_SETTING_KEYS` 与 `packages/contracts/src/t3ProjectFile.ts`
//! 的 `PROJECT_FILE_BACKED_SETTINGS`。
//!
//! 纯逻辑：无 Rune、网络或文件系统依赖。多环境/多目标的聚合在 `t3_ui::settings`，
//! 写回 patch 在 `t3_client::scoped_settings`。

use std::collections::BTreeMap;

use serde_json::{Map, Value};
use t3_contracts::server_settings::{ProjectSettingsOverrides, ServerSettingsSnapshot};

/// 对齐上游 `ProjectSettingSource`。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProjectSettingSource {
    Environment,
    Project,
    T3Json,
}

impl ProjectSettingSource {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Environment => "environment",
            Self::Project => "project",
            Self::T3Json => "t3.json",
        }
    }
}

/// 对齐上游 `PROJECT_SCOPED_SERVER_SETTING_KEYS`。
pub const PROJECT_SCOPED_SERVER_SETTING_KEYS: &[&str] = &[
    "worktreeCleanup",
    "defaultModelSelection",
    "defaultRuntimeMode",
    "defaultThreadEnvMode",
    "newWorktreesStartFromOrigin",
    "worktreeSubmodules",
    "defaultAutoPull",
    "defaultProjectScripts",
    "enableAgentBrowserAccess",
    "enableAgentDeviceAccess",
    "textGenerationModelSelection",
    "threadTitleInstructions",
    "sourceControlWriterModelSelection",
    "reviewGuideModelSelection",
    "reviewGuideInstructions",
    "sourceControlWritingStyle",
    "removeAgentCreditsOnMerge",
    "branchNamingMode",
    "branchNamePrefix",
    "branchNameInstructions",
    "pullRequestMergeMethod",
    "sidebarAutoSettleOnMerge",
    "sidebarAutoSettleAfterDays",
    "sidebarAutoSettleKeepPullRequests",
    "continueThreadsAfterServerUpdate",
    "responseStreamingMode",
    "speechProjectCustomWords",
    "mcpServers",
    "disabledSkills",
];

pub fn is_project_scoped_setting_key(key: &str) -> bool {
    PROJECT_SCOPED_SERVER_SETTING_KEYS.contains(&key)
}

/// 对齐上游 `PROJECT_FILE_BACKED_SETTINGS`：`(t3.json 字段名, 内置默认值)`。
pub const PROJECT_FILE_BACKED_SETTINGS: &[(&str, &str, &str)] = &[
    ("defaultThreadEnvMode", "defaultThreadEnvMode", "local"),
    ("worktreeSubmodules", "worktreeSubmodules", "recursive"),
];

/// 对齐上游 `resolveProjectFileBackedSetting`。`setting` 为环境层值（`None` 表示 null / 未设置）。
pub fn resolve_project_file_backed_setting(
    key: &str,
    setting: Option<Value>,
    project_file: Option<&Map<String, Value>>,
) -> (Value, ProjectSettingSource) {
    if let Some(value) = setting {
        return (value, ProjectSettingSource::Environment);
    }
    let Some((_, field, built_in)) = PROJECT_FILE_BACKED_SETTINGS
        .iter()
        .find(|(setting_key, _, _)| *setting_key == key)
    else {
        return (Value::Null, ProjectSettingSource::Environment);
    };
    match project_file.and_then(|file| file.get(*field)) {
        Some(value) if !value.is_null() => (value.clone(), ProjectSettingSource::T3Json),
        _ => (Value::from(*built_in), ProjectSettingSource::Environment),
    }
}

/// 对齐上游 `ResolvedProjectSettings`：生效值 + 逐 key 来源 + 项目覆盖条目。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ResolvedProjectSettings {
    pub overrides: Map<String, Value>,
    pub sources: BTreeMap<String, ProjectSettingSource>,
}

fn environment_sources() -> BTreeMap<String, ProjectSettingSource> {
    PROJECT_SCOPED_SERVER_SETTING_KEYS
        .iter()
        .map(|key| ((*key).to_owned(), ProjectSettingSource::Environment))
        .collect()
}

/// 项目覆盖的原始 JSON 视图：已知强类型字段 `providerInstances` + `extra` 里的未知键。
fn overrides_for_project(
    settings: &ServerSettingsSnapshot,
    project_id: Option<&str>,
) -> Map<String, Value> {
    let Some(project_id) = project_id else {
        return Map::new();
    };
    let Some(entry) = settings.project_settings_overrides.get(project_id) else {
        return Map::new();
    };
    let mut overrides = entry.extra.clone();
    if let Some(instances) = &entry.provider_instances
        && !instances.is_empty()
    {
        let map = serde_json::to_value(instances).unwrap_or(Value::Null);
        if let Some(map) = map.as_object() {
            overrides.insert("providerInstances".to_owned(), Value::Object(map.clone()));
        }
    }
    overrides
}

/// 对齐上游 `resolveProjectSettings`：逐 key 解析 `environment` / `project` / `t3.json` 来源。
/// `settings_value` 提供环境层该 key 的原始值，`project_file` 提供 `t3.json` 内容（可选）。
pub fn resolve_project_settings(
    overrides: &Map<String, Value>,
    settings_value: impl Fn(&str) -> Option<Value>,
    project_file: Option<&Map<String, Value>>,
) -> ResolvedProjectSettings {
    let mut sources = environment_sources();
    if let Some(file) = project_file {
        for (key, _, _) in PROJECT_FILE_BACKED_SETTINGS {
            let effective_from_file = match overrides.get(*key) {
                Some(Value::Null) | None => settings_value(key).is_none(),
                Some(_) => false,
            };
            if effective_from_file {
                let (_, source) = resolve_project_file_backed_setting(key, None, Some(file));
                sources.insert((*key).to_owned(), source);
            }
        }
    }
    for key in PROJECT_SCOPED_SERVER_SETTING_KEYS {
        match overrides.get(*key) {
            None | Some(Value::Null) => {}
            Some(_) => {
                sources.insert((*key).to_owned(), ProjectSettingSource::Project);
            }
        }
    }
    ResolvedProjectSettings {
        overrides: overrides.clone(),
        sources,
    }
}

/// 从 `ServerSettingsSnapshot` 直接构造项目覆盖视图。
pub fn project_overrides_for(
    settings: &ServerSettingsSnapshot,
    project_id: Option<&str>,
) -> ResolvedProjectSettings {
    let overrides = overrides_for_project(settings, project_id);
    resolve_project_settings(&overrides, |_| None, None)
}

/// 对齐上游 `hasProjectSettingsOverrides`。
pub fn has_project_settings_overrides(settings: &ServerSettingsSnapshot) -> bool {
    settings
        .project_settings_overrides
        .values()
        .any(|entry| !entry.is_empty())
}

/// 对齐上游 `clearProjectSettingsOverrides`：删除指定 key 后若条目为空则返回 `None`。
pub fn clear_project_settings_overrides(
    settings: &ServerSettingsSnapshot,
    project_id: &str,
    keys: &[String],
) -> Option<ProjectSettingsOverrides> {
    let current = settings.project_settings_overrides.get(project_id)?;
    let mut next = current.clone();
    for key in keys {
        if key == "providerInstances" {
            next.provider_instances = None;
        } else {
            next.extra.remove(key);
        }
    }
    (!next.is_empty()).then_some(next)
}

/// 对齐上游 `isEnvironmentSettingCustomized`（`SettingInheritance.tsx:167`）：
/// 环境层值与内置默认值不同即为 customized。
pub fn is_environment_setting_customized(value: Option<&Value>, default: Option<&Value>) -> bool {
    value != default
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn sample_snapshot() -> ServerSettingsSnapshot {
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
    fn resolves_project_and_environment_sources() {
        let settings = sample_snapshot();
        let resolved = project_overrides_for(&settings, Some("p1"));
        assert_eq!(
            resolved.sources["continueThreadsAfterServerUpdate"],
            ProjectSettingSource::Project
        );
        assert_eq!(
            resolved.sources["responseStreamingMode"],
            ProjectSettingSource::Environment
        );
        assert_eq!(
            project_overrides_for(&settings, Some("p2")).sources["continueThreadsAfterServerUpdate"],
            ProjectSettingSource::Environment
        );
    }

    #[test]
    fn resolves_t3_json_file_backed_source_only_when_unset() {
        let file: Map<String, Value> = [("defaultThreadEnvMode".to_owned(), json!("worktree"))]
            .into_iter()
            .collect();
        let overrides = Map::new();
        let resolved = resolve_project_settings(
            &overrides,
            |key| (key == "defaultThreadEnvMode").then(|| json!("local")),
            Some(&file),
        );
        assert_eq!(
            resolved.sources["defaultThreadEnvMode"],
            ProjectSettingSource::Environment
        );
        let resolved = resolve_project_settings(&overrides, |_| None, Some(&file));
        assert_eq!(
            resolved.sources["defaultThreadEnvMode"],
            ProjectSettingSource::T3Json
        );
    }

    #[test]
    fn clears_project_override_keys_and_entry() {
        let settings = sample_snapshot();
        let partial = clear_project_settings_overrides(&settings, "p1", &["otherKey".to_owned()])
            .expect("entry should remain");
        assert!(!partial.is_empty());
        let cleared = clear_project_settings_overrides(
            &settings,
            "p1",
            &["continueThreadsAfterServerUpdate".to_owned()],
        );
        assert_eq!(cleared, None);
    }

    #[test]
    fn detects_environment_customization() {
        assert!(!is_environment_setting_customized(
            Some(&json!(true)),
            Some(&json!(true))
        ));
        assert!(is_environment_setting_customized(
            Some(&json!(false)),
            Some(&json!(true))
        ));
    }
}
