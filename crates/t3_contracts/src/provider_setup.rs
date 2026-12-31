//! 对齐 t3code `packages/contracts/src/providerSetup.ts` 的 `ProviderAuthState`、
//! `ProviderAuthInteraction`、`ProviderInstallState` 与 `ServerProvider.setup`。

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerProviderSetup {
    #[serde(default)]
    pub can_authenticate: bool,
    #[serde(default)]
    pub can_install: bool,
    #[serde(default)]
    pub documentation_url: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderAuthMethod {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(rename = "type", default)]
    pub method_type: Option<String>,
    #[serde(default)]
    pub account_email: Option<String>,
    #[serde(default)]
    pub can_remove: Option<bool>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderAuthCredentialsField {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub secret: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum ProviderAuthInteraction {
    Browser {
        #[serde(default)]
        id: String,
        #[serde(default)]
        url: String,
        #[serde(default)]
        requires_consent: bool,
        #[serde(default)]
        accepts_callback: Option<bool>,
        #[serde(default)]
        callback_kind: Option<String>,
    },
    DeviceCode {
        #[serde(default)]
        id: String,
        #[serde(default)]
        url: String,
        #[serde(default)]
        user_code: String,
    },
    Terminal {
        #[serde(default)]
        id: String,
        #[serde(default)]
        output: String,
        #[serde(default)]
        output_offset: Option<u64>,
    },
    Credentials {
        #[serde(default)]
        id: String,
        #[serde(default)]
        fields: Vec<ProviderAuthCredentialsField>,
    },
    PlaintextStorage {
        #[serde(default)]
        id: String,
    },
}

impl ProviderAuthInteraction {
    pub fn id(&self) -> &str {
        match self {
            Self::Browser { id, .. }
            | Self::DeviceCode { id, .. }
            | Self::Terminal { id, .. }
            | Self::Credentials { id, .. }
            | Self::PlaintextStorage { id } => id,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderAuthState {
    #[serde(default)]
    pub instance_id: String,
    #[serde(default)]
    pub phase: String,
    pub flow_id: Option<String>,
    pub authorization_url: Option<String>,
    pub expires_at: Option<String>,
    pub message: Option<String>,
    #[serde(default)]
    pub methods: Vec<ProviderAuthMethod>,
    pub interaction: Option<ProviderAuthInteraction>,
    pub credential_owner: Option<String>,
}

impl ProviderAuthState {
    pub fn is_active(&self) -> bool {
        matches!(self.phase.as_str(), "starting" | "waiting" | "verifying")
    }

    pub fn is_succeeded(&self) -> bool {
        self.phase == "succeeded"
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ProviderAuthBrowserAction {
    Accept,
    Decline,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderTerminalSize {
    pub cols: u16,
    pub rows: u16,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum ProviderAuthResponse {
    Browser {
        action: ProviderAuthBrowserAction,
    },
    Terminal {
        data: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        binary: Option<bool>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        size: Option<ProviderTerminalSize>,
    },
    Credentials {
        values: BTreeMap<String, String>,
    },
    PlaintextStorage {
        allow: bool,
    },
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderSetupInput {
    pub instance_id: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderAuthStartInput {
    pub instance_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub method_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub return_url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub callback_mode: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderAuthCancelInput {
    pub instance_id: String,
    pub flow_id: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderAuthCompleteInput {
    pub instance_id: String,
    pub flow_id: String,
    pub callback_url: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderAuthRespondInput {
    pub instance_id: String,
    pub flow_id: String,
    pub interaction_id: String,
    pub response: ProviderAuthResponse,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderAuthRemoveMethodInput {
    pub instance_id: String,
    pub method_id: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderInstallCancelInput {
    pub instance_id: String,
    pub operation_id: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderInstallRemoveInput {
    pub instance_id: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderInstallState {
    #[serde(default)]
    pub driver: String,
    #[serde(default)]
    pub operation_id: Option<String>,
    #[serde(default)]
    pub phase: String,
    #[serde(default)]
    pub downloaded_bytes: u64,
    #[serde(default)]
    pub total_bytes: Option<u64>,
    #[serde(default)]
    pub version: Option<String>,
    #[serde(default)]
    pub installed_version: Option<String>,
    #[serde(default)]
    pub executable_path: Option<String>,
    #[serde(default)]
    pub source: Option<String>,
    #[serde(default)]
    pub can_remove: bool,
    #[serde(default)]
    pub message: Option<String>,
}

impl Default for ProviderInstallState {
    fn default() -> Self {
        Self {
            driver: String::new(),
            operation_id: None,
            phase: "idle".into(),
            downloaded_bytes: 0,
            total_bytes: None,
            version: None,
            installed_version: None,
            executable_path: None,
            source: None,
            can_remove: false,
            message: None,
        }
    }
}

impl ProviderInstallState {
    pub fn is_active(&self) -> bool {
        matches!(
            self.phase.as_str(),
            "downloading" | "extracting" | "verifying"
        )
    }

    pub fn progress_percent(&self) -> Option<u8> {
        let total = self.total_bytes?;
        if total == 0 {
            return None;
        }
        let ratio = (self.downloaded_bytes as f64 / total as f64).clamp(0.0, 1.0);
        Some((ratio * 100.0).round() as u8)
    }
}

/// 对齐 `ProviderSetupError`：安全展示文案，不含 OAuth code/URL 或 token。
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderSetupError {
    #[serde(default)]
    pub instance_id: String,
    #[serde(default)]
    pub operation: String,
    #[serde(default)]
    pub detail: String,
}

impl ProviderSetupError {
    pub fn message(&self) -> String {
        self.detail.clone()
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChatGptReconnectProfile {
    pub client_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subject: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub email: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub redirect_uri: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub connection_label: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sharing_enabled: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id_token_hint: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChatGptReconnectProfileInput {
    pub instance_id: String,
    pub method_id: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChatGptImportProfileInput {
    pub instance_id: String,
    pub profile: Value,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChatGptHandoffInput {
    pub instance_id: String,
    pub environment_id: String,
    pub attempt_id: String,
    pub return_url: String,
    #[serde(default)]
    pub profile: Option<ChatGptReconnectProfile>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_auth_state_and_typed_interactions() {
        let state: ProviderAuthState = serde_json::from_value(serde_json::json!({
            "instanceId": "codex",
            "phase": "waiting",
            "flowId": "flow-1",
            "authorizationUrl": "https://example.test/auth",
            "expiresAt": null,
            "message": null,
            "methods": [
                {
                    "id": "chatgpt",
                    "name": "ChatGPT",
                    "description": null,
                    "type": "browser",
                    "accountEmail": "user@example.com",
                    "canRemove": true
                }
            ],
            "interaction": {
                "type": "browser",
                "id": "i1",
                "url": "https://example.test/auth",
                "requiresConsent": true,
                "acceptsCallback": true,
                "callbackKind": "url"
            },
            "credentialOwner": "provider"
        }))
        .unwrap();
        assert_eq!(state.instance_id, "codex");
        assert!(state.is_active());
        assert_eq!(state.flow_id.as_deref(), Some("flow-1"));
        assert_eq!(state.methods[0].id, "chatgpt");
        assert_eq!(state.methods[0].can_remove, Some(true));
        assert_eq!(state.credential_owner.as_deref(), Some("provider"));
        let interaction = state.interaction.as_ref().unwrap();
        assert_eq!(interaction.id(), "i1");
        assert!(matches!(
            interaction,
            ProviderAuthInteraction::Browser {
                requires_consent: true,
                callback_kind: Some(kind),
                ..
            } if kind == "url"
        ));
    }

    #[test]
    fn parses_all_interaction_variants() {
        let cases = [
            serde_json::json!({ "type": "deviceCode", "id": "i", "url": "https://x.test", "userCode": "ABCD-1234" }),
            serde_json::json!({ "type": "terminal", "id": "i", "output": "prompt", "outputOffset": 12 }),
            serde_json::json!({
                "type": "credentials",
                "id": "i",
                "fields": [{ "name": "apiKey", "label": "API key", "secret": true }]
            }),
            serde_json::json!({ "type": "plaintextStorage", "id": "i" }),
        ];
        let parsed: Vec<ProviderAuthInteraction> = cases
            .into_iter()
            .map(|value| serde_json::from_value(value).unwrap())
            .collect();
        assert_eq!(parsed.len(), 4);
        assert!(matches!(
            parsed[1],
            ProviderAuthInteraction::Terminal {
                output_offset: Some(12),
                ..
            }
        ));
        assert!(matches!(
            &parsed[2],
            ProviderAuthInteraction::Credentials { fields, .. } if fields[0].secret
        ));
    }

    #[test]
    fn auth_response_and_inputs_round_trip() {
        let response = ProviderAuthResponse::Credentials {
            values: BTreeMap::from([("apiKey".to_string(), "sk-test".to_string())]),
        };
        let wire = serde_json::to_value(&response).unwrap();
        assert_eq!(wire["type"], "credentials");
        assert_eq!(wire["values"]["apiKey"], "sk-test");

        let browser = serde_json::to_value(ProviderAuthResponse::Browser {
            action: ProviderAuthBrowserAction::Accept,
        })
        .unwrap();
        assert_eq!(browser["type"], "browser");
        assert_eq!(browser["action"], "accept");

        let input = ProviderAuthRespondInput {
            instance_id: "codex".into(),
            flow_id: "flow".into(),
            interaction_id: "i1".into(),
            response,
        };
        let wire = serde_json::to_value(&input).unwrap();
        assert_eq!(wire["instanceId"], "codex");
        assert_eq!(wire["interactionId"], "i1");
        assert_eq!(wire["response"]["type"], "credentials");

        let complete = ProviderAuthCompleteInput {
            instance_id: "codex".into(),
            flow_id: "flow".into(),
            callback_url: "http://127.0.0.1:1455/auth/callback?code=x".into(),
        };
        let wire = serde_json::to_value(&complete).unwrap();
        assert_eq!(
            wire["callbackUrl"],
            "http://127.0.0.1:1455/auth/callback?code=x"
        );

        let remove = ProviderAuthRemoveMethodInput {
            instance_id: "codex".into(),
            method_id: "chatgpt".into(),
        };
        assert_eq!(serde_json::to_value(remove).unwrap()["methodId"], "chatgpt");
    }

    #[test]
    fn parses_install_state_and_computes_progress() {
        let state: ProviderInstallState = serde_json::from_value(serde_json::json!({
            "driver": "codex",
            "operationId": "op-1",
            "phase": "downloading",
            "downloadedBytes": 512,
            "totalBytes": 1024,
            "version": "0.60.0",
            "installedVersion": null,
            "canRemove": false,
            "message": null
        }))
        .unwrap();
        assert!(state.is_active());
        assert_eq!(state.progress_percent(), Some(50));
        assert_eq!(state.operation_id.as_deref(), Some("op-1"));

        let idle: ProviderInstallState = serde_json::from_value(serde_json::json!({
            "driver": "codex",
            "operationId": null,
            "phase": "failed",
            "downloadedBytes": 0,
            "totalBytes": null,
            "version": null,
            "installedVersion": null,
            "canRemove": true,
            "message": "download failed"
        }))
        .unwrap();
        assert!(!idle.is_active());
        assert_eq!(idle.progress_percent(), None);
        assert!(idle.can_remove);
    }

    #[test]
    fn parses_server_provider_setup() {
        let setup: ServerProviderSetup = serde_json::from_value(serde_json::json!({
            "canAuthenticate": true,
            "canInstall": false,
            "documentationUrl": "https://example.test/docs"
        }))
        .unwrap();
        assert!(setup.can_authenticate);
        assert!(!setup.can_install);
        assert_eq!(
            setup.documentation_url.as_deref(),
            Some("https://example.test/docs")
        );
    }
}
