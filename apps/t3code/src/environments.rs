//! 本地环境目录与客户端设置，对齐 t3code v0.1.18 的持久化结构。
//!
//! - `ConnectionCatalogDocument` 已按上游分层放到
//!   `t3_client::platform::storage_document`（对应 `packages/client-runtime/src/platform/storageDocument.ts`），
//!   `ClientSettings` 放到 `t3_contracts::settings`（对应 `packages/contracts/src/settings.ts`）；
//!   配对流程移到 `t3_client::onboarding`（对应 `packages/client-runtime/src/connection/onboarding.ts`），
//!   这里只负责本机路径与文件读写。
//! - `ClientSettings` 持久化键对齐 `apps/web/src/clientPersistenceStorage.ts` 的
//!   `t3code:client-settings:v1`。
//!
//! 路径：`$AA_T3CODE_STATE`（状态目录）或 `$XDG_CONFIG_HOME/aa-t3code/`（缺省 `~/.config/aa-t3code/`）。
//! headless（`--tree` / `--snap` / `--script`）不读写，保证 proof 可重复。

use std::path::{Path, PathBuf};

use serde::Serialize;
use t3_client::platform::storage_document::ConnectionCatalogDocument;
use t3_contracts::settings::ClientSettings;

/// 对齐 t3code `LoadBalancingSettings` 的 `preferences` 顺序：
/// `Normal` 为默认，点击后依次 `Prefer` → `Less often` → `Manual only`。
pub const LOAD_PREFERENCE_VALUES: [u16; 4] = [50, 100, 25, 0];

fn resolve_state_dir(
    state_dir_env: Option<PathBuf>,
    config_home: Option<PathBuf>,
) -> Option<PathBuf> {
    state_dir_env.or_else(|| config_home.map(|dir| dir.join("aa-t3code")))
}

/// 统一的状态目录：`AA_T3CODE_STATE` 始终按目录解释，不再猜测扩展名。
pub fn state_dir() -> Option<PathBuf> {
    let config_home = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")));
    resolve_state_dir(
        std::env::var_os("AA_T3CODE_STATE").map(PathBuf::from),
        config_home,
    )
}

/// 状态目录下的单个文件名；`prefs.rs` 与 environments 共用同一套路径语义。
pub fn state_path(file_name: &str) -> Option<PathBuf> {
    state_dir().map(|dir| dir.join(file_name))
}

pub fn catalog_path() -> Option<PathBuf> {
    state_path("connection-catalog.json")
}

pub fn client_settings_path() -> Option<PathBuf> {
    state_path("client-settings.json")
}

pub fn load_catalog() -> ConnectionCatalogDocument {
    catalog_path()
        .as_deref()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_default()
}

pub fn save_catalog(doc: &ConnectionCatalogDocument) {
    if let Some(path) = catalog_path() {
        write_json(&path, doc);
    }
}

pub fn load_client_settings() -> ClientSettings {
    client_settings_path()
        .as_deref()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_default()
}

pub fn save_client_settings(settings: &ClientSettings) {
    if let Some(path) = client_settings_path() {
        write_json(&path, settings);
    }
}

fn write_json<T: Serialize>(path: &Path, value: &T) {
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(bytes) = serde_json::to_vec_pretty(value) {
        let _ = std::fs::write(path, bytes);
    }
}

pub fn load_preference_label(weight: u16) -> &'static str {
    match weight {
        100 => "Prefer",
        25 => "Less often",
        0 => "Manual only",
        _ => "Normal",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn path(name: &str) -> PathBuf {
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../tmp")
            .join(format!("env-test-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn catalog_file_round_trips_document() {
        use t3_client::platform::storage_document::StoredTarget;
        let dir = path("catalog");
        let catalog = catalog_path_for(&dir);
        let mut doc = ConnectionCatalogDocument::default();
        doc.upsert_target(StoredTarget {
            environment_id: "env-1".into(),
            label: "garuda".into(),
            http_base_url: "https://host.example".into(),
        });
        doc.set_pinned("env-1", true);
        write_json(&catalog, &doc);
        let loaded: ConnectionCatalogDocument =
            serde_json::from_str(&std::fs::read_to_string(&catalog).unwrap()).unwrap();
        assert_eq!(loaded, doc);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn client_settings_file_round_trips_and_keeps_camel_case_keys() {
        let dir = path("client-settings");
        let file = dir.join("client-settings.json");
        let mut settings = ClientSettings {
            load_balancing_enabled: true,
            ..ClientSettings::default()
        };
        settings.set_weight("env-1", 100);
        write_json(&file, &settings);
        let raw = std::fs::read_to_string(&file).unwrap();
        assert!(raw.contains("loadBalancingEnabled"));
        assert!(raw.contains("loadBalancingWeights"));
        let loaded: ClientSettings = serde_json::from_str(&raw).unwrap();
        assert_eq!(loaded, settings);
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(load_preference_label(0), "Manual only");
        assert_eq!(load_preference_label(100), "Prefer");
    }

    #[test]
    fn state_dir_env_is_always_a_directory() {
        let custom = resolve_state_dir(
            Some(PathBuf::from("/var/state/aa-t3code")),
            Some(PathBuf::from("/home/user/.config")),
        );
        assert_eq!(custom, Some(PathBuf::from("/var/state/aa-t3code")));
        // 即使目录名带点，也按目录处理，不会静默退化成父目录。
        let dotted = resolve_state_dir(
            Some(PathBuf::from("/var/state/aa.t3code")),
            Some(PathBuf::from("/home/user/.config")),
        );
        assert_eq!(dotted, Some(PathBuf::from("/var/state/aa.t3code")));

        let fallback = resolve_state_dir(None, Some(PathBuf::from("/home/user/.config")));
        assert_eq!(
            fallback,
            Some(PathBuf::from("/home/user/.config/aa-t3code"))
        );
        assert_eq!(resolve_state_dir(None, None), None);
    }

    fn catalog_path_for(dir: &Path) -> PathBuf {
        dir.join("connection-catalog.json")
    }
}
