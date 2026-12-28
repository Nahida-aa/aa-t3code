//! 桌面端状态 JSON 读写：在 `t3_shared::atomic_write` 的原子字节写之上提供
//! pretty JSON + 显式错误语义，对齐 t3code `packages/shared/src/atomicWrite.ts` 的调用约定。

use std::io;
use std::path::Path;

use serde::Serialize;
use serde::de::DeserializeOwned;

use t3_shared::atomic_write::write_file_atomically;

#[derive(Debug)]
pub enum JsonFileError {
    Io(io::Error),
    Decode(serde_json::Error),
}

impl std::fmt::Display for JsonFileError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io(error) => write!(f, "io error: {error}"),
            Self::Decode(error) => write!(f, "json decode error: {error}"),
        }
    }
}

impl std::error::Error for JsonFileError {}

impl From<io::Error> for JsonFileError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

impl From<serde_json::Error> for JsonFileError {
    fn from(error: serde_json::Error) -> Self {
        Self::Decode(error)
    }
}

/// 读取 JSON 文件；文件不存在返回 `Ok(None)`，读取失败或内容损坏返回错误。
pub fn load_json<T: DeserializeOwned>(path: &Path) -> Result<Option<T>, JsonFileError> {
    let raw = match std::fs::read_to_string(path) {
        Ok(raw) => raw,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error.into()),
    };
    Ok(Some(serde_json::from_str(&raw)?))
}

/// 原子写入 JSON 文件（pretty + 末尾换行）；失败时保留原文件并清理临时文件。
pub fn save_json<T: Serialize>(path: &Path, value: &T) -> Result<(), JsonFileError> {
    let mut bytes = serde_json::to_vec_pretty(value)?;
    bytes.push(b'\n');
    write_file_atomically(path, &bytes)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::Deserialize;
    use std::fs;
    use std::path::PathBuf;

    #[derive(Debug, PartialEq, Serialize, Deserialize)]
    struct Sample {
        name: String,
        count: u32,
    }

    fn temp_dir(name: &str) -> PathBuf {
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../tmp")
            .join(format!("state-files-test-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn round_trip_writes_pretty_json_with_newline_and_cleans_temp_files() {
        let dir = temp_dir("roundtrip");
        let path = dir.join("state.json");
        let value = Sample {
            name: "aa-t3code".into(),
            count: 7,
        };
        save_json(&path, &value).unwrap();
        let raw = fs::read_to_string(&path).unwrap();
        assert!(raw.ends_with('\n'));
        assert!(raw.contains("\"name\": \"aa-t3code\""));
        assert_eq!(load_json::<Sample>(&path).unwrap(), Some(value));

        let leftovers: Vec<_> = fs::read_dir(&dir)
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .filter(|name| name.to_string_lossy().ends_with(".tmp"))
            .collect();
        assert!(
            leftovers.is_empty(),
            "temp files left behind: {leftovers:?}"
        );
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn overwrite_preserves_original_contents_until_rename() {
        let dir = temp_dir("overwrite");
        let path = dir.join("state.json");
        let first = Sample {
            name: "old".into(),
            count: 1,
        };
        let second = Sample {
            name: "new".into(),
            count: 2,
        };
        save_json(&path, &first).unwrap();
        save_json(&path, &second).unwrap();
        assert_eq!(load_json::<Sample>(&path).unwrap(), Some(second));
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn missing_file_is_none_and_corrupt_json_is_error() {
        let dir = temp_dir("corrupt");
        let missing = dir.join("missing.json");
        assert_eq!(load_json::<Sample>(&missing).unwrap(), None);
        fs::create_dir_all(&dir).unwrap();
        let corrupt = dir.join("corrupt.json");
        fs::write(&corrupt, "not json").unwrap();
        assert!(matches!(
            load_json::<Sample>(&corrupt),
            Err(JsonFileError::Decode(_))
        ));
        fs::remove_dir_all(&dir).unwrap();
    }
}
