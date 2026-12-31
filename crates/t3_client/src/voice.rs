//! 环境语音能力查询与 PCM 转写，对齐 t3code
//! `packages/client-runtime/src/voice-input/environment.ts` 与
//! `packages/shared/src/speech.ts::encodeSpeechPcmRequest`。
//!
//! 仅包含纯客户端逻辑与 HTTP 调用，不依赖 Rune：UI 侧采集 16 kHz mono PCM，
//! 通过 [`encode_transcribe_request`] 打包后调用 [`transcribe_pcm`]。

use serde::{Deserialize, Serialize};

/// `SPEECH_MAX_OPTIONS_BYTES`（`packages/contracts/src/speech.ts`）。
pub const SPEECH_MAX_OPTIONS_BYTES: usize = 300_000;

/// `encodeSpeechPcmRequest` 的 PCM16 标记位（高位在 metadata 长度字段中）。
const PCM16_FLAG: u32 = 0x8000_0000;

/// `EnvironmentSpeechTranscriptionOptions`（`SpeechTranscriptionOptions` 的 wire 子集）。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpeechTranscriptionOptions {
    pub speech_language: String,
    pub speech_translate_to_english: bool,
    pub speech_custom_words: Vec<serde_json::Value>,
    pub speech_remove_filler_words: bool,
    pub speech_silence_filtering: bool,
}

impl Default for SpeechTranscriptionOptions {
    fn default() -> Self {
        Self {
            speech_language: "auto".into(),
            speech_translate_to_english: false,
            speech_custom_words: Vec::new(),
            speech_remove_filler_words: true,
            speech_silence_filtering: true,
        }
    }
}

/// `EnvironmentSpeechStatus` 的 wire 形态（`packages/contracts/src/speech.ts`）。
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct SpeechStatus {
    #[serde(default)]
    pub supported: bool,
    #[serde(default)]
    pub reason: Option<String>,
    #[serde(default)]
    pub state: Option<String>,
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default)]
    pub languages: Option<Vec<String>>,
    #[serde(default)]
    pub supports_stream_pcm16: bool,
}

#[derive(Debug)]
pub enum VoiceError {
    Http(String),
    Json(String),
    InvalidAudio(String),
    Unavailable(String),
}

impl std::fmt::Display for VoiceError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Http(m) => write!(f, "HTTP error: {m}"),
            Self::Json(m) => write!(f, "JSON error: {m}"),
            Self::InvalidAudio(m) => write!(f, "invalid audio: {m}"),
            Self::Unavailable(m) => write!(f, "speech unavailable: {m}"),
        }
    }
}

impl std::error::Error for VoiceError {}

fn http_error(status: u16, body: &str) -> VoiceError {
    #[derive(Deserialize)]
    struct Failure {
        #[serde(default)]
        reason: Option<String>,
        #[serde(default)]
        code: Option<String>,
    }
    let reason = serde_json::from_str::<Failure>(body)
        .ok()
        .and_then(|f| f.reason.or(f.code));
    match reason.as_deref() {
        Some("invalid_audio") => VoiceError::InvalidAudio("invalid_audio".into()),
        Some("speech_unavailable" | "speech_busy" | "invalid_command") => {
            VoiceError::Unavailable(reason.unwrap_or_default())
        }
        _ => VoiceError::Http(format!("{status}: {body}")),
    }
}

/// 打包 `POST /api/voice/transcribe` 的二进制 body：
/// `u32 LE (metadata_len | PCM16_FLAG)` + UTF-8 JSON options + s16le PCM。
pub fn encode_transcribe_request(
    pcm_s16le: &[u8],
    options: &SpeechTranscriptionOptions,
) -> Result<Vec<u8>, VoiceError> {
    if !pcm_s16le.len().is_multiple_of(2) {
        return Err(VoiceError::InvalidAudio(
            "16-bit PCM length must be even".into(),
        ));
    }
    let metadata = serde_json::to_vec(options).map_err(|e| VoiceError::Json(e.to_string()))?;
    if metadata.len() > SPEECH_MAX_OPTIONS_BYTES {
        return Err(VoiceError::InvalidAudio(
            "speech options are too large".into(),
        ));
    }
    let mut body = Vec::with_capacity(4 + metadata.len() + pcm_s16le.len());
    body.extend_from_slice(&((metadata.len() as u32) | PCM16_FLAG).to_le_bytes());
    body.extend_from_slice(&metadata);
    body.extend_from_slice(pcm_s16le);
    Ok(body)
}

/// 将 Rune 采集的 interleaved `f32` PCM（16 kHz mono）转为 s16le 字节。
pub fn f32_to_s16le(samples: &[f32]) -> Vec<u8> {
    let mut out = Vec::with_capacity(samples.len() * 2);
    for &sample in samples {
        let clamped = sample.clamp(-1.0, 1.0);
        let value = (clamped * 32767.0).round() as i16;
        out.extend_from_slice(&value.to_le_bytes());
    }
    out
}

#[cfg(not(target_arch = "wasm32"))]
fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(std::time::Duration::from_secs(120)))
        // 让 4xx 响应返回给调用方，以读取上游 `reason`（如 `invalid_command`）。
        .http_status_as_error(false)
        .build()
        .new_agent()
}

/// `GET /api/voice/status`：判断当前环境是否具备语音转写能力。
#[cfg(not(target_arch = "wasm32"))]
pub fn fetch_speech_status(origin: &str, credential: &str) -> Result<SpeechStatus, VoiceError> {
    let url = format!("{}/api/voice/status", origin.trim_end_matches('/'));
    let response = agent()
        .get(&url)
        .header("Authorization", format!("Bearer {credential}"))
        .call()
        .map_err(|e| VoiceError::Http(e.to_string()))?;
    let status = response.status().into();
    let body = response
        .into_body()
        .read_to_string()
        .map_err(|e| VoiceError::Http(e.to_string()))?;
    if status >= 400 {
        return Err(http_error(status, &body));
    }
    serde_json::from_str(&body).map_err(|e| VoiceError::Json(e.to_string()))
}

/// `POST /api/voice/transcribe`：上传 16 kHz mono s16le PCM，返回转写文本。
#[cfg(not(target_arch = "wasm32"))]
pub fn transcribe_pcm(origin: &str, credential: &str, body: &[u8]) -> Result<String, VoiceError> {
    let url = format!("{}/api/voice/transcribe", origin.trim_end_matches('/'));
    let response = agent()
        .post(&url)
        .header("Authorization", format!("Bearer {credential}"))
        .header("content-type", "application/octet-stream")
        .send(body)
        .map_err(|e| VoiceError::Http(e.to_string()))?;
    let status = response.status().into();
    let raw = response
        .into_body()
        .read_to_string()
        .map_err(|e| VoiceError::Http(e.to_string()))?;
    if status >= 400 {
        return Err(http_error(status, &raw));
    }
    #[derive(Deserialize)]
    struct Result {
        text: String,
    }
    serde_json::from_str::<Result>(&raw)
        .map(|r| r.text)
        .map_err(|e| VoiceError::Json(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encode_request_matches_upstream_frame() {
        let options = SpeechTranscriptionOptions::default();
        let pcm = [0x00u8, 0x40, 0x00, 0xc0];
        let body = encode_transcribe_request(&pcm, &options).unwrap();
        let meta_len = u32::from_le_bytes(body[0..4].try_into().unwrap());
        assert_eq!(meta_len & PCM16_FLAG, PCM16_FLAG);
        let len = (meta_len & !PCM16_FLAG) as usize;
        assert_eq!(
            &body[4..4 + len],
            serde_json::to_vec(&options).unwrap().as_slice()
        );
        assert_eq!(&body[4 + len..], &pcm);
    }

    #[test]
    fn encode_request_rejects_odd_pcm_length() {
        let err =
            encode_transcribe_request(&[0x00], &SpeechTranscriptionOptions::default()).unwrap_err();
        assert!(matches!(err, VoiceError::InvalidAudio(_)));
    }

    #[test]
    fn f32_to_s16le_clamps_and_converts() {
        assert_eq!(
            f32_to_s16le(&[0.0, 1.0, -1.0, 2.0]),
            [0, 0, 255, 127, 1, 128, 255, 127]
        );
    }

    #[test]
    fn http_error_maps_upstream_reasons() {
        assert!(matches!(
            http_error(400, r#"{"reason":"invalid_audio"}"#),
            VoiceError::InvalidAudio(_)
        ));
        assert!(matches!(
            http_error(400, r#"{"reason":"invalid_command"}"#),
            VoiceError::Unavailable(_)
        ));
    }

    /// 端到端验证：先 `just dev-server`，再 `cargo test -p t3_client --offline -- --ignored`。
    #[test]
    #[ignore]
    fn dev_server_speech_status() {
        let status = fetch_speech_status(
            crate::test_support::DEV_ORIGIN,
            &crate::test_support::dev_token(),
        )
        .unwrap();
        assert!(status.supported);
    }
}
