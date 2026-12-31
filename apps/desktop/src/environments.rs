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
//! 状态目录由 `crate::app::state_paths` 解析（默认 `~/.t3/{dev,userdata}`，`T3CODE_HOME`
//! 与测试覆盖 `AA_T3CODE_STATE` 的语义对齐 t3code desktop）。
//! headless（`--tree` / `--snap` / `--script`）不读写，保证 proof 可重复。

use std::path::PathBuf;

use t3_client::platform::storage_document::ConnectionCatalogDocument;
use t3_contracts::settings::ClientSettings;
use t3_shared::atomic_write::JsonFileError;

pub fn catalog_path() -> Option<PathBuf> {
    crate::app::state_paths::state_path(crate::app::state_paths::CONNECTION_CATALOG_FILE_NAME)
}

pub fn client_settings_path() -> Option<PathBuf> {
    crate::app::state_paths::state_path(crate::app::state_paths::CLIENT_SETTINGS_FILE_NAME)
}

pub fn load_catalog() -> ConnectionCatalogDocument {
    let Some(path) = catalog_path() else {
        return ConnectionCatalogDocument::default();
    };
    match t3_shared::atomic_write::load_json(&path) {
        Ok(Some(doc)) => doc,
        Ok(None) => ConnectionCatalogDocument::default(),
        Err(error) => {
            eprintln!(
                "warn: could not read connection catalog at {}: {error}",
                path.display()
            );
            ConnectionCatalogDocument::default()
        }
    }
}

pub fn save_catalog(doc: &ConnectionCatalogDocument) -> Result<(), JsonFileError> {
    let Some(path) = catalog_path() else {
        return Ok(());
    };
    t3_shared::atomic_write::save_json(&path, doc)
}

pub fn load_client_settings() -> ClientSettings {
    let Some(path) = client_settings_path() else {
        return ClientSettings::default();
    };
    match t3_shared::atomic_write::load_json(&path) {
        Ok(Some(settings)) => settings,
        Ok(None) => ClientSettings::default(),
        Err(error) => {
            eprintln!(
                "warn: could not read client settings at {}: {error}",
                path.display()
            );
            ClientSettings::default()
        }
    }
}

pub fn save_client_settings(settings: &ClientSettings) -> Result<(), JsonFileError> {
    let Some(path) = client_settings_path() else {
        return Ok(());
    };
    t3_shared::atomic_write::save_json(&path, settings)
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
        use t3_client::connection::catalog::{
            ConnectionCredential, ConnectionProfile, ConnectionRegistration,
        };
        use t3_client::connection::model::ConnectionTarget;
        let dir = path("catalog");
        let catalog = catalog_path_for(&dir);
        let mut doc = ConnectionCatalogDocument::default();
        doc.register_connection(&ConnectionRegistration::BearerConnectionRegistration {
            target: ConnectionTarget::bearer(
                "env-1",
                "garuda",
                "bearer:env-1:https://host.example",
            ),
            profile: ConnectionProfile::bearer(
                "bearer:env-1:https://host.example",
                "env-1",
                "garuda",
                "https://host.example",
                "wss://host.example/",
            ),
            credential: ConnectionCredential::bearer("secret"),
        });
        doc.set_pinned("env-1", true);
        t3_shared::atomic_write::save_json(&catalog, &doc).unwrap();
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
        t3_shared::atomic_write::save_json(&file, &settings).unwrap();
        let raw = std::fs::read_to_string(&file).unwrap();
        assert!(raw.contains("loadBalancingEnabled"));
        assert!(raw.contains("loadBalancingWeights"));
        let loaded: ClientSettings = serde_json::from_str(&raw).unwrap();
        assert_eq!(loaded, settings);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    fn catalog_path_for(dir: &std::path::Path) -> PathBuf {
        dir.join("connection-catalog.json")
    }
}
