//! 对齐 t3code `packages/client-runtime/src/providerEnvironmentVariables.ts`：
//! 环境变量草稿 seed/reconcile/publish、secret ref 与通用环境变量合并、managed 锁定判定。

use std::collections::BTreeSet;

use t3_contracts::managed_policy::ManagedInstanceLocks;
use t3_contracts::provider::{
    ProviderInstanceEnvironmentValue, ProviderInstanceEnvironmentVariable,
};
use t3_contracts::secret_reference::SecretReference;

pub const ENVIRONMENT_VARIABLE_NAME_PLACEHOLDER: &str = "VARIABLE_NAME";
pub const DRAFT_ROW_ID_PREFIX: &str = "provider-env-";
const SAVED_ROW_ID_PREFIX: &str = "saved-env-";

/// 对齐 `ProviderInstanceEnvironmentVariableName`：trim 后非空、<=128、
/// `^[a-zA-Z_][a-zA-Z0-9_]*$`。
pub fn provider_environment_variable_name(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.chars().count() > 128 {
        return None;
    }
    let mut chars = trimmed.chars();
    let first = chars.next()?;
    if !(first.is_ascii_alphabetic() || first == '_') {
        return None;
    }
    if !chars.all(|ch| ch.is_ascii_alphanumeric() || ch == '_') {
        return None;
    }
    Some(trimmed.to_owned())
}

pub fn validate_environment_variable_name(raw: &str) -> bool {
    provider_environment_variable_name(raw).is_some()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProviderEnvironmentDraftRow {
    pub id: String,
    pub name: String,
    pub value: ProviderInstanceEnvironmentValue,
    pub sensitive: bool,
    pub value_redacted: Option<bool>,
}

impl ProviderEnvironmentDraftRow {
    pub fn is_draft(&self) -> bool {
        self.id.starts_with(DRAFT_ROW_ID_PREFIX)
    }

    pub fn to_variable(&self) -> ProviderInstanceEnvironmentVariable {
        ProviderInstanceEnvironmentVariable {
            name: self.name.clone(),
            value: self.value.clone(),
            sensitive: self.sensitive,
            value_redacted: self.value_redacted,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProviderEnvironmentDraft {
    pub rows: Vec<ProviderEnvironmentDraftRow>,
    pub seen: Vec<ProviderInstanceEnvironmentVariable>,
    pub last_published: Option<Vec<ProviderInstanceEnvironmentVariable>>,
}

pub fn make_environment_draft_row(next_draft_id: &mut u64) -> ProviderEnvironmentDraftRow {
    let id = *next_draft_id;
    *next_draft_id += 1;
    ProviderEnvironmentDraftRow {
        id: format!("{DRAFT_ROW_ID_PREFIX}{id}"),
        name: String::new(),
        value: ProviderInstanceEnvironmentValue::String(String::new()),
        sensitive: true,
        value_redacted: None,
    }
}

fn environment_values_equal(
    left: &ProviderInstanceEnvironmentValue,
    right: &ProviderInstanceEnvironmentValue,
) -> bool {
    left == right
}

pub fn provider_environments_equal(
    left: &[ProviderInstanceEnvironmentVariable],
    right: &[ProviderInstanceEnvironmentVariable],
) -> bool {
    left.len() == right.len()
        && left.iter().zip(right).all(|(variable, other)| {
            variable.name == other.name
                && environment_values_equal(&variable.value, &other.value)
                && variable.sensitive == other.sensitive
                && variable.value_redacted == other.value_redacted
        })
}

fn to_environment_draft_rows(
    environment: &[ProviderInstanceEnvironmentVariable],
    previous_rows: &[ProviderEnvironmentDraftRow],
    next_saved_id: &mut u64,
) -> Vec<ProviderEnvironmentDraftRow> {
    let mut unclaimed: Vec<ProviderEnvironmentDraftRow> = previous_rows.to_vec();
    environment
        .iter()
        .map(|variable| {
            let match_index = unclaimed.iter().position(|row| row.name == variable.name);
            let previous = match_index.map(|index| unclaimed.remove(index));
            let id = match previous {
                Some(row) => row.id,
                None => {
                    let id = *next_saved_id;
                    *next_saved_id += 1;
                    format!("{SAVED_ROW_ID_PREFIX}{id}")
                }
            };
            ProviderEnvironmentDraftRow {
                id,
                name: variable.name.clone(),
                value: variable.value.clone(),
                sensitive: variable.sensitive,
                value_redacted: variable.value_redacted,
            }
        })
        .collect()
}

pub fn seed_environment_draft(
    environment: &[ProviderInstanceEnvironmentVariable],
    next_saved_id: &mut u64,
) -> ProviderEnvironmentDraft {
    ProviderEnvironmentDraft {
        rows: to_environment_draft_rows(environment, &[], next_saved_id),
        seen: environment.to_vec(),
        last_published: None,
    }
}

/// 跟随 server 保存的 environment，保留 server 尚未确认的新行。
pub fn reconcile_environment_draft(
    stored: &ProviderEnvironmentDraft,
    incoming: &[ProviderInstanceEnvironmentVariable],
    next_saved_id: &mut u64,
) -> ProviderEnvironmentDraft {
    if provider_environments_equal(&stored.seen, incoming) {
        return stored.clone();
    }
    let echo = stored
        .last_published
        .as_deref()
        .is_some_and(|published| provider_environments_equal(published, incoming));
    let rows = if echo {
        stored.rows.clone()
    } else {
        to_environment_draft_rows(incoming, &stored.rows, next_saved_id)
    };
    let mut next = ProviderEnvironmentDraft {
        rows,
        seen: incoming.to_vec(),
        last_published: None,
    };
    if !echo {
        let acknowledged: BTreeSet<&str> = stored.seen.iter().map(|v| v.name.as_str()).collect();
        let unpublished: Vec<ProviderEnvironmentDraftRow> = stored
            .rows
            .iter()
            .filter(|row| {
                row.is_draft()
                    && !acknowledged.contains(row.name.as_str())
                    && !next.rows.iter().any(|incoming| incoming.name == row.name)
            })
            .cloned()
            .collect();
        next.rows.extend(unpublished);
    }
    next
}

/// 更新草稿的 `last_published` 与 `seen`（保存动作发出后调用）。
pub fn record_environment_published(
    draft: &mut ProviderEnvironmentDraft,
    published: Vec<ProviderInstanceEnvironmentVariable>,
) {
    draft.last_published = Some(published.clone());
    draft.seen = published;
}

/// 空白行跳过；其它名字非法行（或已保存 secret 丢失名字）阻塞整表发布。
pub fn environment_row_blocks_publish(row: &ProviderEnvironmentDraftRow) -> bool {
    let name = row.name.trim();
    if validate_environment_variable_name(name) {
        return false;
    }
    let non_empty_value = match &row.value {
        ProviderInstanceEnvironmentValue::String(value) => !value.is_empty(),
        ProviderInstanceEnvironmentValue::Secret(_) => true,
    };
    !name.is_empty() || non_empty_value || !row.sensitive || row.value_redacted == Some(true)
}

/// `rows` 能保存的完整 environment；任一行阻塞时返回 `None`。
pub fn publish_environment_rows(
    rows: &[ProviderEnvironmentDraftRow],
) -> Option<Vec<ProviderInstanceEnvironmentVariable>> {
    let mut published = Vec::new();
    for row in rows {
        if environment_row_blocks_publish(row) {
            return None;
        }
        let name = row.name.trim();
        if !validate_environment_variable_name(name) {
            continue;
        }
        published.push(ProviderInstanceEnvironmentVariable {
            name: name.to_owned(),
            value: row.value.clone(),
            sensitive: row.sensitive,
            value_redacted: row.value_redacted,
        });
    }
    Some(published)
}

/// 输入值会覆盖已保存值，行不再代表服务端脱敏 secret。
pub fn patch_environment_row_value(
    row: &ProviderEnvironmentDraftRow,
    value: ProviderInstanceEnvironmentValue,
) -> ProviderEnvironmentDraftRow {
    ProviderEnvironmentDraftRow {
        value,
        value_redacted: Some(false),
        ..row.clone()
    }
}

pub fn set_environment_row_secret(
    row: &ProviderEnvironmentDraftRow,
    secret: Option<SecretReference>,
) -> ProviderEnvironmentDraftRow {
    let has_secret = secret.is_some();
    ProviderEnvironmentDraftRow {
        value: secret.map_or_else(
            || ProviderInstanceEnvironmentValue::String(String::new()),
            ProviderInstanceEnvironmentValue::Secret,
        ),
        value_redacted: None,
        sensitive: has_secret || row.sensitive,
        ..row.clone()
    }
}

pub fn provider_environment_without_names(
    environment: Option<&[ProviderInstanceEnvironmentVariable]>,
    names: &BTreeSet<String>,
) -> Vec<ProviderInstanceEnvironmentVariable> {
    environment
        .unwrap_or_default()
        .iter()
        .filter(|variable| !names.contains(&variable.name))
        .cloned()
        .collect()
}

pub fn next_provider_environment_with_field_value(
    environment: Option<&[ProviderInstanceEnvironmentVariable]>,
    field_name: &str,
    value: &str,
) -> Vec<ProviderInstanceEnvironmentVariable> {
    let trimmed = value.trim();
    let mut next = Vec::new();
    let mut found = false;
    for variable in environment.unwrap_or_default() {
        if variable.name != field_name {
            next.push(variable.clone());
            continue;
        }
        found = true;
        if !trimmed.is_empty() {
            next.push(ProviderInstanceEnvironmentVariable {
                name: variable.name.clone(),
                value: ProviderInstanceEnvironmentValue::String(trimmed.to_owned()),
                sensitive: true,
                value_redacted: None,
            });
        }
    }
    if !found && !trimmed.is_empty() {
        next.push(ProviderInstanceEnvironmentVariable {
            name: field_name.to_owned(),
            value: ProviderInstanceEnvironmentValue::String(trimmed.to_owned()),
            sensitive: true,
            value_redacted: None,
        });
    }
    next
}

pub fn next_provider_environment_with_field_secret(
    environment: Option<&[ProviderInstanceEnvironmentVariable]>,
    field_name: &str,
    secret: Option<SecretReference>,
) -> Vec<ProviderInstanceEnvironmentVariable> {
    let others =
        provider_environment_without_names(environment, &BTreeSet::from([field_name.to_owned()]));
    match secret {
        None => others,
        Some(secret) => {
            let mut next = others;
            next.push(ProviderInstanceEnvironmentVariable {
                name: field_name.to_owned(),
                value: ProviderInstanceEnvironmentValue::Secret(secret),
                sensitive: true,
                value_redacted: None,
            });
            next
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EnvironmentVariableIssue {
    Name,
    Duplicate,
    Field,
    Managed,
    Changed,
}

impl EnvironmentVariableIssue {
    pub fn message(&self, managed_reason: Option<&str>) -> String {
        match self {
            Self::Name => {
                "Use letters, numbers, and underscores for the name, and don't start with a number."
                    .to_owned()
            }
            Self::Duplicate => "This provider already has a variable with that name.".to_owned(),
            Self::Field => "This variable has its own field under Setup. Set it there.".to_owned(),
            Self::Changed => "This variable was removed on another device.".to_owned(),
            Self::Managed => managed_reason
                .unwrap_or("Your organization manages this variable.")
                .to_owned(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EnvironmentVariableEdit {
    pub name: String,
    pub sensitive: bool,
    /// `None` 保留已保存值（对脱敏 secret 客户端看不到原值）。
    pub value: Option<ProviderInstanceEnvironmentValue>,
}

/// 应用单个变量表单；`original` 为 `None` 表示新增。
pub fn edit_provider_environment_variable(
    environment: &[ProviderInstanceEnvironmentVariable],
    original: Option<&ProviderInstanceEnvironmentVariable>,
    edit: &EnvironmentVariableEdit,
    field_names: &BTreeSet<String>,
    managed_names: Option<&BTreeSet<String>>,
) -> Result<Vec<ProviderInstanceEnvironmentVariable>, EnvironmentVariableIssue> {
    let mut counter = 0;
    let rows = to_environment_draft_rows(environment, &[], &mut counter);
    let index = match original {
        None => rows.len(),
        Some(original) => rows
            .iter()
            .position(|row| row.name == original.name)
            .ok_or(EnvironmentVariableIssue::Changed)?,
    };
    let current = rows
        .get(index)
        .cloned()
        .unwrap_or_else(|| make_environment_draft_row(&mut counter));
    let keeps_stored_secret = edit.value.is_none() && current.value_redacted == Some(true);
    let name = if keeps_stored_secret {
        current.name.clone()
    } else {
        edit.name.trim().to_owned()
    };
    if !validate_environment_variable_name(&name) {
        return Err(EnvironmentVariableIssue::Name);
    }
    if managed_names.is_some_and(|names| names.contains(&name)) {
        return Err(EnvironmentVariableIssue::Managed);
    }
    if field_names.contains(&name) {
        return Err(EnvironmentVariableIssue::Field);
    }
    if rows
        .iter()
        .enumerate()
        .any(|(at, row)| at != index && row.name == name)
    {
        return Err(EnvironmentVariableIssue::Duplicate);
    }
    let next_row = if keeps_stored_secret {
        current
    } else {
        match edit.value.as_ref() {
            Some(ProviderInstanceEnvironmentValue::Secret(secret)) => {
                let renamed = ProviderEnvironmentDraftRow { name, ..current };
                set_environment_row_secret(&renamed, Some(secret.clone()))
            }
            Some(ProviderInstanceEnvironmentValue::String(value)) => {
                let renamed = ProviderEnvironmentDraftRow {
                    name,
                    sensitive: edit.sensitive,
                    ..current
                };
                patch_environment_row_value(
                    &renamed,
                    ProviderInstanceEnvironmentValue::String(value.clone()),
                )
            }
            None => ProviderEnvironmentDraftRow {
                name,
                sensitive: edit.sensitive,
                ..current
            },
        }
    };
    let mut next_rows = rows;
    if index == next_rows.len() {
        next_rows.push(next_row);
    } else {
        next_rows[index] = next_row;
    }
    publish_environment_rows(&next_rows).ok_or(EnvironmentVariableIssue::Name)
}

pub fn config_field_locked(locks: Option<&ManagedInstanceLocks>, key: &str) -> bool {
    locks.is_some_and(|locks| locks.locks_config_key(key))
}

pub fn environment_variable_locked(locks: Option<&ManagedInstanceLocks>, name: &str) -> bool {
    locks.is_some_and(|locks| locks.locks_environment_name(name))
}

pub fn whole_environment_locked(locks: Option<&ManagedInstanceLocks>) -> bool {
    locks.is_some_and(|locks| locks.whole_environment)
}

#[cfg(test)]
mod tests {
    use super::*;
    use t3_contracts::provider::ProviderInstanceEnvironmentValue::String as Plain;
    use t3_contracts::provider::ProviderInstanceEnvironmentVariable as Var;

    fn var(name: &str, value: &str) -> Var {
        Var {
            name: name.into(),
            value: Plain(value.into()),
            sensitive: false,
            value_redacted: None,
        }
    }

    fn secret_var(name: &str) -> Var {
        Var {
            name: name.into(),
            value: ProviderInstanceEnvironmentValue::Secret(SecretReference::new(
                "vault", "op://k",
            )),
            sensitive: true,
            value_redacted: Some(true),
        }
    }

    #[test]
    fn validates_environment_variable_names() {
        assert_eq!(
            provider_environment_variable_name(" OPENAI_KEY "),
            Some("OPENAI_KEY".into())
        );
        assert!(validate_environment_variable_name("_private1"));
        assert!(!validate_environment_variable_name("1ABC"));
        assert!(!validate_environment_variable_name("HAS-DASH"));
        assert!(!validate_environment_variable_name(""));
        assert!(!validate_environment_variable_name(&"A".repeat(129)));
    }

    #[test]
    fn seeds_and_reconciles_environment_draft_preserving_unacknowledged_rows() {
        let mut next_saved = 0;
        let mut draft = seed_environment_draft(&[var("A", "1"), var("B", "2")], &mut next_saved);
        assert_eq!(draft.rows.len(), 2);
        assert_eq!(draft.rows[0].id, "saved-env-0");
        assert_eq!(draft.rows[1].id, "saved-env-1");

        // 新增未确认行，服务端 echo 旧值不应丢行。
        let mut added = draft.clone();
        added.rows.push(ProviderEnvironmentDraftRow {
            id: "provider-env-10".into(),
            name: "NEW".into(),
            value: Plain("x".into()),
            sensitive: true,
            value_redacted: None,
        });
        let mut next_saved = 2;
        let reconciled =
            reconcile_environment_draft(&added, &[var("A", "1"), var("B", "2")], &mut next_saved);
        assert!(reconciled.rows.iter().any(|row| row.name == "NEW"));
        // 未变化时原样返回。
        let unchanged =
            reconcile_environment_draft(&reconciled, &reconciled.seen.clone(), &mut next_saved);
        assert_eq!(unchanged, reconciled);

        // 服务端新增变量时按 name 复用已有 id。
        let updated = reconcile_environment_draft(
            &draft,
            &[var("A", "1"), var("B", "2"), var("C", "3")],
            &mut next_saved,
        );
        assert_eq!(updated.rows[0].id, "saved-env-0");
        assert_eq!(updated.rows[2].name, "C");
        assert_eq!(updated.rows[2].id, "saved-env-2");

        // 自己发布的 echo 不重建行（保留 id）。
        let published = updated.rows.clone();
        let published_vars = publish_environment_rows(&published).unwrap();
        record_environment_published(&mut draft, published_vars.clone());
        let echo = reconcile_environment_draft(&draft, &published_vars, &mut next_saved);
        assert_eq!(echo.rows, draft.rows);
    }

    #[test]
    fn publish_skips_blank_rows_and_blocks_invalid_nonblank_rows() {
        let rows = vec![
            ProviderEnvironmentDraftRow {
                id: "provider-env-1".into(),
                name: "".into(),
                value: Plain("".into()),
                sensitive: true,
                value_redacted: None,
            },
            ProviderEnvironmentDraftRow {
                id: "saved-env-1".into(),
                name: "KEY".into(),
                value: Plain("value".into()),
                sensitive: false,
                value_redacted: None,
            },
        ];
        let published = publish_environment_rows(&rows).unwrap();
        assert_eq!(published, vec![var("KEY", "value")]);

        let mut invalid = rows.clone();
        invalid[1].name = "1BAD".into();
        assert!(publish_environment_rows(&invalid).is_none());

        let mut bare_invalid = rows.clone();
        bare_invalid.push(ProviderEnvironmentDraftRow {
            id: "provider-env-2".into(),
            name: "9".into(),
            value: Plain("".into()),
            sensitive: true,
            value_redacted: None,
        });
        assert!(publish_environment_rows(&bare_invalid).is_none());
    }

    #[test]
    fn publish_handles_redacted_saved_secret_missing_name() {
        let row = ProviderEnvironmentDraftRow {
            id: "saved-env-1".into(),
            name: " ".into(),
            value: Plain(String::new()),
            sensitive: true,
            value_redacted: Some(true),
        };
        assert!(environment_row_blocks_publish(&row));
        assert!(publish_environment_rows(&[row]).is_none());

        let blank_redacted = ProviderEnvironmentDraftRow {
            value_redacted: Some(false),
            ..ProviderEnvironmentDraftRow {
                id: "provider-env-1".into(),
                name: "".into(),
                value: Plain(String::new()),
                sensitive: true,
                value_redacted: None,
            }
        };
        assert!(!environment_row_blocks_publish(&blank_redacted));
    }

    #[test]
    fn patch_value_clears_redacted_and_secret_helper_round_trips() {
        let row = ProviderEnvironmentDraftRow {
            id: "saved-env-1".into(),
            name: "TOKEN".into(),
            value: Plain("".into()),
            sensitive: true,
            value_redacted: Some(true),
        };
        let patched = patch_environment_row_value(&row, Plain("new".into()));
        assert_eq!(patched.value, Plain("new".into()));
        assert_eq!(patched.value_redacted, Some(false));

        let with_secret =
            set_environment_row_secret(&row, Some(SecretReference::new("vault", "op://k")));
        assert_eq!(
            with_secret.value,
            ProviderInstanceEnvironmentValue::Secret(SecretReference::new("vault", "op://k"))
        );
        assert!(with_secret.sensitive);
        assert_eq!(with_secret.value_redacted, None);

        let cleared = set_environment_row_secret(&row, None);
        assert_eq!(cleared.value, Plain(String::new()));
    }

    #[test]
    fn edits_single_variable_with_validation_and_duplicate_detection() {
        let environment = vec![var("A", "1"), secret_var("SECRET")];
        let fields = BTreeSet::from(["FIELD".to_string()]);
        let managed = BTreeSet::from(["LOCKED".to_string()]);

        let added = edit_provider_environment_variable(
            &environment,
            None,
            &EnvironmentVariableEdit {
                name: " NEW ".into(),
                sensitive: false,
                value: Some(Plain("v".into())),
            },
            &fields,
            Some(&managed),
        )
        .unwrap();
        assert_eq!(added.last().unwrap().name, "NEW");
        assert_eq!(added.len(), 3);

        let duplicate = edit_provider_environment_variable(
            &environment,
            None,
            &EnvironmentVariableEdit {
                name: "A".into(),
                sensitive: false,
                value: Some(Plain("v".into())),
            },
            &fields,
            Some(&managed),
        );
        assert_eq!(duplicate, Err(EnvironmentVariableIssue::Duplicate));

        let managed_issue = edit_provider_environment_variable(
            &environment,
            None,
            &EnvironmentVariableEdit {
                name: "LOCKED".into(),
                sensitive: false,
                value: Some(Plain("v".into())),
            },
            &fields,
            Some(&managed),
        );
        assert_eq!(managed_issue, Err(EnvironmentVariableIssue::Managed));

        let field_issue = edit_provider_environment_variable(
            &environment,
            None,
            &EnvironmentVariableEdit {
                name: "FIELD".into(),
                sensitive: false,
                value: Some(Plain("v".into())),
            },
            &fields,
            Some(&managed),
        );
        assert_eq!(field_issue, Err(EnvironmentVariableIssue::Field));

        // 已保存 secret 保持原名与锁定；value None 不改值。
        let kept = edit_provider_environment_variable(
            &environment,
            Some(&environment[1]),
            &EnvironmentVariableEdit {
                name: "OTHER".into(),
                sensitive: false,
                value: None,
            },
            &fields,
            None,
        )
        .unwrap();
        assert_eq!(kept[1].name, "SECRET");
        assert!(matches!(
            kept[1].value,
            ProviderInstanceEnvironmentValue::Secret(_)
        ));

        let renamed = edit_provider_environment_variable(
            &environment,
            Some(&environment[0]),
            &EnvironmentVariableEdit {
                name: "RENAMED".into(),
                sensitive: false,
                value: None,
            },
            &fields,
            None,
        )
        .unwrap();
        assert_eq!(renamed[0].name, "RENAMED");
        assert_eq!(renamed[0].value, Plain("1".into()));

        assert_eq!(
            edit_provider_environment_variable(
                &environment,
                Some(&var("GONE", "x")),
                &EnvironmentVariableEdit {
                    name: "GONE".into(),
                    sensitive: false,
                    value: None,
                },
                &fields,
                None,
            ),
            Err(EnvironmentVariableIssue::Changed)
        );
    }

    #[test]
    fn merges_field_values_and_secrets_without_duplicates() {
        let environment = vec![var("ANTHROPIC_API_KEY", "old"), var("KEEP", "1")];
        let next = next_provider_environment_with_field_value(
            Some(&environment),
            "ANTHROPIC_API_KEY",
            " new ",
        );
        assert_eq!(
            next,
            vec![
                Var {
                    name: "ANTHROPIC_API_KEY".into(),
                    value: Plain("new".into()),
                    sensitive: true,
                    value_redacted: None,
                },
                var("KEEP", "1"),
            ]
        );

        let removed = next_provider_environment_with_field_value(
            Some(&environment),
            "ANTHROPIC_API_KEY",
            "  ",
        );
        assert_eq!(removed, vec![var("KEEP", "1")]);

        let added = next_provider_environment_with_field_value(None, "NEW_KEY", "v");
        assert_eq!(added.len(), 1);
        assert_eq!(added[0].name, "NEW_KEY");

        let with_secret = next_provider_environment_with_field_secret(
            Some(&environment),
            "ANTHROPIC_API_KEY",
            Some(SecretReference::new("vault", "op://key")),
        );
        assert_eq!(with_secret.len(), 2);
        assert_eq!(with_secret[1].name, "ANTHROPIC_API_KEY");
        assert!(matches!(
            with_secret[1].value,
            ProviderInstanceEnvironmentValue::Secret(_)
        ));

        let cleared = next_provider_environment_with_field_secret(
            Some(&environment),
            "ANTHROPIC_API_KEY",
            None,
        );
        assert_eq!(cleared, vec![var("KEEP", "1")]);

        let without = provider_environment_without_names(
            Some(&environment),
            &BTreeSet::from(["KEEP".to_string()]),
        );
        assert_eq!(without.len(), 1);
        assert_eq!(without[0].name, "ANTHROPIC_API_KEY");
    }
}
