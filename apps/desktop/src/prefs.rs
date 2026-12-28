//! 本地 UI 偏好持久化（侧边栏宽度 / 折叠状态 / 设置页偏好）。
//!
//! 路径：`crate::state_paths::state_dir()` 下的 `ui.json`，与 catalog / client-settings
//! 共用同一套状态目录规则（默认 `~/.t3/{dev,userdata}`，支持 `T3CODE_HOME` 与
//! 测试覆盖 `AA_T3CODE_STATE`）。文件损坏或缺失时回退默认值。
//! headless（`--tree` / `--snap` / `--script`）运行不读写，保证 proof 可重复。

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use t3_ui::theme;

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
    /// Typography：`prompt` / `code` / `terminal` 字号与字体族
    /// （`interface` 字号由上面的 `interface_font_size` 统一承载）。
    /// `font_size_prompt` 作用于 composer；`font_size_code` / `font_size_terminal`
    /// 已持久化，等代码块与终端视图落地后再消费（显式占位，不是死字段）。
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
    /// `timestamp_format` 已驱动线程时间显示；`usage_limits_show_used` 待 usage
    /// limit UI 落地；`language` 待界面文案 i18n 落地（当前为显式占位）。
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
            theme_id: theme::ThemeId::T3Code.as_pref().to_owned(),
            appearance_mode: theme::AppearanceMode::Dark.as_pref().to_owned(),
            appearance_contrast: theme::DEFAULT_APPEARANCE_CONTRAST,
            glass_opacity: theme::DEFAULT_GLASS_OPACITY,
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

/// 持久化文件路径；无状态目录时为 `None`（此时不持久化）。
pub fn state_path() -> Option<PathBuf> {
    crate::state_paths::state_path(crate::state_paths::UI_PREFS_FILE_NAME)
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
    let prefs: UiPrefs = match crate::state_files::load_json(path) {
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
    let theme_id = theme::ThemeId::from_pref(&prefs.theme_id)
        .as_pref()
        .to_owned();
    let appearance_mode = theme::AppearanceMode::from_pref(&prefs.appearance_mode)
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
            theme::MIN_APPEARANCE_CONTRAST,
            theme::MAX_APPEARANCE_CONTRAST,
            theme::DEFAULT_APPEARANCE_CONTRAST,
        ),
        glass_opacity: clamp(
            prefs.glass_opacity,
            theme::MIN_GLASS_OPACITY,
            theme::MAX_GLASS_OPACITY,
            theme::DEFAULT_GLASS_OPACITY,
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

pub fn save_to(path: &Path, prefs: &UiPrefs) -> Result<(), crate::state_files::JsonFileError> {
    crate::state_files::save_json(path, prefs)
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
