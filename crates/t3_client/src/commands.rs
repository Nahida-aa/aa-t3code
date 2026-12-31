//! 命令层：幂等 `commandId` 与 `orchestration.dispatchCommand` 封装。
//!
//! 对齐 `client-runtime/operations/commands.ts`：
//! - 每个逻辑写操作固定一个 `commandId`，server 按 receipt 去重；
//! - 重连只恢复订阅，不自动重放 mutation；只有显式重试才复用同一个 `commandId`。

use serde::Serialize;
use serde_json::{Value, json};

use t3_contracts::provider::{ProviderInstanceMutation, ServerProviderUpdateInput};
use t3_contracts::provider_setup::{
    ChatGptHandoffInput, ChatGptImportProfileInput, ChatGptReconnectProfileInput,
    ProviderAuthCancelInput, ProviderAuthCompleteInput, ProviderAuthRemoveMethodInput,
    ProviderAuthRespondInput, ProviderAuthStartInput, ProviderInstallCancelInput,
    ProviderSetupInput,
};
use t3_contracts::secret_reference::SecretReference;
use t3_contracts::server_settings::ServerSettingsPatch;

pub const DISPATCH_COMMAND: &str = "orchestration.dispatchCommand";
/// 更新 server settings / provider instance（对齐 t3code `WS_METHODS.serverUpdateSettings`）。
pub const UPDATE_SETTINGS: &str = "server.updateSettings";
/// 刷新 provider 状态 / 模型 / 凭据（对齐 t3code `server.refreshProviders`）。
pub const REFRESH_PROVIDERS: &str = "server.refreshProviders";
pub const PROVIDER_AUTH_SUBSCRIBE: &str = "provider.auth.subscribe";
pub const START_PROVIDER_AUTH: &str = "provider.auth.start";
pub const LOGOUT_PROVIDER_AUTH: &str = "provider.auth.logout";
pub const CANCEL_PROVIDER_AUTH: &str = "provider.auth.cancel";
pub const PROVIDER_AUTH_RESPOND: &str = "provider.auth.respond";
pub const PROVIDER_AUTH_COMPLETE: &str = "provider.auth.complete";
pub const PROVIDER_AUTH_REMOVE_METHOD: &str = "provider.auth.removeMethod";
pub const PROVIDER_INSTALL_SUBSCRIBE: &str = "provider.install.subscribe";
pub const PROVIDER_INSTALL_START: &str = "provider.install.start";
pub const PROVIDER_INSTALL_CANCEL: &str = "provider.install.cancel";
pub const PROVIDER_INSTALL_REMOVE: &str = "provider.install.remove";
pub const SERVER_UPDATE_PROVIDER: &str = "server.updateProvider";
pub const SERVER_CHECK_SECRET_SOURCE: &str = "server.checkSecretSource";
pub const PROVIDER_CHATGPT_RECONNECT_PROFILE: &str = "provider.chatgpt.reconnect-profile";
pub const PROVIDER_CHATGPT_IMPORT_PROFILE: &str = "provider.chatgpt.import-profile";
pub const PROVIDER_CHATGPT_HANDOFF_SUBSCRIBE: &str = "provider.chatgpt.handoff.subscribe";
pub const SERVER_SEARCH_ACP_REGISTRY: &str = "server.searchAcpRegistry";
pub const SERVER_PREPARE_ACP_REGISTRY_AGENT: &str = "server.prepareAcpRegistryAgent";
pub const SERVER_UNINSTALL_ACP_REGISTRY_MANAGED_BINARY: &str =
    "server.uninstallAcpRegistryManagedBinary";
pub const SERVER_ACCEPT_ACP_REGISTRY_URL_AUTH: &str = "server.acceptAcpRegistryUrlAuth";
pub const SERVER_LIST_ACP_REGISTRY_SESSIONS: &str = "server.listAcpRegistrySessions";
pub const SERVER_IMPORT_ACP_REGISTRY_SESSION: &str = "server.importAcpRegistrySession";
pub const SERVER_DELETE_ACP_REGISTRY_SESSION: &str = "server.deleteAcpRegistrySession";
pub const SERVER_LIST_ACP_REGISTRY_PROVIDERS: &str = "server.listAcpRegistryProviders";
pub const SERVER_SET_ACP_REGISTRY_PROVIDER: &str = "server.setAcpRegistryProvider";
pub const SERVER_DISABLE_ACP_REGISTRY_PROVIDER: &str = "server.disableAcpRegistryProvider";
pub const SERVER_LOGOUT_ACP_REGISTRY: &str = "server.logoutAcpRegistry";

fn to_payload<T: Serialize>(value: &T) -> Value {
    serde_json::to_value(value).expect("serialize RPC payload")
}

/// `server.updateSettings` 载荷；`mutation` 用于单实例创建/更新/移除，避免整 map 覆盖。
pub fn update_settings_payload(
    patch: &ServerSettingsPatch,
    mutation: Option<&ProviderInstanceMutation>,
) -> Value {
    let mut payload = serde_json::Map::new();
    payload.insert("patch".into(), to_payload(patch));
    if let Some(mutation) = mutation {
        payload.insert("providerInstanceMutation".into(), to_payload(mutation));
    }
    Value::Object(payload)
}

pub fn provider_setup_payload(instance_id: &str) -> Value {
    to_payload(&ProviderSetupInput {
        instance_id: instance_id.to_owned(),
    })
}

pub fn provider_update_payload(input: &ServerProviderUpdateInput) -> Value {
    to_payload(input)
}

pub fn provider_auth_start_payload(input: &ProviderAuthStartInput) -> Value {
    to_payload(input)
}

pub fn provider_auth_respond_payload(input: &ProviderAuthRespondInput) -> Value {
    to_payload(input)
}

pub fn provider_auth_complete_payload(input: &ProviderAuthCompleteInput) -> Value {
    to_payload(input)
}

pub fn provider_auth_remove_method_payload(input: &ProviderAuthRemoveMethodInput) -> Value {
    to_payload(input)
}

pub fn provider_auth_cancel_payload(input: &ProviderAuthCancelInput) -> Value {
    to_payload(input)
}

pub fn provider_install_cancel_payload(input: &ProviderInstallCancelInput) -> Value {
    to_payload(input)
}

pub fn chatgpt_reconnect_profile_payload(input: &ChatGptReconnectProfileInput) -> Value {
    to_payload(input)
}

pub fn chatgpt_import_profile_payload(input: &ChatGptImportProfileInput) -> Value {
    to_payload(input)
}

pub fn chatgpt_handoff_payload(input: &ChatGptHandoffInput) -> Value {
    to_payload(input)
}

pub fn check_secret_source_payload(source: &SecretReference) -> Value {
    json!({ "source": source })
}

/// 生成一个 UUID v4 风格的 `commandId`（无需额外依赖）。
pub fn new_command_id() -> String {
    let mut bytes = [0u8; 16];
    // 进程级随机种子 + 时间 + 原子计数器：短命进程反复启动时不能撞出同一个
    // commandId（server 的 command receipt 是跨进程持久的，撞 ID 会跨线程冲突）。
    static COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    static SEED: std::sync::OnceLock<u64> = std::sync::OnceLock::new();
    let seed = *SEED.get_or_init(|| {
        use std::collections::hash_map::RandomState;
        use std::hash::{BuildHasher, Hasher};
        let mut h = RandomState::new().build_hasher();
        h.write_u64(std::process::id() as u64);
        h.finish()
    });
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0);
    let seq = COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let mut x = seed ^ nanos ^ seq.wrapping_mul(0x9e37_79b9_7f4a_7c15);
    for b in bytes.iter_mut() {
        // xorshift64*
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        *b = (x.wrapping_mul(0x2545_f491_4f6c_dd1d) >> 56) as u8;
    }
    bytes[6] = (bytes[6] & 0x0f) | 0x40;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    let hex: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
    format!(
        "{}-{}-{}-{}-{}",
        &hex[0..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..32]
    )
}

/// 发送用户消息（`message.dispatch`）的命令 payload。
///
/// `commandId` 用于幂等：传入同一个 ID 重试不会重复创建消息。
pub fn send_user_message(command_id: &str, thread_id: &str, message_id: &str, text: &str) -> Value {
    send_user_message_with_dispatch(command_id, thread_id, message_id, text, "auto")
}

/// 上游 `resolveComposerDispatchMode` 的结果到 `message.dispatch` payload。
///
/// - `auto` / `steer`：由服务端按当前活跃 run 决定 steer 或 restart；
///   `steer` 额外带 `deliveryIntent: "steer"`（对齐上游 `CommandPolicy.resolveDeliveryIntent`）。
/// - `queue`：`queue_after_active`，等待当前轮结束。
pub fn send_user_message_with_dispatch(
    command_id: &str,
    thread_id: &str,
    message_id: &str,
    text: &str,
    mode: &str,
) -> Value {
    let mut payload = json!({
        "type": "message.dispatch",
        "commandId": command_id,
        "threadId": thread_id,
        "messageId": message_id,
        "text": text,
        "createdBy": "user",
        "creationSource": "web",
        "attachments": [],
        "dispatchMode": if mode == "queue" {
            json!({ "type": "queue_after_active" })
        } else {
            json!({ "type": "start_immediately" })
        },
    });
    if mode == "steer" {
        payload["deliveryIntent"] = json!("steer");
    }
    payload
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_ids_are_unique_and_uuid_v4_shaped() {
        let a = new_command_id();
        let b = new_command_id();
        assert_ne!(a, b);
        assert_eq!(a.len(), 36);
        assert_eq!(&a[14..15], "4");
        assert!("89ab".contains(&a[19..20]));
    }

    #[test]
    fn send_user_message_payload_has_idempotency_fields() {
        let payload = send_user_message("cmd-1", "thread-1", "msg-1", "hello");
        assert_eq!(payload["type"], "message.dispatch");
        assert_eq!(payload["commandId"], "cmd-1");
        assert_eq!(payload["threadId"], "thread-1");
        assert_eq!(payload["messageId"], "msg-1");
        assert_eq!(payload["text"], "hello");
        assert_eq!(payload["createdBy"], "user");
        assert_eq!(payload["creationSource"], "web");
        assert_eq!(payload["attachments"], json!([]));
        assert_eq!(payload["dispatchMode"]["type"], "start_immediately");
    }

    #[test]
    fn send_user_message_dispatch_modes_match_upstream_contract() {
        let queued = send_user_message_with_dispatch("cmd-1", "thread-1", "msg-1", "hi", "queue");
        assert_eq!(queued["dispatchMode"]["type"], "queue_after_active");
        assert!(queued.get("deliveryIntent").is_none());

        let steered = send_user_message_with_dispatch("cmd-2", "thread-1", "msg-2", "hi", "steer");
        assert_eq!(steered["dispatchMode"]["type"], "start_immediately");
        assert_eq!(steered["deliveryIntent"], "steer");

        let auto = send_user_message_with_dispatch("cmd-3", "thread-1", "msg-3", "hi", "auto");
        assert_eq!(auto["dispatchMode"]["type"], "start_immediately");
        assert!(auto.get("deliveryIntent").is_none());
    }

    #[test]
    fn update_settings_payload_includes_typed_patch_and_mutation() {
        let patch = ServerSettingsPatch {
            auto_update_providers: Some(true),
            ..Default::default()
        };
        let mutation = ProviderInstanceMutation::Remove {
            instance_id: "work".into(),
        };
        let payload = update_settings_payload(&patch, Some(&mutation));
        assert_eq!(payload["patch"]["autoUpdateProviders"], true);
        assert_eq!(payload["providerInstanceMutation"]["operation"], "remove");
        assert_eq!(payload["providerInstanceMutation"]["instanceId"], "work");
        let without = update_settings_payload(&patch, None);
        assert!(without.get("providerInstanceMutation").is_none());
    }

    #[test]
    fn provider_payloads_match_upstream_shapes() {
        assert_eq!(
            provider_setup_payload("codex"),
            json!({ "instanceId": "codex" })
        );
        let update = provider_update_payload(&ServerProviderUpdateInput {
            provider: "codex".into(),
            target_version: Some("0.60.0".into()),
            instance_id: Some("work".into()),
        });
        assert_eq!(
            update,
            json!({
                "provider": "codex",
                "targetVersion": "0.60.0",
                "instanceId": "work"
            })
        );
        assert_eq!(
            check_secret_source_payload(&SecretReference::new("vault", "op://k")),
            json!({ "source": { "provider": "vault", "reference": "op://k" } })
        );
        let cancel = provider_auth_cancel_payload(&ProviderAuthCancelInput {
            instance_id: "codex".into(),
            flow_id: "flow-1".into(),
        });
        assert_eq!(cancel["flowId"], "flow-1");
        let install_cancel = provider_install_cancel_payload(&ProviderInstallCancelInput {
            instance_id: "codex".into(),
            operation_id: "op-1".into(),
        });
        assert_eq!(install_cancel["operationId"], "op-1");
    }

    #[test]
    fn rpc_method_constants_match_upstream_names() {
        assert_eq!(PROVIDER_AUTH_RESPOND, "provider.auth.respond");
        assert_eq!(PROVIDER_AUTH_COMPLETE, "provider.auth.complete");
        assert_eq!(PROVIDER_AUTH_REMOVE_METHOD, "provider.auth.removeMethod");
        assert_eq!(PROVIDER_INSTALL_SUBSCRIBE, "provider.install.subscribe");
        assert_eq!(PROVIDER_INSTALL_START, "provider.install.start");
        assert_eq!(PROVIDER_INSTALL_CANCEL, "provider.install.cancel");
        assert_eq!(PROVIDER_INSTALL_REMOVE, "provider.install.remove");
        assert_eq!(SERVER_UPDATE_PROVIDER, "server.updateProvider");
        assert_eq!(SERVER_CHECK_SECRET_SOURCE, "server.checkSecretSource");
        assert_eq!(
            PROVIDER_CHATGPT_RECONNECT_PROFILE,
            "provider.chatgpt.reconnect-profile"
        );
        assert_eq!(
            PROVIDER_CHATGPT_IMPORT_PROFILE,
            "provider.chatgpt.import-profile"
        );
        assert_eq!(
            PROVIDER_CHATGPT_HANDOFF_SUBSCRIBE,
            "provider.chatgpt.handoff.subscribe"
        );
        assert_eq!(SERVER_SEARCH_ACP_REGISTRY, "server.searchAcpRegistry");
    }
}
