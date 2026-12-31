//! 命令层：幂等 `commandId` 与 `orchestration.dispatchCommand` 封装。
//!
//! 对齐 `client-runtime/operations/commands.ts`：
//! - 每个逻辑写操作固定一个 `commandId`，server 按 receipt 去重；
//! - 重连只恢复订阅，不自动重放 mutation；只有显式重试才复用同一个 `commandId`。

use serde_json::{Value, json};

pub const DISPATCH_COMMAND: &str = "orchestration.dispatchCommand";
/// 更新 server settings / provider instance（对齐 t3code `WS_METHODS.serverUpdateSettings`）。
pub const UPDATE_SETTINGS: &str = "server.updateSettings";
/// 刷新 provider 状态 / 模型 / 凭据（对齐 t3code `server.refreshProviders`）。
pub const REFRESH_PROVIDERS: &str = "server.refreshProviders";
pub const PROVIDER_AUTH_SUBSCRIBE: &str = "provider.auth.subscribe";
pub const START_PROVIDER_AUTH: &str = "provider.auth.start";
pub const LOGOUT_PROVIDER_AUTH: &str = "provider.auth.logout";
pub const CANCEL_PROVIDER_AUTH: &str = "provider.auth.cancel";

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
    json!({
        "type": "message.dispatch",
        "commandId": command_id,
        "threadId": thread_id,
        "messageId": message_id,
        "text": text,
        "createdBy": "user",
        "creationSource": "web",
        "attachments": [],
        "dispatchMode": { "type": "start_immediately" },
    })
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
}
