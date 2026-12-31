//! Settings → Voice → Transcription（对齐 `VoiceSettingsPanel.tsx` 的
//! `subsection("voice-transcription")` 中已接线的行）。

use rune::{El, Tx};
use rune_kit::{ControlSize, Select, SelectAppearance, SelectOption, Switch};
use t3_shared::prefs::VoicePrefs;

use crate::app::{AppState, persist_ui};
use crate::chat::composer::voice::status_summary;
use crate::settings::{SettingsSection, setting_row, settings_row_with_reset};
use crate::theme::{self, Palette};

use super::defaults;

pub(super) fn language_select(s: &AppState) -> Select {
    Select::options(
        "settings-voice-language",
        VoicePrefs::LANGUAGES
            .iter()
            .map(|(code, label)| SelectOption::new(*code, *label)),
    )
    .current(Some(s.voice_prefs.speech_language.as_str()))
    .label("Language")
    .appearance(SelectAppearance::Field)
    .width(200.0)
    .open_state(&s.voice_language_select, |s: &mut AppState| {
        &mut s.voice_language_select
    })
    .on_choose(|s: &mut AppState, id: &str, _: &mut Tx| {
        if VoicePrefs::LANGUAGES.iter().any(|(code, _)| *code == id) {
            s.voice_prefs.speech_language = id.to_owned();
            persist_ui(s);
        }
    })
}

fn switch_row(
    key: &'static str,
    title: &'static str,
    description: &'static str,
    checked: bool,
    default_checked: bool,
    p: Palette,
    set: fn(&mut AppState, bool),
) -> El {
    let control = Switch::new(checked)
        .key(key)
        .label(title)
        .hide_label()
        .control_size(ControlSize::Small)
        .on_toggle_tx(move |s: &mut AppState, _: &mut Tx| {
            set(s, !checked);
            persist_ui(s);
        })
        .build(&theme::kit(&p));
    settings_row_with_reset(
        key,
        title,
        description,
        control,
        checked == default_checked,
        "Reset",
        p,
        move |s: &mut AppState, _: &mut Tx| {
            set(s, default_checked);
            persist_ui(s);
        },
    )
}

pub(super) fn section(s: &AppState, p: Palette) -> El {
    let status = s.voice.status.as_ref();
    let destination = match status {
        Some(status) if status.supported => status
            .model
            .clone()
            .unwrap_or_else(|| "Local speech model".to_owned()),
        Some(status) => status
            .reason
            .clone()
            .unwrap_or_else(|| "Unavailable".to_owned()),
        None => "Checking…".to_owned(),
    };
    let prefs = &s.voice_prefs;

    SettingsSection::new("voice-transcription-section", "Transcription")
        .rows(vec![
            setting_row(
                "Transcribe with",
                "Where your speech is turned into text.",
                &destination,
                p,
            ),
            settings_row_with_reset(
                "settings-voice-language",
                "Language",
                "Language used when transcribing voice input.",
                language_select(s).build_trigger(&theme::kit(&p)),
                prefs.speech_language == defaults().speech_language,
                "Reset",
                p,
                |s: &mut AppState, _: &mut Tx| {
                    s.voice_prefs.speech_language = defaults().speech_language.clone();
                    persist_ui(s);
                },
            ),
            switch_row(
                "settings-voice-translate",
                "Translate to English",
                "Translate recognized speech into English.",
                prefs.speech_translate_to_english,
                defaults().speech_translate_to_english,
                p,
                |s: &mut AppState, value| s.voice_prefs.speech_translate_to_english = value,
            ),
            switch_row(
                "settings-voice-silence",
                "Silence filtering",
                "Drop silent segments from the recording.",
                prefs.speech_silence_filtering,
                defaults().speech_silence_filtering,
                p,
                |s: &mut AppState, value| s.voice_prefs.speech_silence_filtering = value,
            ),
            switch_row(
                "settings-voice-filler",
                "Remove filler words",
                "Clean up “um” and “uh” from transcripts.",
                prefs.speech_remove_filler_words,
                defaults().speech_remove_filler_words,
                p,
                |s: &mut AppState, value| s.voice_prefs.speech_remove_filler_words = value,
            ),
            setting_row(
                "Environment status",
                "Reported by GET /api/voice/status on the connected environment.",
                status_summary(status),
                p,
            ),
        ])
        .build(&theme::kit(&p))
}
