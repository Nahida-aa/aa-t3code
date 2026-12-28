//! 本地 UI 偏好持久化（侧边栏宽度 / 折叠状态 / 设置页偏好）。
//!
//! 路径：`$AA_T3CODE_STATE` → 该文件；否则 `$XDG_CONFIG_HOME/aa-t3code/ui.json`
//! （缺省 `~/.config/aa-t3code/ui.json`）。文件损坏或缺失时回退默认值。
//! headless（`--tree` / `--snap` / `--script`）运行不读写，保证 proof 可重复。

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

pub const DEFAULT_SIDEBAR_WIDTH: f32 = 256.0;
/// t3code `DEFAULT_INTERFACE_FONT_SIZE` / `MIN` / `MAX`（`packages/contracts/src/settings.ts`）。
pub const DEFAULT_INTERFACE_FONT_SIZE: u8 = 16;
pub const MIN_INTERFACE_FONT_SIZE: u8 = 12;
pub const MAX_INTERFACE_FONT_SIZE: u8 = 20;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct UiPrefs {
    pub sidebar_open: bool,
    pub sidebar_width: f32,
    pub interface_font_size: u8,
    /// t3code `pickedEnvironmentsView`：默认 `"map"`（宽屏），可切 `"list"`。
    pub environments_view: String,
    /// t3code `LocalEnvironmentSetting`：本机环境开关，默认开启。
    /// 对应 Electron `desktopBridge.getLocalEnvironmentEnabled()` 的启动状态；
    /// 旧配置缺少该字段时按开启处理。
    #[serde(default = "default_true")]
    pub local_environment_enabled: bool,
}

fn default_true() -> bool {
    true
}

impl Default for UiPrefs {
    fn default() -> Self {
        Self {
            sidebar_open: true,
            sidebar_width: DEFAULT_SIDEBAR_WIDTH,
            interface_font_size: DEFAULT_INTERFACE_FONT_SIZE,
            environments_view: "map".to_owned(),
            local_environment_enabled: true,
        }
    }
}

/// 持久化文件路径；无 HOME/XDG 环境时为 `None`（此时不持久化）。
pub fn state_path() -> Option<PathBuf> {
    if let Some(path) = std::env::var_os("AA_T3CODE_STATE") {
        return Some(PathBuf::from(path));
    }
    let config_home = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))?;
    Some(config_home.join("aa-t3code").join("ui.json"))
}

pub fn load() -> UiPrefs {
    state_path()
        .as_deref()
        .and_then(load_from)
        .unwrap_or_default()
}

pub fn save(prefs: &UiPrefs) {
    if let Some(path) = state_path() {
        let _ = save_to(&path, prefs);
    }
}

pub fn load_from(path: &Path) -> Option<UiPrefs> {
    let raw = std::fs::read_to_string(path).ok()?;
    let prefs: UiPrefs = serde_json::from_str(&raw).ok()?;
    // 旧文件里可能是 NaN/Infinity 之类的非法宽度，回退默认。
    let sidebar_width = if prefs.sidebar_width.is_finite() && prefs.sidebar_width > 0.0 {
        prefs.sidebar_width
    } else {
        DEFAULT_SIDEBAR_WIDTH
    };
    let interface_font_size = if (MIN_INTERFACE_FONT_SIZE..=MAX_INTERFACE_FONT_SIZE)
        .contains(&prefs.interface_font_size)
    {
        prefs.interface_font_size
    } else {
        DEFAULT_INTERFACE_FONT_SIZE
    };
    let environments_view = match prefs.environments_view.as_str() {
        "map" | "list" => prefs.environments_view,
        _ => "map".to_owned(),
    };
    Some(UiPrefs {
        sidebar_width,
        interface_font_size,
        environments_view,
        ..prefs
    })
}

pub fn save_to(path: &Path, prefs: &UiPrefs) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let bytes = serde_json::to_vec_pretty(prefs)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
    std::fs::write(path, bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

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
