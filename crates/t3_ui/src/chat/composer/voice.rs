//! Composer 语音输入状态机（对齐上游 `ComposerSpeechButton` / `ComposerSpeechNotice` /
//! `useEnvironmentSpeechInput`）。
//!
//! 采集用 `rune::media::AudioInputStream`（16 kHz mono f32 PCM），转写走
//! `t3_client::voice::transcribe_pcm`（`POST /api/voice/transcribe`）。
//! 录音与网络均不在 UI 线程做：采集由音频后端线程经 `on_samples` 回调累积样本，
//! 停止后由后台线程上传 PCM，结果经 `mpsc` 交给 `app::poll` 合并。

use std::sync::{
    Arc, Mutex,
    mpsc::{self, Receiver},
};

use rune::media::{AudioInputConfig, AudioInputStream};
use rune::{Cursor, El, TextStyle, icon, row, text};

use crate::app::AppState;
use crate::theme::Palette;
use aa_ui_rune::icons;
use t3_client::voice::{
    SpeechStatus, SpeechTranscriptionOptions, encode_transcribe_request, f32_to_s16le,
};

/// 上游 `VoiceInputState.phase` 与我们实际可达的状态。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum VoicePhase {
    #[default]
    Idle,
    Recording,
    Transcribing,
    Error,
}

pub(crate) struct VoiceRecording {
    pub(crate) stream: AudioInputStream,
    pub(crate) samples: Arc<Mutex<Vec<f32>>>,
}

pub(crate) enum VoiceResult {
    Transcribed(String),
    Failed(String),
    Status(SpeechStatus),
}

#[derive(Default)]
pub(crate) struct VoiceState {
    pub(crate) phase: VoicePhase,
    pub(crate) recording: Option<VoiceRecording>,
    pub(crate) error: Option<String>,
    pub(crate) status: Option<SpeechStatus>,
    pub(crate) status_requested: bool,
    pub(crate) rx: Option<Receiver<VoiceResult>>,
}

/// 在 Settings → Voice 打开时查询一次 `/api/voice/status`。
pub(crate) fn request_status(s: &mut AppState) {
    if s.voice.status_requested || s.voice.status.is_some() {
        return;
    }
    let Some((origin, credential)) = s.http_credentials() else {
        return;
    };
    s.voice.status_requested = true;
    let (tx, rx) = mpsc::channel();
    merge_result_channel(s, rx);
    std::thread::spawn(move || {
        let _ = tx.send(VoiceResult::Status(
            t3_client::voice::fetch_speech_status(&origin, &credential).unwrap_or_default(),
        ));
    });
}

/// 把新结果通道合并到现有通道（转写与状态查询可能并发）。
fn merge_result_channel(s: &mut AppState, rx: Receiver<VoiceResult>) {
    match s.voice.rx.take() {
        Some(existing) => {
            let (merged_tx, merged_rx) = mpsc::channel();
            for rx in [existing, rx] {
                let out = merged_tx.clone();
                std::thread::spawn(move || {
                    while let Ok(item) = rx.recv() {
                        if out.send(item).is_err() {
                            break;
                        }
                    }
                });
            }
            s.voice.rx = Some(merged_rx);
        }
        None => s.voice.rx = Some(rx),
    }
}

const VOICE_CONTROL_SIZE: f32 = 28.0;
const VOICE_ICON_SIZE: f32 = 16.0;
pub(crate) const VOICE_BUTTON_KEY: &str = "composer-voice";
pub(crate) const VOICE_NOTICE_KEY: &str = "composer-voice-notice";

/// 上游 `ComposerSpeechButton` 的 aria-label：`Start voice input` / `Stop voice input` /
/// 状态文案 / `Retry transcription`。
pub(crate) fn voice_label(phase: VoicePhase, error: Option<&str>) -> &'static str {
    match phase {
        VoicePhase::Idle | VoicePhase::Error => {
            if error.is_some_and(|e| e.contains("invalid_audio") || e.contains("transcription")) {
                "Retry transcription"
            } else {
                "Start voice input"
            }
        }
        VoicePhase::Recording => "Stop voice input",
        VoicePhase::Transcribing => "Transcribing…",
    }
}

/// 16 kHz mono、10s 环形缓冲，覆盖服务端单次转写的常规录音长度。
fn input_config(samples: Arc<Mutex<Vec<f32>>>) -> AudioInputConfig {
    AudioInputConfig::new(16_000, 1)
        .buffer_duration(std::time::Duration::from_secs(10))
        .on_samples(move |chunk| {
            if let Ok(mut buf) = samples.lock() {
                buf.extend_from_slice(chunk);
            }
        })
}

/// 开始录音：真实设备失败时，headless 退回 Rune 的确定性 `open_silent`
/// （与 `AudioInputStream::open_silent` 的 CI 用途一致）。
pub(crate) fn start_recording(s: &mut AppState) {
    if s.voice.phase != VoicePhase::Idle && s.voice.phase != VoicePhase::Error {
        return;
    }
    let samples: Arc<Mutex<Vec<f32>>> = Arc::new(Mutex::new(Vec::new()));
    let config = input_config(Arc::clone(&samples));
    let stream = match AudioInputStream::open(config.clone())
        .or_else(|_| AudioInputStream::open_silent(config))
    {
        Ok(stream) => stream,
        Err(err) => {
            s.voice.phase = VoicePhase::Error;
            s.voice.error = Some(err.to_string());
            return;
        }
    };
    s.voice.phase = VoicePhase::Recording;
    s.voice.error = None;
    s.voice.recording = Some(VoiceRecording { stream, samples });
}

/// 停止录音并异步上传 PCM 转写；空录音直接回到 idle。
pub(crate) fn stop_recording(s: &mut AppState) {
    let Some(recording) = s.voice.recording.take() else {
        s.voice.phase = VoicePhase::Idle;
        return;
    };
    recording.stream.stop();
    let pcm = recording
        .samples
        .lock()
        .map(|buf| f32_to_s16le(&buf[..]))
        .unwrap_or_default();
    if pcm.is_empty() {
        s.voice.phase = VoicePhase::Idle;
        return;
    }

    let Some((origin, credential)) = s.http_credentials() else {
        s.voice.phase = VoicePhase::Error;
        s.voice.error = Some("Voice transcription requires a connected environment".into());
        return;
    };
    let options = SpeechTranscriptionOptions {
        speech_language: s.voice_prefs.speech_language.clone(),
        speech_translate_to_english: s.voice_prefs.speech_translate_to_english,
        speech_custom_words: Vec::new(),
        speech_remove_filler_words: s.voice_prefs.speech_remove_filler_words,
        speech_silence_filtering: s.voice_prefs.speech_silence_filtering,
    };
    let body = match encode_transcribe_request(&pcm, &options) {
        Ok(body) => body,
        Err(err) => {
            s.voice.phase = VoicePhase::Error;
            s.voice.error = Some(err.to_string());
            return;
        }
    };
    let (tx, rx) = mpsc::channel();
    merge_result_channel(s, rx);
    s.voice.phase = VoicePhase::Transcribing;
    s.voice.error = None;
    std::thread::spawn(move || {
        let result = t3_client::voice::transcribe_pcm(&origin, &credential, &body)
            .map_err(|e| e.to_string());
        let _ = tx.send(match result {
            Ok(text) => VoiceResult::Transcribed(text),
            Err(err) => VoiceResult::Failed(err),
        });
    });
}

/// `app::poll` 中消费后台转写结果，返回是否发生 UI 变化。
pub(crate) fn drain_voice_results(s: &mut AppState, tx: &mut rune::Tx) -> bool {
    let Some(rx) = s.voice.rx.take() else {
        return false;
    };
    let mut changed = false;
    while let Ok(result) = rx.try_recv() {
        changed = true;
        match result {
            VoiceResult::Transcribed(text) => {
                let text = text.trim();
                if !text.is_empty() {
                    if !s.composer.text.is_empty() && !s.composer.text.ends_with(' ') {
                        s.composer.text.push(' ');
                    }
                    s.composer.text.push_str(text);
                    let end = s.composer.text.len();
                    s.composer.set_caret(end);
                }
                s.voice.phase = VoicePhase::Idle;
                s.voice.error = None;
            }
            VoiceResult::Failed(err) => {
                s.voice.phase = VoicePhase::Error;
                s.voice.error = Some(err);
            }
            VoiceResult::Status(status) => {
                s.voice.status = Some(status);
            }
        }
    }
    if !changed {
        s.voice.rx = Some(rx);
    } else {
        tx.request_poll();
    }
    changed
}

/// 上游 `ComposerSpeechButton`：28pt 幽灵图标按钮，录音时切为停止方块。
pub(crate) fn voice_button(s: &AppState, p: Palette) -> El {
    let phase = s.voice.phase;
    let label = voice_label(phase, s.voice.error.as_deref());
    let busy = phase == VoicePhase::Transcribing;
    let recording = phase == VoicePhase::Recording;
    let mut button = row()
        .key(VOICE_BUTTON_KEY)
        .size(VOICE_CONTROL_SIZE, VOICE_CONTROL_SIZE)
        .center()
        .radius(8.0)
        .role("button")
        .label(label.to_owned())
        .selection_enabled(false)
        .cursor(Cursor::Pointer)
        .hover_fill(p.hover);
    if busy {
        button = button.child(icon(&icons::LOAD_CIRCLE, VOICE_ICON_SIZE).color(p.muted));
    } else if recording {
        button = button.child(icon(&icons::SQUARE_MINUS, VOICE_ICON_SIZE).color(p.destructive));
    } else {
        button = button.child(icon(&icons::MIC, VOICE_ICON_SIZE).color(p.muted));
    }
    if !busy {
        button = button.on_press(|s: &mut AppState, _tx: &mut rune::Tx| {
            if s.voice.phase == VoicePhase::Recording {
                stop_recording(s);
            } else {
                start_recording(s);
            }
        });
    }
    button
}

/// 上游 `ComposerSpeechNotice` 的紧凑错误行（失败时浮在按钮旁）。
pub(crate) fn voice_notice(s: &AppState, p: Palette) -> Option<El> {
    if s.voice.phase != VoicePhase::Error {
        return None;
    }
    let message = s.voice.error.as_deref().unwrap_or("Voice input failed");
    Some(
        row()
            .key(VOICE_NOTICE_KEY)
            .role("status")
            .items_center()
            .gap(6.0)
            .px(8.0)
            .pb(6.0)
            .child(
                text(message)
                    .font(TextStyle::new(12.0, 400.0))
                    .color(p.error_foreground),
            ),
    )
}

/// Settings → Voice 展示上游 `/api/voice/status` 的可用性文案。
pub(crate) fn status_summary(status: Option<&SpeechStatus>) -> &'static str {
    match status {
        None => "Checking",
        Some(status) if !status.supported => "Unavailable",
        Some(status) if status.state.as_deref() == Some("missing-model") => "Model not downloaded",
        Some(status) if status.state.as_deref() == Some("ready") => "Ready",
        Some(_) => "Available",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn voice_label_matches_upstream_copy() {
        assert_eq!(voice_label(VoicePhase::Idle, None), "Start voice input");
        assert_eq!(voice_label(VoicePhase::Recording, None), "Stop voice input");
        assert_eq!(voice_label(VoicePhase::Transcribing, None), "Transcribing…");
        assert_eq!(
            voice_label(
                VoicePhase::Error,
                Some("Voice transcription failed. Check Settings → Voice.")
            ),
            "Retry transcription"
        );
        assert_eq!(voice_label(VoicePhase::Error, None), "Start voice input");
    }

    #[test]
    fn status_summary_matches_speech_status_states() {
        assert_eq!(status_summary(None), "Checking");
        assert_eq!(
            status_summary(Some(&SpeechStatus {
                supported: false,
                ..Default::default()
            })),
            "Unavailable"
        );
        assert_eq!(
            status_summary(Some(&SpeechStatus {
                supported: true,
                state: Some("missing-model".into()),
                ..Default::default()
            })),
            "Model not downloaded"
        );
        assert_eq!(
            status_summary(Some(&SpeechStatus {
                supported: true,
                state: Some("ready".into()),
                ..Default::default()
            })),
            "Ready"
        );
    }
}
