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
    /// t3code `AppearanceSettingsPanel` 的主题与外观模式。
    pub theme_id: String,
    pub appearance_mode: String,
    /// `appearanceContrast` 50..=200，默认 100。
    pub appearance_contrast: u8,
    /// `glassOpacity` 50..=100，默认 80。
    pub glass_opacity: u8,
    /// Typography：`interface` / `prompt` / `code` / `terminal` 字号与字体族。
    pub font_size_interface: u8,
    pub font_size_prompt: u8,
    pub font_size_code: u8,
    pub font_size_terminal: u8,
    pub font_family_sans: String,
    pub font_family_prompt: String,
    pub font_family_code: String,
    pub font_family_terminal: String,
    pub word_wrap: bool,
    pub separate_fonts: bool,
    pub shared_panel_width: bool,
    /// `chatWidth`：`comfortable` / `wide` / `full`。
    pub chat_width: String,
    /// 右面板宽度（shared 或当前线程）。
    pub right_panel_width: f32,
    /// General → Display：`usageLimitsShowUsed` / `language` / `timestampFormat`。
    pub usage_limits_show_used: bool,
    pub language: String,
    pub timestamp_format: String,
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
            theme_id: crate::theme::ThemeId::T3Code.as_pref().to_owned(),
            appearance_mode: crate::theme::AppearanceMode::Dark.as_pref().to_owned(),
            appearance_contrast: crate::theme::DEFAULT_APPEARANCE_CONTRAST,
            glass_opacity: crate::theme::DEFAULT_GLASS_OPACITY,
            font_size_interface: DEFAULT_INTERFACE_FONT_SIZE,
            font_size_prompt: 14,
            font_size_code: 13,
            font_size_terminal: 12,
            font_family_sans: String::new(),
            font_family_prompt: String::new(),
            font_family_code: String::new(),
            font_family_terminal: String::new(),
            word_wrap: true,
            separate_fonts: false,
            shared_panel_width: false,
            chat_width: "comfortable".to_owned(),
            right_panel_width: 240.0,
            usage_limits_show_used: false,
            language: "system".to_owned(),
            timestamp_format: "locale".to_owned(),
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
    let clamp = |value: u8, min: u8, max: u8, default: u8| {
        if (min..=max).contains(&value) {
            value
        } else {
            default
        }
    };
    let theme_id = crate::theme::ThemeId::from_pref(&prefs.theme_id)
        .as_pref()
        .to_owned();
    let appearance_mode = crate::theme::AppearanceMode::from_pref(&prefs.appearance_mode)
        .as_pref()
        .to_owned();
    let chat_width = match prefs.chat_width.as_str() {
        "comfortable" | "wide" | "full" => prefs.chat_width,
        _ => "comfortable".to_owned(),
    };
    Some(UiPrefs {
        sidebar_width,
        interface_font_size,
        environments_view,
        theme_id,
        appearance_mode,
        appearance_contrast: clamp(
            prefs.appearance_contrast,
            crate::theme::MIN_APPEARANCE_CONTRAST,
            crate::theme::MAX_APPEARANCE_CONTRAST,
            crate::theme::DEFAULT_APPEARANCE_CONTRAST,
        ),
        glass_opacity: clamp(
            prefs.glass_opacity,
            crate::theme::MIN_GLASS_OPACITY,
            crate::theme::MAX_GLASS_OPACITY,
            crate::theme::DEFAULT_GLASS_OPACITY,
        ),
        font_size_prompt: clamp(prefs.font_size_prompt, 12, 20, 14),
        font_size_code: clamp(prefs.font_size_code, 10, 18, 13),
        font_size_terminal: clamp(prefs.font_size_terminal, 8, 20, 12),
        chat_width,
        right_panel_width: if prefs.right_panel_width.is_finite()
            && (180.0..=480.0).contains(&prefs.right_panel_width)
        {
            prefs.right_panel_width
        } else {
            240.0
        },
        language: if prefs.language.is_empty() {
            "system".to_owned()
        } else {
            prefs.language
        },
        timestamp_format: match prefs.timestamp_format.as_str() {
            "locale" | "12-hour" | "24-hour" => prefs.timestamp_format,
            _ => "locale".to_owned(),
        },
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
