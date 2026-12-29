//! 桌面端 `UiPrefs` 文件持久化适配。
//!
//! 偏好模型与校验在 `t3_ui::prefs`；这里只负责桌面状态目录（`crate::app::state_paths`）
//! 下的 `ui.json` 原子读写。文件损坏或缺失时回退默认值。
//! headless（`--tree` / `--snap` / `--script`）不读写，保证 proof 可重复。

use std::path::{Path, PathBuf};

pub use t3_ui::prefs::UiPrefs;

/// 持久化文件路径；无状态目录时为 `None`（此时不持久化）。
pub fn state_path() -> Option<PathBuf> {
    crate::app::state_paths::state_path(crate::app::state_paths::UI_PREFS_FILE_NAME)
}

pub fn load() -> UiPrefs {
    state_path()
        .as_deref()
        .and_then(load_from)
        .unwrap_or_default()
}

pub fn save(prefs: &UiPrefs) {
    if let Some(path) = state_path()
        && let Err(error) = save_to(&path, prefs)
    {
        eprintln!(
            "warn: could not save UI prefs at {}: {error}",
            path.display()
        );
    }
}

pub fn load_from(path: &Path) -> Option<UiPrefs> {
    let prefs: UiPrefs = match t3_shared::atomic_write::load_json(path) {
        Ok(Some(prefs)) => prefs,
        Ok(None) => return None,
        Err(error) => {
            eprintln!(
                "warn: could not read UI prefs at {}: {error}",
                path.display()
            );
            return None;
        }
    };
    Some(prefs.validated())
}

pub fn save_to(path: &Path, prefs: &UiPrefs) -> Result<(), t3_shared::atomic_write::JsonFileError> {
    t3_shared::atomic_write::save_json(path, prefs)
}

#[cfg(test)]
mod tests {
    use super::*;
    use t3_ui::prefs::{DEFAULT_INTERFACE_FONT_SIZE, DEFAULT_SIDEBAR_WIDTH};

    fn temp_path(name: &str) -> PathBuf {
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../tmp")
            .join(format!("prefs-test-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir.join("ui.json")
    }

    #[test]
    fn round_trips_and_corrupt_file_falls_back() {
        let path = temp_path("roundtrip");
        let prefs = UiPrefs {
            sidebar_open: false,
            sidebar_width: 333.0,
            interface_font_size: 18,
            environments_view: "list".to_owned(),
            local_environment_enabled: false,
            ..UiPrefs::default()
        };
        save_to(&path, &prefs).unwrap();
        assert_eq!(load_from(&path), Some(prefs));
        std::fs::write(&path, "not json").unwrap();
        assert_eq!(load_from(&path), None);
        std::fs::remove_dir_all(path.parent().unwrap()).unwrap();
    }

    #[test]
    fn non_finite_width_falls_back_to_default() {
        let path = temp_path("nan");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, r#"{"sidebar_open":false,"sidebar_width":0.0}"#).unwrap();
        let loaded = load_from(&path).unwrap();
        assert!(!loaded.sidebar_open);
        assert_eq!(loaded.sidebar_width, DEFAULT_SIDEBAR_WIDTH);
        assert_eq!(loaded.interface_font_size, DEFAULT_INTERFACE_FONT_SIZE);
        std::fs::remove_dir_all(path.parent().unwrap()).unwrap();
    }

    #[test]
    fn missing_local_environment_field_defaults_to_enabled() {
        let path = temp_path("local-env-default");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, r#"{"sidebar_open":false}"#).unwrap();
        let loaded = load_from(&path).unwrap();
        assert!(loaded.local_environment_enabled);
        std::fs::remove_dir_all(path.parent().unwrap()).unwrap();
    }

    #[test]
    fn out_of_range_interface_font_size_falls_back_to_default() {
        let path = temp_path("font");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, r#"{"interface_font_size":99}"#).unwrap();
        let loaded = load_from(&path).unwrap();
        assert_eq!(loaded.interface_font_size, DEFAULT_INTERFACE_FONT_SIZE);
        std::fs::remove_dir_all(path.parent().unwrap()).unwrap();
    }
}
