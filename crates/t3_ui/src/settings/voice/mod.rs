//! Settings → Voice（对齐上游 `VoiceSettingsPanel.tsx` 的 `Transcription` 与
//! `ReadAloudSettingsSection`）。
//!
//! Transcription 的识别选项持久化在 `UiPrefs.voice`，随每次
//! `POST /api/voice/transcribe` 上传；能力状态来自真实 `GET /api/voice/status`。
//! `Read aloud` 目前为显式占位：本客户端尚未开启 `rune/speech`（TTS）feature。

mod read_aloud;
mod transcription;

use rune::{El, col};

use crate::app::AppState;
use crate::settings::{SETTINGS_PAGE_W, settings_page_container};
use crate::theme::{self, Palette};
use t3_shared::prefs::VoicePrefs;

static DEFAULT_VOICE: std::sync::LazyLock<VoicePrefs> =
    std::sync::LazyLock::new(VoicePrefs::default);

pub(super) fn defaults() -> &'static VoicePrefs {
    &DEFAULT_VOICE
}

/// Voice 页仅有一个 Select（`Language`），其弹出层挂到窗口根 layer。
pub(crate) fn voice_select_menu(s: &AppState, p: Palette, layer: &mut Vec<El>) {
    transcription::language_select(s).build_overlay(&theme::kit(&p), layer);
}

pub(crate) fn view(s: &AppState, p: Palette) -> El {
    settings_page_container(
        "settings-voice-page",
        col()
            .key("settings-voice-page")
            .w(SETTINGS_PAGE_W)
            .gap(32.0)
            .child(transcription::section(s, p))
            .child(read_aloud::section(p)),
    )
}

/// 对齐 `settingsSearch.ts` 的 Voice 设置项搜索词。
pub(crate) const SEARCH_TERMS: &str = "voice speech microphone dictation stt transcription language translate filler words silence filter read aloud tts";
