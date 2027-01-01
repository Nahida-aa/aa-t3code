//! 所有客户端共享的界面偏好模型（`UiPrefs`）与校验/默认值。
//!
//! 具体存储（文件路径、原子写、浏览器本地存储等）由各客户端 app 的宿主实现
//! （`t3_ui::app::UiHost`）负责；这里只定义与平台无关的偏好数据及合法范围。

use serde::{Deserialize, Serialize};

use crate::theme;
use crate::thread_details::ThreadDetailsPrefs;

pub use crate::sidebar_width::DEFAULT_SIDEBAR_WIDTH;
/// t3code `DEFAULT_INTERFACE_FONT_SIZE` / `MIN` / `MAX`（`packages/contracts/src/settings.ts`）。
pub const DEFAULT_INTERFACE_FONT_SIZE: u8 = 16;
pub const MIN_INTERFACE_FONT_SIZE: u8 = 12;
pub const MAX_INTERFACE_FONT_SIZE: u8 = 20;
/// t3code `DEFAULT_UNIFIED_SETTINGS.wordWrap` / 其它 Typography 默认值。
pub const DEFAULT_WORD_WRAP: bool = true;
/// t3code `DEFAULT_UNIFIED_SETTINGS.fontSmoothing`（仅 macOS 显示设置行）。
pub const DEFAULT_FONT_SMOOTHING: bool = true;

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
    /// `fontSmoothing`：macOS 上启用更细的灰度字体平滑，默认 true。
    #[serde(default = "default_true")]
    pub font_smoothing: bool,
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
    /// 线程详情面板的显示项与顺序（对齐上游 `ClientSettings.threadDetailsItems/Order`）。
    pub thread_details: ThreadDetailsPrefs,
    /// Settings → Chat 的客户端设置（对齐上游 `ClientSettingsSchema` 的 Chat 字段）。
    pub chat: ChatSettingsPrefs,
    /// Settings → Voice 的转写偏好（对齐 `SpeechTranscriptionOptions`）。
    #[serde(default)]
    pub voice: VoicePrefs,
    /// Composer 模型选择器收藏的 `(instanceId, model)` 列表（客户端本地持久化）。
    #[serde(default)]
    pub composer_model_favorites: Vec<(String, String)>,
}

/// `DEFAULT_CLIENT_SETTINGS` 中随每次 `/api/voice/transcribe` 上传的识别选项。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct VoicePrefs {
    pub speech_language: String,
    pub speech_translate_to_english: bool,
    pub speech_remove_filler_words: bool,
    pub speech_silence_filtering: bool,
}

impl Default for VoicePrefs {
    fn default() -> Self {
        Self {
            speech_language: "auto".to_owned(),
            speech_translate_to_english: false,
            speech_remove_filler_words: true,
            speech_silence_filtering: true,
        }
    }
}

impl VoicePrefs {
    /// 与 `SpeechLanguage` 的合法值域对齐（常见语言 + `auto`）。
    pub const LANGUAGES: &'static [(&'static str, &'static str)] = &[
        ("auto", "Auto-detect"),
        ("en", "English"),
        ("zh", "Chinese"),
        ("ja", "Japanese"),
        ("ko", "Korean"),
        ("es", "Spanish"),
        ("fr", "French"),
        ("de", "German"),
    ];

    pub fn validated(mut self) -> Self {
        if !Self::LANGUAGES
            .iter()
            .any(|(code, _)| *code == self.speech_language)
        {
            self.speech_language = "auto".to_owned();
        }
        self
    }
}

/// 上游 `ClientSettingsSchema` 中 Settings → Chat 的字段（客户端本地持久化，
/// 不进入 `server.updateSettings`）。默认值对齐 `DEFAULT_CLIENT_SETTINGS`。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ChatSettingsPrefs {
    pub composer_rich_text_enabled: bool,
    pub send_shortcut: String,
    pub follow_up_behavior: String,
    pub side_thread_open_target: String,
    pub file_link_open_target: String,
    pub show_skills_in_slash_menu: bool,
    pub tool_call_visibility: String,
    pub open_threads_at_last_user_message: bool,
    pub screen_reader_announcements: String,
    pub screen_reader_window_title: bool,
    /// 设备偏好，对应上游 `localStorage["t3code.resizeImageAttachments"]`。
    pub resize_image_attachments: bool,
}

impl Default for ChatSettingsPrefs {
    fn default() -> Self {
        Self {
            composer_rich_text_enabled: true,
            send_shortcut: "enter".to_owned(),
            follow_up_behavior: "steer".to_owned(),
            side_thread_open_target: "panel".to_owned(),
            file_link_open_target: "dialog".to_owned(),
            show_skills_in_slash_menu: true,
            tool_call_visibility: "showAll".to_owned(),
            open_threads_at_last_user_message: false,
            screen_reader_announcements: "status".to_owned(),
            screen_reader_window_title: false,
            resize_image_attachments: true,
        }
    }
}

impl ChatSettingsPrefs {
    /// 把来自不信任存储的枚举值归一化到上游 `Schema.Literals` 值域。
    pub fn validated(self) -> Self {
        let pick = |value: String, allowed: &[&str], default: &str| {
            if allowed.contains(&value.as_str()) {
                value
            } else {
                default.to_owned()
            }
        };
        Self {
            send_shortcut: pick(
                self.send_shortcut,
                &["enter", "mod-enter-multiline", "mod-enter"],
                "enter",
            ),
            follow_up_behavior: pick(self.follow_up_behavior, &["queue", "steer"], "steer"),
            side_thread_open_target: pick(
                self.side_thread_open_target,
                &["panel", "main"],
                "panel",
            ),
            file_link_open_target: pick(self.file_link_open_target, &["dialog", "panel"], "dialog"),
            tool_call_visibility: pick(
                self.tool_call_visibility,
                &["showAll", "hideSuccessful", "hideAll", "zen"],
                "showAll",
            ),
            screen_reader_announcements: pick(
                self.screen_reader_announcements,
                &["status", "messages", "everything"],
                "status",
            ),
            ..self
        }
    }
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
            appearance_mode: theme::AppearanceMode::System.as_pref().to_owned(),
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
            font_smoothing: DEFAULT_FONT_SMOOTHING,
            shared_panel_width: false,
            chat_width: "comfortable".to_owned(),
            right_panel_width: 240.0,
            usage_limits_show_used: false,
            language: "system".to_owned(),
            timestamp_format: "locale".to_owned(),
            thread_details: ThreadDetailsPrefs::default(),
            chat: ChatSettingsPrefs::default(),
            voice: VoicePrefs::default(),
            composer_model_favorites: Vec::new(),
        }
    }
}

impl UiPrefs {
    /// 把来自不信任存储的偏好归一化到合法范围；非法值回退默认。
    pub fn validated(self) -> Self {
        // 旧文件里可能是 NaN/Infinity 之类的非法宽度，回退默认。
        let sidebar_width = if self.sidebar_width.is_finite() && self.sidebar_width > 0.0 {
            self.sidebar_width
        } else {
            DEFAULT_SIDEBAR_WIDTH
        };
        let interface_font_size = if (MIN_INTERFACE_FONT_SIZE..=MAX_INTERFACE_FONT_SIZE)
            .contains(&self.interface_font_size)
        {
            self.interface_font_size
        } else {
            DEFAULT_INTERFACE_FONT_SIZE
        };
        let environments_view = match self.environments_view.as_str() {
            "map" | "list" => self.environments_view,
            _ => "map".to_owned(),
        };
        let clamp = |value: u8, min: u8, max: u8, default: u8| {
            if (min..=max).contains(&value) {
                value
            } else {
                default
            }
        };
        let theme_id = theme::ThemeId::from_pref(&self.theme_id)
            .as_pref()
            .to_owned();
        let appearance_mode = theme::AppearanceMode::from_pref(&self.appearance_mode)
            .as_pref()
            .to_owned();
        let chat_width = match self.chat_width.as_str() {
            "comfortable" | "wide" | "full" => self.chat_width,
            _ => "comfortable".to_owned(),
        };
        Self {
            sidebar_width,
            interface_font_size,
            environments_view,
            theme_id,
            appearance_mode,
            appearance_contrast: clamp(
                self.appearance_contrast,
                theme::MIN_APPEARANCE_CONTRAST,
                theme::MAX_APPEARANCE_CONTRAST,
                theme::DEFAULT_APPEARANCE_CONTRAST,
            ),
            glass_opacity: clamp(
                self.glass_opacity,
                theme::MIN_GLASS_OPACITY,
                theme::MAX_GLASS_OPACITY,
                theme::DEFAULT_GLASS_OPACITY,
            ),
            font_size_prompt: clamp(self.font_size_prompt, 12, 20, 14),
            font_size_code: clamp(self.font_size_code, 10, 18, 13),
            font_size_terminal: clamp(self.font_size_terminal, 8, 20, 12),
            font_smoothing: self.font_smoothing,
            chat_width,
            right_panel_width: if self.right_panel_width.is_finite()
                && (180.0..=480.0).contains(&self.right_panel_width)
            {
                self.right_panel_width
            } else {
                240.0
            },
            language: if self.language.is_empty() {
                "system".to_owned()
            } else {
                self.language
            },
            timestamp_format: match self.timestamp_format.as_str() {
                "locale" | "12-hour" | "24-hour" => self.timestamp_format,
                _ => "locale".to_owned(),
            },
            thread_details: self.thread_details.validated(),
            chat: self.chat.validated(),
            voice: self.voice.validated(),
            composer_model_favorites: {
                let mut seen = std::collections::BTreeSet::new();
                self.composer_model_favorites
                    .into_iter()
                    .filter(|(instance, model)| {
                        !instance.is_empty()
                            && !model.is_empty()
                            && seen.insert((instance.clone(), model.clone()))
                    })
                    .collect()
            },
            ..self
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validated_normalizes_out_of_range_values() {
        let prefs = UiPrefs {
            sidebar_width: f32::NAN,
            interface_font_size: 99,
            environments_view: "unknown".to_owned(),
            appearance_contrast: 10,
            glass_opacity: 200,
            right_panel_width: 999.0,
            chat_width: "giant".to_owned(),
            timestamp_format: "weird".to_owned(),
            language: String::new(),
            ..UiPrefs::default()
        }
        .validated();
        assert_eq!(prefs.sidebar_width, DEFAULT_SIDEBAR_WIDTH);
        assert_eq!(prefs.interface_font_size, DEFAULT_INTERFACE_FONT_SIZE);
        assert_eq!(prefs.environments_view, "map");
        assert_eq!(
            prefs.appearance_contrast,
            theme::DEFAULT_APPEARANCE_CONTRAST
        );
        assert_eq!(prefs.glass_opacity, theme::DEFAULT_GLASS_OPACITY);
        assert_eq!(prefs.right_panel_width, 240.0);
        assert_eq!(prefs.chat_width, "comfortable");
        assert_eq!(prefs.timestamp_format, "locale");
        assert_eq!(prefs.language, "system");
    }

    #[test]
    fn default_appearance_mode_is_system_and_unknown_falls_back() {
        assert_eq!(UiPrefs::default().appearance_mode, "system");
        let prefs = UiPrefs {
            appearance_mode: "sepia".to_owned(),
            ..UiPrefs::default()
        }
        .validated();
        assert_eq!(prefs.appearance_mode, "system");
    }

    #[test]
    fn chat_prefs_defaults_match_upstream_client_settings() {
        let prefs = UiPrefs::default().chat;
        assert!(prefs.composer_rich_text_enabled);
        assert_eq!(prefs.send_shortcut, "enter");
        assert_eq!(prefs.follow_up_behavior, "steer");
        assert_eq!(prefs.side_thread_open_target, "panel");
        assert_eq!(prefs.file_link_open_target, "dialog");
        assert!(prefs.show_skills_in_slash_menu);
        assert_eq!(prefs.tool_call_visibility, "showAll");
        assert!(!prefs.open_threads_at_last_user_message);
        assert_eq!(prefs.screen_reader_announcements, "status");
        assert!(!prefs.screen_reader_window_title);
        assert!(prefs.resize_image_attachments);
    }

    #[test]
    fn chat_prefs_normalize_invalid_enums_and_missing_fields() {
        let loaded: UiPrefs = serde_json::from_str(
            r#"{"chat":{"sendShortcut":"bad","followUpBehavior":"queue","toolCallVisibility":"zen","sideThreadOpenTarget":"main","fileLinkOpenTarget":"panel","screenReaderAnnouncements":"everything"}}"#,
        )
        .unwrap();
        let chat = loaded.validated().chat;
        assert_eq!(chat.send_shortcut, "enter");
        assert_eq!(chat.follow_up_behavior, "queue");
        assert_eq!(chat.tool_call_visibility, "zen");
        assert_eq!(chat.side_thread_open_target, "main");
        assert_eq!(chat.file_link_open_target, "panel");
        assert_eq!(chat.screen_reader_announcements, "everything");
        assert!(chat.composer_rich_text_enabled);
        assert!(chat.resize_image_attachments);
        let wire = serde_json::to_value(&chat).unwrap();
        assert_eq!(wire["sendShortcut"], "enter");
        assert_eq!(wire["toolCallVisibility"], "zen");
        assert_eq!(wire["resizeImageAttachments"], true);
    }

    #[test]
    fn font_smoothing_defaults_true_and_survives_validation() {
        let default = UiPrefs::default();
        assert_eq!(default.font_smoothing, DEFAULT_FONT_SMOOTHING);
        assert!(default.validated().font_smoothing);
        let loaded: UiPrefs = serde_json::from_str(r#"{"font_smoothing":false}"#).unwrap();
        assert!(!loaded.validated().font_smoothing);
        let legacy: UiPrefs = serde_json::from_str(r#"{}"#).unwrap();
        assert!(legacy.validated().font_smoothing);
    }

    #[test]
    fn composer_model_favorites_roundtrip_and_validated_dedup() {
        let prefs = UiPrefs {
            composer_model_favorites: vec![
                ("codex".into(), "gpt-5.3-codex".into()),
                ("codex".into(), "gpt-5.3-codex".into()),
                ("".into(), "bad".into()),
            ],
            ..UiPrefs::default()
        }
        .validated();
        assert_eq!(
            prefs.composer_model_favorites,
            vec![("codex".into(), "gpt-5.3-codex".into())]
        );
        let encoded = serde_json::to_string(&prefs).unwrap();
        assert!(
            encoded.contains("composer_model_favorites")
                || encoded.contains("composerModelFavorites")
        );
        let decoded: UiPrefs = serde_json::from_str(&encoded).unwrap();
        assert_eq!(
            decoded.composer_model_favorites,
            prefs.composer_model_favorites
        );
    }
}
