//! 设置作用域的 UI 聚合与继承标记 —— 对应 t3code
//! `apps/web/src/components/settings/scopedSettings.ts:235` 的 `scopedSettingsSource` 与
//! `SettingInheritance.tsx` 的 `SettingInheritanceState` / `SettingInheritance`。
//!
//! 纯逻辑来源解析在 `t3_shared::project_settings`，写回 patch 在 `t3_client::scoped_settings`。

use aa_ui_rune::icons;
use rune::{El, Tx, icon};
use serde_json::Value;
use t3_shared::project_settings::{
    ProjectSettingSource, is_environment_setting_customized, is_project_scoped_setting_key,
};

use crate::app::AppState;
use crate::settings::setting_reset_button_with_help;
use crate::theme::Palette;

/// 对齐上游 `ScopedSettingSource = ProjectSettingSource | "mixed"`。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScopedSettingSource {
    Environment,
    Project,
    T3Json,
    Mixed,
}

impl ScopedSettingSource {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Environment => "environment",
            Self::Project => "project",
            Self::T3Json => "t3.json",
            Self::Mixed => "mixed",
        }
    }

    pub fn from_project(source: ProjectSettingSource) -> Self {
        match source {
            ProjectSettingSource::Environment => Self::Environment,
            ProjectSettingSource::Project => Self::Project,
            ProjectSettingSource::T3Json => Self::T3Json,
        }
    }
}

/// 对齐 `scopedSettingsSource` (`scopedSettings.ts:235`)：对多个 target 的 `sources` 聚合。
pub fn scoped_settings_source(
    targets: &[std::collections::BTreeMap<String, ProjectSettingSource>],
    keys: &[String],
) -> ScopedSettingSource {
    let scoped: Vec<&String> = keys
        .iter()
        .filter(|key| is_project_scoped_setting_key(key))
        .collect();
    if scoped.is_empty() || targets.is_empty() {
        return ScopedSettingSource::Environment;
    }
    let mut sources: Vec<ProjectSettingSource> = Vec::new();
    for target_sources in targets {
        for key in &scoped {
            if let Some(source) = target_sources.get(*key)
                && !sources.contains(source)
            {
                sources.push(*source);
            }
        }
    }
    if sources.len() > 1 {
        ScopedSettingSource::Mixed
    } else {
        sources
            .first()
            .copied()
            .map(ScopedSettingSource::from_project)
            .unwrap_or(ScopedSettingSource::Environment)
    }
}

/// 对齐 `SettingInheritance` 的 `state` (`settingsLayout.tsx:470`)。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingInheritanceState {
    Default,
    Environment,
    Inherited,
    Overridden,
    Mixed,
}

impl SettingInheritanceState {
    pub fn summary(self) -> &'static str {
        match self {
            Self::Default => "Built-in default",
            Self::Environment => "Set on the environment",
            Self::Inherited => "Inherited from environment",
            Self::Overridden => "Overridden for this project",
            Self::Mixed => "Mixed across selected environments",
        }
    }

    /// 上游 `default` / `environment` 状态平时 opacity-0，hover/focus 才显现。
    pub fn is_quiet(self) -> bool {
        matches!(self, Self::Default | Self::Environment)
    }
}

/// 对齐 `settingsLayout.tsx:470-486` 的继承状态派生顺序。
pub fn setting_inheritance_state(
    scoped_keys_non_empty: bool,
    mixed: bool,
    source: ScopedSettingSource,
    customized: bool,
) -> SettingInheritanceState {
    if mixed || source == ScopedSettingSource::Mixed {
        return SettingInheritanceState::Mixed;
    }
    match source {
        ScopedSettingSource::Project => SettingInheritanceState::Overridden,
        ScopedSettingSource::T3Json => SettingInheritanceState::Inherited,
        ScopedSettingSource::Environment if scoped_keys_non_empty => {
            SettingInheritanceState::Inherited
        }
        ScopedSettingSource::Environment if customized => SettingInheritanceState::Environment,
        ScopedSettingSource::Environment => SettingInheritanceState::Default,
        ScopedSettingSource::Mixed => unreachable!(),
    }
}

/// 对齐 `SettingInheritance` 的 `LayersIcon` 12pt 标记（`SettingInheritance.tsx:399`）。
pub fn setting_inheritance_badge(
    key: impl Into<String>,
    state: SettingInheritanceState,
    p: Palette,
) -> El {
    let color = match state {
        SettingInheritanceState::Overridden => p.action,
        SettingInheritanceState::Mixed => p.warning_foreground,
        _ => p.icon_muted,
    };
    let mut el = icon(&icons::LAYERS, 12.0)
        .key(key.into())
        .color(color)
        .help(state.summary());
    if state.is_quiet() {
        el = el.opacity(0.0);
    }
    el
}

/// 对齐 `isEnvironmentSettingCustomized`（`SettingInheritance.tsx:167`）。
pub fn environment_setting_customized(value: Option<&Value>, default: Option<&Value>) -> bool {
    is_environment_setting_customized(value, default)
}

/// 生成某一 server 设置行的标题侧动作（重置按钮 + 继承标记）。
/// 项目覆盖存在时重置走 `clear_override_patch`（回到继承值），否则写回内置默认值。
#[allow(clippy::too_many_arguments)]
pub fn server_setting_title_actions<S: 'static>(
    s: &AppState,
    row_key: &str,
    setting_key: &str,
    customized: bool,
    default_reset_label: &'static str,
    inherited_reset_label: &'static str,
    default_patch: serde_json::Map<String, Value>,
    p: Palette,
    on_patch: impl Fn(&mut S, &mut Tx, serde_json::Value) + 'static,
) -> Vec<El> {
    let project_id = s.project_scope.clone();
    let resolved = t3_shared::project_settings::project_overrides_for(
        &s.server_settings,
        project_id.as_deref(),
    );
    let source = resolved
        .sources
        .get(setting_key)
        .copied()
        .unwrap_or(ProjectSettingSource::Environment);
    let is_overridden = source == ProjectSettingSource::Project;
    let scoped_source = ScopedSettingSource::from_project(source);
    let state = setting_inheritance_state(true, false, scoped_source, customized);

    let mut actions = Vec::new();
    if customized || is_overridden {
        let (label, help, patch) = if is_overridden {
            let ids = project_id.map(|id| vec![id]).unwrap_or_default();
            let patch = t3_client::scoped_settings::clear_override_patch(
                &s.server_settings,
                &ids,
                &[setting_key.to_owned()],
            );
            let value = serde_json::to_value(patch).unwrap_or(Value::Null);
            (inherited_reset_label, "Reset to inherited value", value)
        } else {
            (
                default_reset_label,
                "Reset to default",
                Value::Object(default_patch),
            )
        };
        actions.push(setting_reset_button_with_help(
            format!("{row_key}-reset"),
            label,
            help,
            p,
            move |s: &mut S, tx: &mut Tx| on_patch(s, tx, patch.clone()),
        ));
    }
    actions.push(setting_inheritance_badge(
        format!("{row_key}-inheritance"),
        state,
        p,
    ));
    actions
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;
    use t3_shared::project_settings::ProjectSettingSource;

    #[test]
    fn scoped_source_ignores_non_project_keys_and_detects_mixed() {
        let targets = vec![
            BTreeMap::from([
                (
                    "continueThreadsAfterServerUpdate".to_owned(),
                    ProjectSettingSource::Project,
                ),
                ("language".to_owned(), ProjectSettingSource::Environment),
            ]),
            BTreeMap::from([(
                "continueThreadsAfterServerUpdate".to_owned(),
                ProjectSettingSource::T3Json,
            )]),
        ];
        assert_eq!(
            scoped_settings_source(&targets, &["language".to_owned()]),
            ScopedSettingSource::Environment
        );
        assert_eq!(
            scoped_settings_source(&targets, &["continueThreadsAfterServerUpdate".to_owned()]),
            ScopedSettingSource::Mixed
        );
    }

    #[test]
    fn inheritance_state_matches_upstream_order() {
        assert_eq!(
            setting_inheritance_state(true, false, ScopedSettingSource::Project, false),
            SettingInheritanceState::Overridden
        );
        assert_eq!(
            setting_inheritance_state(false, false, ScopedSettingSource::Environment, true),
            SettingInheritanceState::Environment
        );
        assert_eq!(
            setting_inheritance_state(false, true, ScopedSettingSource::Environment, false),
            SettingInheritanceState::Mixed
        );
        assert_eq!(
            setting_inheritance_state(true, false, ScopedSettingSource::Environment, false),
            SettingInheritanceState::Inherited
        );
    }
}
