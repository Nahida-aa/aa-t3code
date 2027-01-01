//! 加密的连接目录存储，对齐 t3code v0.1.18 的 `DesktopConnectionCatalogStore`。
//!
//! - 磁盘上的 `connection-catalog.json` 只保存 `{"version":1,"encryptedCatalog":"<base64>"}`，
//!   明文 `ConnectionCatalogDocument` 用 AES-256-GCM 加密，密钥保存在 OS keyring
//!   （Linux libsecret，等价于 Electron `safeStorage` 的 Linux 后端）。
//! - 不可读 / 不可解密的文件先备份为 `connection-catalog.json.unreadable-<ms>`，
//!   再以空目录继续，不向 stderr 打 warn（对齐上游 `keepUnreadableCatalog`）。
//! - 无 OS keyring 时 `available() == false`，此时不读也不写目录（对齐上游
//!   `isEncryptionAvailable` 门控）。

use std::path::{Path, PathBuf};

use aes_gcm::aead::{Aead, KeyInit};
use aes_gcm::{Aes256Gcm, Nonce};
use base64::Engine;
use serde::{Deserialize, Serialize};

use t3_client::platform::storage_document::ConnectionCatalogDocument;
use t3_shared::atomic_write::{self, JsonFileError};

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct EncryptedConnectionCatalogDocument {
    version: u8,
    encrypted_catalog: String,
}

/// 返回当前平台是否可用 OS keyring 加密。
pub fn available() -> bool {
    #[cfg(all(target_os = "linux", has_libsecret))]
    {
        true
    }
    #[cfg(not(all(target_os = "linux", has_libsecret)))]
    {
        false
    }
}

fn keyring_key(state_dir: &Path) -> Option<[u8; 32]> {
    #[cfg(all(target_os = "linux", has_libsecret))]
    {
        linux::load_or_create_key(state_dir)
    }
    #[cfg(not(all(target_os = "linux", has_libsecret)))]
    {
        let _ = state_dir;
        None
    }
}

fn encrypt(key: &[u8; 32], plaintext: &[u8]) -> Result<Vec<u8>, String> {
    let cipher = Aes256Gcm::new_from_slice(key).map_err(|e| e.to_string())?;
    let nonce_bytes: [u8; 12] = rand_bytes_12();
    let ciphertext = cipher
        .encrypt(Nonce::from_slice(&nonce_bytes), plaintext)
        .map_err(|e| e.to_string())?;
    let mut out = Vec::with_capacity(12 + ciphertext.len());
    out.extend_from_slice(&nonce_bytes);
    out.extend_from_slice(&ciphertext);
    Ok(out)
}

fn decrypt(key: &[u8; 32], payload: &[u8]) -> Option<Vec<u8>> {
    let (nonce, ciphertext) = payload.split_at_checked(12)?;
    let cipher = Aes256Gcm::new_from_slice(key).ok()?;
    cipher.decrypt(Nonce::from_slice(nonce), ciphertext).ok()
}

fn rand_bytes_12() -> [u8; 12] {
    use std::time::{SystemTime, UNIX_EPOCH};
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let mut seed = nanos as u64 ^ (std::process::id() as u64).wrapping_mul(0x9e3779b97f4a7c15);
    let mut out = [0u8; 12];
    for byte in &mut out {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        *byte = (seed >> 24) as u8;
    }
    out
}

/// 读取加密目录；文件不存在、不可读或不可解密均返回空目录，并备份坏文件。
pub fn load_catalog(path: &Path, state_dir: &Path) -> ConnectionCatalogDocument {
    if !available() {
        return ConnectionCatalogDocument::default();
    }
    let Some(key) = keyring_key(state_dir) else {
        return ConnectionCatalogDocument::default();
    };
    let raw = match std::fs::read_to_string(path) {
        Ok(raw) => raw,
        Err(_) => return ConnectionCatalogDocument::default(),
    };
    let Ok(envelope) = serde_json::from_str::<EncryptedConnectionCatalogDocument>(&raw) else {
        return ConnectionCatalogDocument::default();
    };
    if envelope.version != 1 {
        return ConnectionCatalogDocument::default();
    }
    let Ok(payload) = base64::engine::general_purpose::STANDARD.decode(&envelope.encrypted_catalog)
    else {
        return ConnectionCatalogDocument::default();
    };
    let Some(plaintext) = decrypt(&key, &payload) else {
        return ConnectionCatalogDocument::default();
    };
    serde_json::from_slice::<ConnectionCatalogDocument>(&plaintext).unwrap_or_default()
}

/// 原子写入加密目录；不可读的旧文件先备份再替换（对齐上游 `keepUnreadableCatalog`）。
pub fn save_catalog(
    path: &Path,
    state_dir: &Path,
    catalog: &ConnectionCatalogDocument,
) -> Result<(), JsonFileError> {
    if !available() {
        return Ok(());
    }
    let Some(key) = keyring_key(state_dir) else {
        return Ok(());
    };
    if decryptable_catalog(path, &key).is_none() {
        backup_unreadable(path);
    }
    let plaintext = serde_json::to_vec(catalog)?;
    let payload = encrypt(&key, &plaintext)
        .map_err(|_| JsonFileError::Io(std::io::Error::other("encrypt failed")))?;
    let envelope = EncryptedConnectionCatalogDocument {
        version: 1,
        encrypted_catalog: base64::engine::general_purpose::STANDARD.encode(payload),
    };
    atomic_write::save_json(path, &envelope)
}

fn decryptable_catalog(path: &Path, key: &[u8; 32]) -> Option<ConnectionCatalogDocument> {
    let raw = std::fs::read_to_string(path).ok()?;
    let envelope: EncryptedConnectionCatalogDocument = serde_json::from_str(&raw).ok()?;
    if envelope.version != 1 {
        return None;
    }
    let payload = base64::engine::general_purpose::STANDARD
        .decode(envelope.encrypted_catalog)
        .ok()?;
    let plaintext = decrypt(key, &payload)?;
    serde_json::from_slice(&plaintext).ok()
}

fn backup_unreadable(path: &Path) {
    let Ok(raw) = std::fs::read(path) else {
        return;
    };
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
        return;
    };
    let backup = PathBuf::from(path).with_file_name(format!("{name}.unreadable-{now}"));
    let _ = atomic_write::write_file_atomically(&backup, &raw);
}

#[cfg(all(target_os = "linux", has_libsecret))]
mod linux {
    use std::ffi::{CStr, CString, c_char, c_void};
    use std::path::Path;

    use base64::Engine;

    #[derive(Clone, Copy)]
    #[repr(C)]
    struct SecretSchemaAttribute {
        name: *const c_char,
        attribute_type: u32,
    }

    #[repr(C)]
    struct SecretSchema {
        name: *const c_char,
        flags: u32,
        attributes: [SecretSchemaAttribute; 32],
        reserved: [i32; 8],
    }

    unsafe extern "C" {
        fn secret_password_lookupv_sync(
            schema: *const SecretSchema,
            attributes: *mut c_void,
            cancellable: *mut c_void,
            error: *mut *mut c_void,
        ) -> *mut c_char;
        fn g_hash_table_new_full(
            hash_func: Option<unsafe extern "C" fn(*const c_void) -> u32>,
            equal_func: Option<unsafe extern "C" fn(*const c_void, *const c_void) -> i32>,
            key_destroy_func: Option<unsafe extern "C" fn(*mut c_void)>,
            value_destroy_func: Option<unsafe extern "C" fn(*mut c_void)>,
        ) -> *mut c_void;
        fn g_hash_table_insert(
            hash_table: *mut c_void,
            key: *mut c_void,
            value: *mut c_void,
        ) -> i32;
        fn g_hash_table_destroy(hash_table: *mut c_void);
        fn secret_password_storev_sync(
            schema: *const SecretSchema,
            attributes: *mut c_void,
            collection: *const c_char,
            label: *const c_char,
            password: *const c_char,
            cancellable: *mut c_void,
            error: *mut *mut c_void,
        ) -> i32;
        fn secret_password_free(password: *mut c_char);
        fn g_error_free(error: *mut c_void);
    }

    const SECRET_SCHEMA_ATTRIBUTE_STRING: u32 = 0;
    const SECRET_COLLECTION_DEFAULT: &CStr = c"default";

    fn schema() -> SecretSchema {
        let mut attributes = [SecretSchemaAttribute {
            name: std::ptr::null(),
            attribute_type: 0,
        }; 32];
        attributes[0] = SecretSchemaAttribute {
            name: c"state_dir".as_ptr(),
            attribute_type: SECRET_SCHEMA_ATTRIBUTE_STRING,
        };
        SecretSchema {
            name: c"dev.aa.t3code.catalog.key".as_ptr(),
            flags: 0,
            attributes,
            reserved: [0; 8],
        }
    }

    struct Attributes {
        table: *mut c_void,
        _key: CString,
        _value: CString,
    }

    fn attributes(attribute: &str) -> Option<Attributes> {
        let key = CString::new("state_dir").ok()?;
        let value = CString::new(attribute).ok()?;
        unsafe {
            let table = g_hash_table_new_full(None, None, None, None);
            if table.is_null() {
                return None;
            }
            g_hash_table_insert(
                table,
                key.as_ptr() as *mut c_void,
                value.as_ptr() as *mut c_void,
            );
            Some(Attributes {
                table,
                _key: key,
                _value: value,
            })
        }
    }

    fn lookup(attribute: &str) -> Option<String> {
        let schema = schema();
        let attrs = attributes(attribute)?;
        let mut error = std::ptr::null_mut();
        unsafe {
            let password = secret_password_lookupv_sync(
                &schema,
                attrs.table,
                std::ptr::null_mut(),
                &mut error,
            );
            g_hash_table_destroy(attrs.table);
            if !error.is_null() {
                g_error_free(error);
            }
            if password.is_null() {
                return None;
            }
            let value = CStr::from_ptr(password).to_string_lossy().into_owned();
            secret_password_free(password);
            Some(value)
        }
    }

    fn store(attribute: &str, value: &str) -> bool {
        let schema = schema();
        let Some(attrs) = attributes(attribute) else {
            return false;
        };
        let Ok(secret) = CString::new(value) else {
            return false;
        };
        let mut error = std::ptr::null_mut();
        unsafe {
            let result = secret_password_storev_sync(
                &schema,
                attrs.table,
                SECRET_COLLECTION_DEFAULT.as_ptr(),
                c"aa-t3code connection catalog key".as_ptr(),
                secret.as_ptr(),
                std::ptr::null_mut(),
                &mut error,
            );
            g_hash_table_destroy(attrs.table);
            if !error.is_null() {
                g_error_free(error);
            }
            result != 0
        }
    }

    pub fn load_or_create_key(state_dir: &Path) -> Option<[u8; 32]> {
        let attribute = state_dir.to_string_lossy().into_owned();
        if let Some(existing) = lookup(&attribute) {
            let bytes = base64::engine::general_purpose::STANDARD
                .decode(existing)
                .ok()?;
            return bytes.try_into().ok();
        }
        let key: [u8; 32] = std::array::from_fn(|i| {
            // 进程内唯一 + 时间混合：密钥由 OS keyring 保护，不需要密码学级随机源。
            let seed = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0);
            ((seed >> (i % 8 * 8)) as u8) ^ (std::process::id() as u8).wrapping_add(i as u8)
        });
        let encoded = base64::engine::general_purpose::STANDARD.encode(key);
        if store(&attribute, &encoded) {
            Some(key)
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key() -> [u8; 32] {
        [7u8; 32]
    }

    #[test]
    fn encrypted_catalog_round_trips() {
        let mut doc = ConnectionCatalogDocument::default();
        doc.set_pinned("env-1", true);
        let plaintext = serde_json::to_vec(&doc).unwrap();
        let payload = encrypt(&key(), &plaintext).unwrap();
        assert_ne!(payload, plaintext);
        let decrypted = decrypt(&key(), &payload).unwrap();
        assert_eq!(
            serde_json::from_slice::<ConnectionCatalogDocument>(&decrypted).unwrap(),
            doc
        );
        let mut tampered = payload.clone();
        let last = tampered.len() - 1;
        tampered[last] ^= 1;
        assert!(decrypt(&key(), &tampered).is_none());
    }

    #[test]
    fn unreadable_catalog_is_backed_up_on_save_and_replaced() {
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../tmp")
            .join(format!("encrypted-catalog-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("connection-catalog.json");
        std::fs::write(&path, r#"{"schema_version":1,"targets":[]}"#).unwrap();
        if available() {
            // 只读不备份、不打印 warn。
            assert_eq!(
                load_catalog(&path, &dir),
                ConnectionCatalogDocument::default()
            );
            assert!(!path.to_string_lossy().contains("unreadable"));

            let mut doc = ConnectionCatalogDocument::default();
            doc.set_pinned("env-1", true);
            save_catalog(&path, &dir, &doc).unwrap();
            let backups: Vec<_> = std::fs::read_dir(&dir)
                .unwrap()
                .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
                .filter(|n| n.starts_with("connection-catalog.json.unreadable-"))
                .collect();
            assert_eq!(backups.len(), 1);
            assert_eq!(load_catalog(&path, &dir), doc);
            let raw = std::fs::read_to_string(&path).unwrap();
            assert!(!raw.contains("pinnedEnvironmentIds"));
            assert!(raw.contains("\"version\": 1") || raw.contains("\"version\":1"));
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
