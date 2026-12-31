//! 对齐 t3code `packages/contracts/src/secretReference.ts` 的 `SecretReference`。
//!
//! 引用由外部 secret provider 持有，凭据本身不落在 settings / provider instance 中。

use std::fmt;

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SecretReference {
    pub provider: String,
    pub reference: String,
}

impl SecretReference {
    pub fn new(provider: impl Into<String>, reference: impl Into<String>) -> Self {
        Self {
            provider: provider.into(),
            reference: reference.into(),
        }
    }

    /// 对齐契约校验：secret provider slug（`^[a-zA-Z0-9][a-zA-Z0-9_-]*$`，<=64）
    /// 与 reference path（非空、<=1024、不含换行）。
    pub fn validate(&self) -> Result<(), String> {
        let provider = self.provider.trim();
        let reference = self.reference.trim();
        if provider.is_empty() || provider.chars().count() > 64 {
            return Err("Enter a secret provider name of 64 characters or fewer.".into());
        }
        let mut chars = provider.chars();
        let Some(first) = chars.next() else {
            return Err("Enter a secret provider name.".into());
        };
        if !first.is_ascii_alphanumeric()
            || !chars.all(|ch| ch.is_ascii_alphanumeric() || ch == '_' || ch == '-')
        {
            return Err(
                "Start the secret provider with a letter or digit, then use letters, digits, '_' or '-'."
                    .into(),
            );
        }
        if reference.is_empty() || reference.chars().count() > 1024 {
            return Err("Enter a secret reference of 1024 characters or fewer.".into());
        }
        if reference.contains(['\r', '\n']) {
            return Err("Secret references cannot contain line breaks.".into());
        }
        Ok(())
    }
}

impl fmt::Display for SecretReference {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}", self.provider, self.reference)
    }
}

/// `SettingsSecretValue = string | SecretReference`。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum SettingsSecretValue {
    String(String),
    Secret(SecretReference),
}

impl Default for SettingsSecretValue {
    fn default() -> Self {
        Self::String(String::new())
    }
}

impl SettingsSecretValue {
    pub fn as_plain(&self) -> Option<&str> {
        match self {
            Self::String(value) => Some(value),
            Self::Secret(_) => None,
        }
    }

    pub fn as_secret(&self) -> Option<&SecretReference> {
        match self {
            Self::Secret(secret) => Some(secret),
            Self::String(_) => None,
        }
    }

    pub fn is_empty(&self) -> bool {
        matches!(self, Self::String(value) if value.is_empty())
    }
}

/// 对齐 `SecretSourceCheckResult`：只返回是否可解析或失败详情（不含 secret 值）。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "_tag")]
pub enum SecretSourceCheckResult {
    Resolved {},
    Failed { detail: String },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn secret_reference_round_trips_and_validates() {
        let reference = SecretReference::new("1Password", "op://vault/item/key");
        assert_eq!(reference.validate(), Ok(()));
        let wire = serde_json::to_value(&reference).unwrap();
        assert_eq!(wire["provider"], "1Password");
        assert_eq!(wire["reference"], "op://vault/item/key");
        let decoded: SecretReference = serde_json::from_value(wire).unwrap();
        assert_eq!(decoded, reference);

        assert!(SecretReference::new("", "x").validate().is_err());
        assert!(SecretReference::new("-bad", "x").validate().is_err());
        assert!(
            SecretReference::new("vault", "line\nbreak")
                .validate()
                .is_err()
        );
        assert!(
            SecretReference::new("vault", "x".repeat(1025))
                .validate()
                .is_err()
        );
    }
}
