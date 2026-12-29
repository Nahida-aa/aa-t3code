//! 原子文件写入（对齐 t3code `packages/shared/src/atomicWrite.ts` 的核心语义）。
//!
//! - 写入先落到目标目录内的临时文件，`sync_all` 后 `rename` 替换，失败自动清理临时文件
//! - Unix 上新文件默认 `0600`，覆盖写入保留原文件权限；写入 symlink 时沿链接写目标文件
//! - 失败时返回 `io::Error` 且保留原文件，由调用方决定记录日志与回退

use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use serde::Serialize;
use serde::de::DeserializeOwned;

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

/// 原子写入字节到 `path`（先创建父目录；失败时保留原文件并清理临时文件）。
pub fn write_file_atomically(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let target = resolve_write_target(path)?;
    let (temp, mut file) = TempFile::new(&target)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    drop(file);

    #[cfg(unix)]
    if let Ok(meta) = fs::metadata(&target) {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(
            &temp.path,
            fs::Permissions::from_mode(meta.permissions().mode() & 0o777),
        )?;
    }

    temp.commit(&target)?;
    // 让 rename 落盘；失败只影响断电后的持久性，不把已经替换成功的写入报告为失败。
    if let Some(parent) = target.parent().filter(|p| !p.as_os_str().is_empty())
        && let Ok(dir) = File::open(parent)
    {
        let _ = dir.sync_all();
    }
    Ok(())
}

fn resolve_write_target(path: &Path) -> io::Result<PathBuf> {
    let mut target = path.to_path_buf();
    for _ in 0..8 {
        match fs::symlink_metadata(&target) {
            Ok(meta) if meta.file_type().is_symlink() => {
                let link = fs::read_link(&target)?;
                let base = target.parent().unwrap_or_else(|| Path::new("."));
                target = if link.is_absolute() {
                    link
                } else {
                    base.join(link)
                };
            }
            Ok(_) => break,
            Err(error) if error.kind() == io::ErrorKind::NotFound => break,
            Err(error) => return Err(error),
        }
    }
    Ok(target)
}

struct TempFile {
    path: PathBuf,
    committed: bool,
}

impl TempFile {
    fn new(target: &Path) -> io::Result<(Self, File)> {
        let parent = target
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."));
        fs::create_dir_all(parent)?;
        let name = target
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("state.json");
        for _ in 0..16 {
            let counter = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
            let temp_path = parent.join(format!(".{name}.{}.{}.tmp", std::process::id(), counter));
            let mut options = OpenOptions::new();
            options.write(true).create_new(true);
            #[cfg(unix)]
            {
                use std::os::unix::fs::OpenOptionsExt;
                options.mode(0o600);
            }
            match options.open(&temp_path) {
                Ok(file) => {
                    return Ok((
                        Self {
                            path: temp_path,
                            committed: false,
                        },
                        file,
                    ));
                }
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(error) => return Err(error),
            }
        }
        Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            "could not allocate a unique temporary file",
        ))
    }

    fn commit(mut self, target: &Path) -> io::Result<()> {
        fs::rename(&self.path, target)?;
        self.committed = true;
        Ok(())
    }
}

impl Drop for TempFile {
    fn drop(&mut self) {
        if !self.committed {
            let _ = fs::remove_file(&self.path);
        }
    }
}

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

    fn temp_dir(name: &str) -> PathBuf {
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../tmp")
            .join(format!("atomic-write-test-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn writes_payload_and_leaves_no_temp_files() {
        let dir = temp_dir("roundtrip");
        let path = dir.join("nested").join("state.bin");
        write_file_atomically(&path, b"hello atomic").unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"hello atomic");
        let leftovers: Vec<_> = fs::read_dir(path.parent().unwrap())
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
    fn overwrite_replaces_existing_contents() {
        let dir = temp_dir("overwrite");
        let path = dir.join("state.bin");
        write_file_atomically(&path, b"old").unwrap();
        write_file_atomically(&path, b"new").unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"new");
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn write_failure_returns_error_and_keeps_existing_file() {
        let dir = temp_dir("failure");
        fs::create_dir_all(&dir).unwrap();
        let blocker = dir.join("blocker");
        fs::write(&blocker, "file").unwrap();
        let impossible = blocker.join("state.bin");
        assert!(write_file_atomically(&impossible, b"x").is_err());
        assert_eq!(fs::read_to_string(&blocker).unwrap(), "file");
        fs::remove_dir_all(&dir).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn new_files_are_owner_only_and_overwrite_keeps_existing_mode() {
        use std::os::unix::fs::PermissionsExt;

        let dir = temp_dir("mode");
        let path = dir.join("state.bin");
        write_file_atomically(&path, b"one").unwrap();
        assert_eq!(
            fs::metadata(&path).unwrap().permissions().mode() & 0o777,
            0o600
        );
        fs::set_permissions(&path, fs::Permissions::from_mode(0o640)).unwrap();
        write_file_atomically(&path, b"two").unwrap();
        assert_eq!(
            fs::metadata(&path).unwrap().permissions().mode() & 0o777,
            0o640
        );
        fs::remove_dir_all(&dir).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn writing_through_symlink_preserves_the_link() {
        use std::os::unix::fs::symlink;

        let dir = temp_dir("symlink");
        fs::create_dir_all(&dir).unwrap();
        let real = dir.join("real.bin");
        let link = dir.join("link.bin");
        write_file_atomically(&real, b"one").unwrap();
        symlink(&real, &link).unwrap();
        write_file_atomically(&link, b"two").unwrap();
        assert!(
            fs::symlink_metadata(&link)
                .unwrap()
                .file_type()
                .is_symlink()
        );
        assert_eq!(fs::read(&real).unwrap(), b"two");
        fs::remove_dir_all(&dir).unwrap();
    }

    #[derive(Debug, PartialEq, Serialize, Deserialize)]
    struct Sample {
        name: String,
        count: u32,
    }

    fn json_temp_dir(name: &str) -> PathBuf {
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../tmp")
            .join(format!("state-files-test-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn json_round_trip_writes_pretty_json_with_newline_and_cleans_temp_files() {
        let dir = json_temp_dir("json-roundtrip");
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
    fn json_overwrite_preserves_original_contents_until_rename() {
        let dir = json_temp_dir("json-overwrite");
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
    fn json_missing_file_is_none_and_corrupt_json_is_error() {
        let dir = json_temp_dir("json-corrupt");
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
