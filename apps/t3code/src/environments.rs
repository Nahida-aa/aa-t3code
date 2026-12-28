//! 本地环境目录与客户端设置，对齐 t3code v0.1.18 的持久化结构。
//!
//! - `ConnectionCatalogDocument` 对齐 `packages/client-runtime/src/platform/storageDocument.ts`：
//!   `schemaVersion: 1`、`disabledEnvironmentIds`、`pinnedEnvironmentIds`、
//!   `removedEnvironmentIds`、`githubRoutingPermissions`、`targets` 等。
//! - `ClientSettings` 子集对齐 `packages/contracts/src/settings.ts` 的
//!   `loadBalancingEnabled` / `loadBalancingWeights`，持久化键对齐
//!   `apps/web/src/clientPersistenceStorage.ts` 的 `t3code:client-settings:v1`。
//! - 配对流程对齐 `packages/client-runtime/src/connection/onboarding.ts`：
//!   `GET /.well-known/t3/environment` 获取 descriptor，
//!   `POST /oauth/token` 用 `environment-bootstrap` 兑换 bearer token。
//!
//! 路径：`$AA_T3CODE_STATE`（状态目录）或 `$XDG_CONFIG_HOME/aa-t3code/`（缺省 `~/.config/aa-t3code/`）。
//! headless（`--tree` / `--snap` / `--script`）不读写，保证 proof 可重复。

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// 对齐 t3code `LoadBalancingSettings` 的 `preferences` 顺序：
/// `Normal` 为默认，点击后依次 `Prefer` → `Less often` → `Manual only`。
pub const LOAD_PREFERENCE_VALUES: [u16; 4] = [50, 100, 25, 0];

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoredTarget {
    pub environment_id: String,
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub http_base_url: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoredRoutingPermission {
    pub environment_id: String,
    pub connection_key: String,
    pub permission: String,
}

/// 对齐 t3code `ConnectionCatalogDocument`（只保留本客户端实际读写的字段）。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ConnectionCatalogDocument {
    pub schema_version: u8,
    pub targets: Vec<StoredTarget>,
    pub disabled_environment_ids: Vec<String>,
    pub removed_environment_ids: Vec<String>,
    pub pinned_environment_ids: Vec<String>,
    pub github_routing_permissions: Vec<StoredRoutingPermission>,
}

impl Default for ConnectionCatalogDocument {
    fn default() -> Self {
        Self {
            schema_version: 1,
            targets: Vec::new(),
            disabled_environment_ids: Vec::new(),
            removed_environment_ids: Vec::new(),
            pinned_environment_ids: Vec::new(),
            github_routing_permissions: Vec::new(),
        }
    }
}

impl ConnectionCatalogDocument {
    pub fn is_pinned(&self, environment_id: &str) -> bool {
        self.pinned_environment_ids
            .iter()
            .any(|id| id == environment_id)
    }

    pub fn is_enabled(&self, environment_id: &str) -> bool {
        !self
            .disabled_environment_ids
            .iter()
            .any(|id| id == environment_id)
    }

    pub fn set_pinned(&mut self, environment_id: &str, pinned: bool) -> bool {
        let had = self.is_pinned(environment_id);
        if had == pinned {
            return false;
        }
        if pinned {
            self.pinned_environment_ids.push(environment_id.to_owned());
        } else {
            self.pinned_environment_ids
                .retain(|id| id != environment_id);
        }
        true
    }

    pub fn set_enabled(&mut self, environment_id: &str, enabled: bool) -> bool {
        let had = self.is_enabled(environment_id);
        if had == enabled {
            return false;
        }
        if enabled {
            self.disabled_environment_ids
                .retain(|id| id != environment_id);
        } else {
            self.disabled_environment_ids
                .push(environment_id.to_owned());
        }
        true
    }

    pub fn upsert_target(&mut self, target: StoredTarget) {
        self.removed_environment_ids
            .retain(|id| id != &target.environment_id);
        if let Some(existing) = self
            .targets
            .iter_mut()
            .find(|t| t.environment_id == target.environment_id)
        {
            *existing = target;
        } else {
            self.targets.push(target);
        }
    }

    pub fn remove_target(&mut self, environment_id: &str) {
        self.targets.retain(|t| t.environment_id != environment_id);
        self.disabled_environment_ids
            .retain(|id| id != environment_id);
        self.pinned_environment_ids
            .retain(|id| id != environment_id);
        self.github_routing_permissions
            .retain(|p| p.environment_id != environment_id);
        if !self
            .removed_environment_ids
            .iter()
            .any(|id| id == environment_id)
        {
            self.removed_environment_ids.push(environment_id.to_owned());
        }
    }

    /// 对齐 `pullRequestRoutingPermissionFor`：`off` / `read` / `read-write`。
    pub fn pr_permission(&self, environment_id: &str) -> &str {
        self.github_routing_permissions
            .iter()
            .find(|p| p.environment_id == environment_id)
            .map(|p| p.permission.as_str())
            .unwrap_or("off")
    }

    pub fn set_pr_permission(&mut self, environment_id: &str, permission: &str) {
        self.github_routing_permissions
            .retain(|p| p.environment_id != environment_id);
        if permission != "off" {
            self.github_routing_permissions
                .push(StoredRoutingPermission {
                    environment_id: environment_id.to_owned(),
                    connection_key: "pull-request".to_owned(),
                    permission: permission.to_owned(),
                });
        }
    }
}

/// 对齐 t3code `ClientSettingsSchema` 中与 Environments 相关的字段。
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ClientSettings {
    pub load_balancing_enabled: bool,
    pub load_balancing_weights: std::collections::BTreeMap<String, u16>,
}

impl ClientSettings {
    pub fn weight_for(&self, environment_id: &str) -> u16 {
        self.load_balancing_weights
            .get(environment_id)
            .copied()
            .unwrap_or(50)
    }

    pub fn set_weight(&mut self, environment_id: &str, weight: u16) {
        if weight == 50 {
            self.load_balancing_weights.remove(environment_id);
        } else {
            self.load_balancing_weights
                .insert(environment_id.to_owned(), weight);
        }
    }
}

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

/// 配对结果：descriptor 与 bearer token，对齐 `preparePairingRegistration`。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PairingResult {
    pub environment_id: String,
    pub label: String,
    pub http_base_url: String,
    pub token: String,
}

/// 对齐 `resolveRemotePairingTarget` + `fetchRemoteEnvironmentDescriptor` +
/// `bootstrapRemoteBearerSession`：host 可以是 URL 或裸主机名（默认 https）。
pub fn pair_remote_host(host: &str, pairing_code: &str) -> Result<PairingResult, String> {
    let host = host.trim();
    let code = pairing_code.trim();
    if host.is_empty() || code.is_empty() {
        return Err("Host and pairing code are required.".to_owned());
    }
    let http_base_url = if host.starts_with("http://") || host.starts_with("https://") {
        host.trim_end_matches('/').to_owned()
    } else {
        format!("https://{}", host.trim_end_matches('/'))
    };
    let descriptor_url = format!("{http_base_url}/.well-known/t3/environment");
    let descriptor_raw = ureq::get(&descriptor_url)
        .call()
        .map_err(|e| format!("Could not reach {host}: {e}"))?
        .body_mut()
        .read_to_string()
        .map_err(|e| format!("Invalid environment descriptor: {e}"))?;
    let descriptor_json: serde_json::Value = serde_json::from_str(&descriptor_raw)
        .map_err(|e| format!("Invalid environment descriptor: {e}"))?;
    let environment_id = descriptor_json
        .get("environmentId")
        .and_then(serde_json::Value::as_str)
        .ok_or_else(|| "Environment descriptor missing environmentId.".to_owned())?
        .to_owned();
    let label = descriptor_json
        .get("label")
        .and_then(serde_json::Value::as_str)
        .unwrap_or(host)
        .to_owned();

    let token_url = format!("{http_base_url}/oauth/token");
    let body = format!(
        "grant_type=urn%3Aietf%3Aparams%3Aoauth%3Agrant-type%3Atoken-exchange\
         &subject_token={}&subject_token_type=urn%3At3%3Aparams%3Aoauth%3Atoken-type%3Aenvironment-bootstrap\
         &requested_token_type=urn%3Aietf%3Aparams%3Aoauth%3Atoken-type%3Aaccess_token\
         &client_label=aa-t3code",
        percent_encode(code)
    );
    let token_raw = ureq::post(&token_url)
        .header("Content-Type", "application/x-www-form-urlencoded")
        .send(body)
        .map_err(|e| format!("Pairing code rejected: {e}"))?
        .body_mut()
        .read_to_string()
        .map_err(|e| format!("Invalid token response: {e}"))?;
    let token_json: serde_json::Value =
        serde_json::from_str(&token_raw).map_err(|e| format!("Invalid token response: {e}"))?;
    let token = token_json
        .get("access_token")
        .and_then(serde_json::Value::as_str)
        .ok_or_else(|| "Token response missing access_token.".to_owned())?
        .to_owned();
    Ok(PairingResult {
        environment_id,
        label,
        http_base_url,
        token,
    })
}

fn percent_encode(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for byte in input.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char)
            }
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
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
    fn catalog_round_trip_and_mutations() {
        let dir = path("catalog");
        let catalog = catalog_path_for(&dir);
        let mut doc = ConnectionCatalogDocument::default();
        doc.upsert_target(StoredTarget {
            environment_id: "env-1".into(),
            label: "garuda".into(),
            http_base_url: "https://host.example".into(),
        });
        doc.set_pinned("env-1", true);
        doc.set_enabled("env-1", false);
        assert!(doc.is_pinned("env-1"));
        assert!(!doc.is_enabled("env-1"));
        write_json(&catalog, &doc);
        let loaded: ConnectionCatalogDocument =
            serde_json::from_str(&std::fs::read_to_string(&catalog).unwrap()).unwrap();
        assert_eq!(loaded, doc);
        let mut doc = loaded;
        doc.remove_target("env-1");
        assert!(!doc.is_pinned("env-1"));
        assert!(doc.is_enabled("env-1"));
        assert_eq!(doc.removed_environment_ids, vec!["env-1"]);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn client_settings_weights_and_preferences() {
        let mut settings = ClientSettings::default();
        assert_eq!(settings.weight_for("env-1"), 50);
        settings.set_weight("env-1", 100);
        assert_eq!(settings.weight_for("env-1"), 100);
        settings.set_weight("env-1", 50);
        assert_eq!(settings.weight_for("env-1"), 50);
        assert!(settings.load_balancing_weights.is_empty());
        assert_eq!(load_preference_label(0), "Manual only");
        assert_eq!(load_preference_label(100), "Prefer");
    }

    #[test]
    fn pairing_code_is_percent_encoded() {
        assert_eq!(percent_encode("A B+C&d"), "A%20B%2BC%26d");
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
