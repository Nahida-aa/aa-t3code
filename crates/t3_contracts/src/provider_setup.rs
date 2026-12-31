//! 对齐 t3code `packages/contracts/src/providerSetup.ts` 的 `ProviderAuthState`
//! 与 `ServerProvider.setup` 字段，供 Providers 详情页 Account / Setup 组件使用。

use serde::Deserialize;
use serde_json::Value;

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerProviderSetup {
    #[serde(default)]
    pub can_authenticate: bool,
    #[serde(default)]
    pub can_install: bool,
    pub documentation_url: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderAuthMethod {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
    pub description: Option<String>,
    #[serde(rename = "type", default)]
    pub method_type: Option<String>,
    pub account_email: Option<String>,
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
    pub interaction: Option<Value>,
}

impl ProviderAuthState {
    pub fn is_active(&self) -> bool {
        matches!(self.phase.as_str(), "starting" | "waiting" | "verifying")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_auth_state_and_methods() {
        let state: ProviderAuthState = serde_json::from_value(serde_json::json!({
            "instanceId": "codex",
            "phase": "waiting",
            "flowId": "flow-1",
            "authorizationUrl": "https://example.test/auth",
            "expiresAt": null,
            "message": null,
            "methods": [
                { "id": "chatgpt", "name": "ChatGPT", "description": null, "type": "browser" }
            ],
            "interaction": { "type": "browser", "id": "i1", "url": "https://example.test/auth", "requiresConsent": false }
        }))
        .unwrap();
        assert_eq!(state.instance_id, "codex");
        assert!(state.is_active());
        assert_eq!(state.flow_id.as_deref(), Some("flow-1"));
        assert_eq!(state.methods[0].id, "chatgpt");
        assert_eq!(state.methods[0].method_type.as_deref(), Some("browser"));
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
